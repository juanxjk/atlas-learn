//! Highlights written in the text of a note: `==text==`, or `==text=={blue id=k7f2m9qa}`.
//!
//! The text holds only the color and an opaque id; the note of a highlight is kept in the
//! database under that id (see `highlight_notes`), so it never leaves with the text.
//!
//! A port of `apps/desktop/src/lib/highlightSyntax.ts`, which is the reference: the same masks
//! (fenced code, inline code, formulas, link addresses, autolinks, bare addresses, backslash
//! escapes), the same flanking rules and the same attribute block. Both are checked against the
//! shared cases in `apps/desktop/src/lib/highlightCases.json`. See docs/editor.md.
//!
//! The interface counts in UTF-16 code units; this module works on characters and gives byte
//! positions. Where the two could differ it follows the interface: a character outside the
//! Basic Multilingual Plane is never a letter or a space next to `==` (the interface sees half of
//! it), and the 2,100-unit window for a `$formula$` is counted in UTF-16 units.
//!
//! Every function is linear in the length of the note, apart from a bounded scan of each
//! attribute block.

use std::collections::HashMap;
use std::sync::OnceLock;

use regex::Regex;

/// The colors a highlight may have.
pub const COLORS: [&str; 6] = ["yellow", "green", "blue", "pink", "orange", "purple"];
/// The fewest and most characters of a highlight id.
pub const MIN_ID: usize = 4;
pub const MAX_ID: usize = 16;
/// How far a `$formula$` may reach, in UTF-16 code units, as in the interface.
const FORMULA_WINDOW: usize = 2100;

/// A highlight found in a note's body. Every position is a byte index into that body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Marker {
    /// Where the opening `==` starts, and where the whole marker (with its attribute block) ends.
    pub from: usize,
    pub to: usize,
    /// The highlighted text, without the `==`.
    pub text_from: usize,
    pub text_to: usize,
    /// The attribute block `{...}`, or `attr_from == attr_to` when there is none.
    pub attr_from: usize,
    pub attr_to: usize,
    /// One of [`COLORS`], or `None`.
    pub color: Option<&'static str>,
    /// The key of the highlight's note, which is kept in the database; empty when there is none.
    pub id: String,
}

/// A whitespace character as JavaScript's `\s` sees it.
fn is_space(c: char) -> bool {
    matches!(
        c,
        '\t' | '\n' | '\u{0B}' | '\u{0C}' | '\r' | ' ' | '\u{A0}' | '\u{1680}' | '\u{2000}'
            ..='\u{200A}'
                | '\u{2028}'
                | '\u{2029}'
                | '\u{202F}'
                | '\u{205F}'
                | '\u{3000}'
                | '\u{FEFF}'
    )
}

/// A letter or digit of a script that uses spaces: `a==b` is not a highlight. Han, kana and
/// Hangul have no spaces, so they do not count.
fn is_word(c: char) -> bool {
    static WORD: OnceLock<Regex> = OnceLock::new();
    if c as u32 > 0xFFFF {
        return false;
    }
    let word = WORD.get_or_init(|| {
        Regex::new(
            r"^[[\p{L}\p{N}]--[\p{Script=Han}\p{Script=Hiragana}\p{Script=Katakana}\p{Script=Hangul}]]$",
        )
        .expect("a valid pattern")
    });
    let mut buf = [0u8; 4];
    word.is_match(c.encode_utf8(&mut buf))
}

fn is_ascii_word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// The body as characters, with each character's byte and UTF-16 position.
struct Text {
    chars: Vec<char>,
    /// Byte position of each character, and one past the end.
    bytes: Vec<usize>,
    /// UTF-16 position of each character, and one past the end.
    units: Vec<usize>,
}

impl Text {
    fn new(body: &str) -> Self {
        let mut chars = Vec::with_capacity(body.len());
        let mut bytes = Vec::with_capacity(body.len() + 1);
        let mut units = Vec::with_capacity(body.len() + 1);
        let mut unit = 0;
        for (at, c) in body.char_indices() {
            chars.push(c);
            bytes.push(at);
            units.push(unit);
            unit += c.len_utf16();
        }
        bytes.push(body.len());
        units.push(unit);
        Text {
            chars,
            bytes,
            units,
        }
    }

    fn at(&self, i: usize) -> Option<char> {
        self.chars.get(i).copied()
    }

    fn starts_with(&self, i: usize, s: &str) -> bool {
        (i..).zip(s.chars()).all(|(k, c)| self.at(k) == Some(c))
    }
}

/// The characters that are code, formulas or addresses, and those escaped by a backslash.
fn masks(t: &Text) -> (Vec<bool>, Vec<bool>) {
    let s = &t.chars;
    let n = s.len();
    let mut code = vec![false; n];
    let mut escaped = vec![false; n];
    let fill = |code: &mut Vec<bool>, from: usize, to: usize| {
        for c in &mut code[from..to.min(n)] {
            *c = true;
        }
    };

    // Fenced code blocks, line by line.
    let mut at = 0;
    let mut fence: Option<(char, usize)> = None;
    while at <= n {
        let end = s[at..]
            .iter()
            .position(|&c| c == '\n')
            .map_or(n, |p| at + p);
        let line = &s[at..end];
        let spaces = line.iter().take_while(|&&c| c == ' ').count();
        let run = if spaces <= 3 {
            match line.get(spaces) {
                Some(&c @ ('`' | '~')) => {
                    let size = line[spaces..].iter().take_while(|&&x| x == c).count();
                    (size >= 3).then_some((c, size, spaces + size))
                }
                _ => None,
            }
        } else {
            None
        };
        if let Some((char, size)) = fence {
            fill(&mut code, at, end + 1);
            if let Some((c, len, rest)) = run
                && c == char
                && len >= size
                && line[rest..].iter().all(|&x| is_space(x))
            {
                fence = None;
            }
        } else if let Some((c, len, _)) = run {
            fence = Some((c, len));
            fill(&mut code, at, end + 1);
        }
        at = end + 1;
    }

    // Indented code: four spaces or a tab after a blank line, unless the text above is a list, whose items
    // are indented too.
    {
        let is_list = |line: &[char]| {
            let spaces = line.iter().take_while(|&&c| c == ' ').count();
            if spaces > 3 {
                return false;
            }
            match line.get(spaces) {
                Some('-' | '*' | '+') => line.get(spaces + 1).is_some_and(|&c| is_space(c)),
                Some(c) if c.is_ascii_digit() => {
                    let digits = line[spaces..]
                        .iter()
                        .take_while(|c| c.is_ascii_digit())
                        .count();
                    (1..=9).contains(&digits)
                        && matches!(line.get(spaces + digits), Some('.' | ')'))
                        && line.get(spaces + digits + 1).is_some_and(|&c| is_space(c))
                }
                _ => false,
            }
        };
        let mut in_list = false;
        let mut previous_blank = true;
        let mut in_code = false;
        let mut at = 0;
        while at <= n {
            let end = s[at..]
                .iter()
                .position(|&c| c == '\n')
                .map_or(n, |p| at + p);
            let line = &s[at..end];
            let blank = line.iter().all(|&c| is_space(c));
            let indented = line.starts_with(&[' ', ' ', ' ', ' ']) || line.first() == Some(&'\t');
            if !blank && !indented {
                in_list = is_list(line);
                in_code = false;
            } else if !blank
                && indented
                && !in_list
                && (previous_blank || in_code)
                && !code.get(at).copied().unwrap_or(false)
            {
                in_code = true;
                fill(&mut code, at, end + 1);
            } else if blank && in_code {
                fill(&mut code, at, end + 1);
            }
            previous_blank = blank;
            at = end + 1;
        }
    }

    // Every maximal run of backticks, by length, for finding where inline code closes.
    let mut runs: HashMap<usize, Vec<usize>> = HashMap::new();
    let mut k = 0;
    while k < n {
        if s[k] == '`' {
            let start = k;
            while k < n && s[k] == '`' {
                k += 1;
            }
            runs.entry(k - start).or_default().push(start);
        } else {
            k += 1;
        }
    }
    // The next `$$` at or after each position.
    let mut next_pair = vec![usize::MAX; n + 1];
    for k in (0..n).rev() {
        next_pair[k] = if s[k] == '$' && s.get(k + 1) == Some(&'$') {
            k
        } else {
            next_pair[k + 1]
        };
    }

    // Inline code, then formulas (`$$...$$` and `$...$`), outside what is already code.
    let mut i = 0;
    while i < n {
        if code[i] {
            i += 1;
            continue;
        }
        match s[i] {
            '\\' => i += 2,
            '`' => {
                let size = s[i..].iter().take_while(|&&c| c == '`').count();
                let found = runs.get(&size).and_then(|starts| {
                    let p = starts.partition_point(|&st| st < i + size);
                    starts.get(p).copied()
                });
                match found {
                    Some(close) => {
                        fill(&mut code, i, close + size);
                        i = close + size;
                    }
                    None => i += size,
                }
            }
            '$' if s.get(i + 1) == Some(&'$') => {
                let close = next_pair.get(i + 2).copied().unwrap_or(usize::MAX);
                if close != usize::MAX {
                    fill(&mut code, i, close + 2);
                    i = close + 2;
                } else {
                    i += 2;
                }
            }
            '$' => {
                // `^\$((?:\\.|[^$\\\n])+?)\$` over the next 2,100 UTF-16 units.
                let limit = t.units[i] + FORMULA_WINDOW;
                let mut j = i + 1;
                let mut end = None;
                while j < n && t.units[j + 1] <= limit {
                    match s[j] {
                        '$' if j > i + 1 => {
                            end = Some(j + 1);
                            break;
                        }
                        '$' | '\n' => break,
                        '\\' => match s.get(j + 1) {
                            Some('\n' | '\r' | '\u{2028}' | '\u{2029}') | None => break,
                            Some(_) => j += 2,
                        },
                        _ => j += 1,
                    }
                }
                match end {
                    Some(end) => {
                        fill(&mut code, i, end);
                        i = end;
                    }
                    None => i += 1,
                }
            }
            _ => i += 1,
        }
    }

    // Link addresses, `<autolinks>` and bare addresses: `==` in them is part of the address.
    // `\]\([^)\n]*\)`
    let mut k = 0;
    while k + 1 < n {
        if s[k] == ']' && s[k + 1] == '(' {
            let mut j = k + 2;
            while j < n && s[j] != ')' && s[j] != '\n' {
                j += 1;
            }
            if j < n && s[j] == ')' {
                fill(&mut code, k, j + 1);
                k = j + 1;
            } else {
                // No start before `j` can find a `)` either.
                k = j.max(k + 1);
            }
        } else {
            k += 1;
        }
    }
    // `<[a-z][a-z0-9+.-]*:[^>\s]*>`, ignoring case.
    let mut k = 0;
    while k < n {
        if s[k] != '<' || !s.get(k + 1).is_some_and(|c| c.is_ascii_alphabetic()) {
            k += 1;
            continue;
        }
        let mut j = k + 2;
        while j < n && (s[j].is_ascii_alphanumeric() || matches!(s[j], '+' | '.' | '-')) {
            j += 1;
        }
        if s.get(j) != Some(&':') {
            k += 1;
            continue;
        }
        j += 1;
        while j < n && s[j] != '>' && !is_space(s[j]) {
            j += 1;
        }
        if j < n && s[j] == '>' {
            fill(&mut code, k, j + 1);
            k = j + 1;
        } else {
            // Every `<` before `j` runs into the same space or end.
            k = j;
        }
    }
    // `\bhttps?:\/\/[^\s<>)]*`, ignoring case.
    let mut k = 0;
    while k < n {
        let boundary = k == 0 || !is_ascii_word(s[k - 1]);
        let scheme = if boundary && s[k].eq_ignore_ascii_case(&'h') {
            let http = s[k..]
                .iter()
                .take(4)
                .copied()
                .collect::<String>()
                .eq_ignore_ascii_case("http");
            let mut j = k + 4;
            if http && s.get(j).is_some_and(|c| c.eq_ignore_ascii_case(&'s')) {
                j += 1;
            }
            (http && t.starts_with(j, "://")).then_some(j + 3)
        } else {
            None
        };
        match scheme {
            Some(mut j) => {
                while j < n && !is_space(s[j]) && !matches!(s[j], '<' | '>' | ')') {
                    j += 1;
                }
                fill(&mut code, k, j);
                k = j.max(k + 1);
            }
            None => k += 1,
        }
    }

    // A backslash escapes the next character: `\==` is not a marker.
    let mut i = 0;
    while i + 1 < n {
        if !code[i] && s[i] == '\\' {
            escaped[i] = true;
            escaped[i + 1] = true;
            i += 2;
        } else {
            i += 1;
        }
    }
    (code, escaped)
}

/// Whether `id` is a valid highlight id: `[a-z0-9]{4,16}`, the key of the highlight's note.
pub fn is_highlight_id(id: &str) -> bool {
    (MIN_ID..=MAX_ID).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
}

/// The attribute block that starts at `at` (a `{`): where it ends, its color and its id.
fn attributes(t: &Text, at: usize) -> Option<(usize, Option<&'static str>, String)> {
    if t.at(at) != Some('{') {
        return None;
    }
    let mut i = at + 1;
    let mut color = None;
    let mut id: Option<String> = None;
    loop {
        while t.at(i) == Some(' ') {
            i += 1;
        }
        if t.at(i) == Some('}') {
            return Some((i + 1, color, id.unwrap_or_default()));
        }
        if t.starts_with(i, "id=") {
            if id.is_some() {
                return None;
            }
            // Read at most one character past the longest id, as the interface does.
            let start = i + 3;
            let mut j = start;
            while j - start <= MAX_ID
                && t.at(j)
                    .is_some_and(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
            {
                j += 1;
            }
            let token: String = t.chars[start..j].iter().collect();
            if !is_highlight_id(&token) {
                return None;
            }
            id = Some(token);
            i = j;
            continue;
        }
        // A color name; the interface looks at no more than 12 letters.
        let start = i;
        while i - start < 12 && t.at(i).is_some_and(|c| c.is_ascii_lowercase()) {
            i += 1;
        }
        let word: String = t.chars[start..i].iter().collect();
        let name = COLORS.iter().find(|c| **c == word)?;
        if color.is_some() {
            return None;
        }
        color = Some(*name);
    }
}

/// Every highlight of a note, in reading order. Anything that is not a valid marker is plain text.
pub fn parse_markers(body: &str) -> Vec<Marker> {
    let mut found = Vec::new();
    if !body.contains("==") {
        return found;
    }
    let t = Text::new(body);
    let s = &t.chars;
    let n = s.len();
    let (code, escaped) = masks(&t);

    // For each position, the first one at or after it where a search for a closer stops: a line
    // break, code, or a valid closer. Which it is depends only on the position, so this holds for
    // every opener.
    const NONE: usize = usize::MAX;
    let mut stop = vec![NONE; n + 1];
    let mut is_closer = vec![false; n];
    for j in (0..n.saturating_sub(1)).rev() {
        let c = s[j];
        let here = if c == '\n' || (code[j] && !escaped[j]) {
            true
        } else if c == '=' && s[j + 1] == '=' && !escaped[j] && !escaped[j + 1] {
            let before = if j == 0 { None } else { Some(s[j - 1]) };
            let next = s.get(j + 2).copied();
            let refused = before == Some('=')
                || before.is_some_and(is_space)
                || next == Some('=')
                || next.is_some_and(is_word);
            is_closer[j] = !refused;
            !refused
        } else {
            false
        };
        stop[j] = if here { j } else { stop[j + 1] };
    }

    let mut i = 0;
    while i + 1 < n {
        if s[i] != '=' || s[i + 1] != '=' || code[i] || escaped[i] || escaped[i + 1] {
            i += 1;
            continue;
        }
        // An opener is not part of a longer run of `=`, does not follow a letter or digit, and
        // is followed by text.
        let after = s.get(i + 2).copied();
        let before = if i == 0 { None } else { Some(s[i - 1]) };
        if before == Some('=')
            || after.is_none_or(|c| c == '=' || is_space(c))
            || before.is_some_and(is_word)
        {
            i += 1;
            continue;
        }
        let close = match stop.get(i + 3) {
            Some(&j) if j != NONE && is_closer[j] => j,
            _ => {
                i += 1;
                continue;
            }
        };
        let attrs = attributes(&t, close + 2);
        let end = attrs.as_ref().map_or(close + 2, |a| a.0);
        let (color, id) = attrs.map_or((None, String::new()), |a| (a.1, a.2));
        found.push(Marker {
            from: t.bytes[i],
            to: t.bytes[end],
            text_from: t.bytes[i + 2],
            text_to: t.bytes[close],
            attr_from: t.bytes[close + 2],
            attr_to: t.bytes[end],
            color,
            id,
        });
        i = end;
    }
    found
}

/// The body without its highlights: the `==` and the attribute blocks go, the text stays.
pub fn plain_text(body: &str) -> String {
    let markers = parse_markers(body);
    if markers.is_empty() {
        return body.to_string();
    }
    let mut out = String::with_capacity(body.len());
    let mut at = 0;
    for m in &markers {
        out.push_str(&body[at..m.from]);
        out.push_str(&body[m.text_from..m.text_to]);
        at = m.to;
    }
    out.push_str(&body[at..]);
    out
}

/// The body with every highlight id taken out, for copying: the markers, their text and colors stay.
pub fn strip_ids(body: &str) -> String {
    let mut out = String::with_capacity(body.len());
    let mut at = 0;
    for m in parse_markers(body).iter().filter(|m| !m.id.is_empty()) {
        out.push_str(&body[at..m.attr_from]);
        if let Some(color) = m.color {
            out.push('{');
            out.push_str(color);
            out.push('}');
        }
        at = m.attr_to;
    }
    out.push_str(&body[at..]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(serde::Deserialize)]
    struct Case {
        name: String,
        body: String,
        markers: Vec<Expected>,
        plain: String,
        stripped: String,
    }

    #[derive(serde::Deserialize)]
    struct Expected {
        text: String,
        color: String,
        id: String,
    }

    #[test]
    fn agrees_with_the_interface_on_every_shared_case() {
        let cases: Vec<Case> = serde_json::from_str(include_str!(
            "../../../apps/desktop/src/lib/highlightCases.json"
        ))
        .unwrap();
        assert!(cases.len() >= 50);
        for case in &cases {
            let found: Vec<(String, String, String)> = parse_markers(&case.body)
                .into_iter()
                .map(|m| {
                    (
                        case.body[m.text_from..m.text_to].to_string(),
                        m.color.unwrap_or("").to_string(),
                        m.id,
                    )
                })
                .collect();
            let expected: Vec<(String, String, String)> = case
                .markers
                .iter()
                .map(|m| (m.text.clone(), m.color.clone(), m.id.clone()))
                .collect();
            assert_eq!(found, expected, "markers of {}", case.name);
            assert_eq!(plain_text(&case.body), case.plain, "plain of {}", case.name);
            assert_eq!(
                strip_ids(&case.body),
                case.stripped,
                "stripped of {}",
                case.name
            );
        }
    }

    #[test]
    fn positions_cover_the_marker_and_its_block() {
        let body = "é ==three=={blue id=k7f2m9qa} x";
        let m = &parse_markers(body)[0];
        assert_eq!(&body[m.from..m.to], "==three=={blue id=k7f2m9qa}");
        assert_eq!(&body[m.text_from..m.text_to], "three");
        assert_eq!(&body[m.attr_from..m.attr_to], "{blue id=k7f2m9qa}");
        assert_eq!(m.id, "k7f2m9qa");
    }

    #[test]
    fn a_body_with_highlights_passes_the_same_validation_and_limit() {
        let payload = |body: &str| {
            crate::format::parse(&format!(
                r#"{{"version":1,"topic":["T"],"items":[{{"type":"note","title":"t","body":{}}}]}}"#,
                serde_json::to_string(body).unwrap()
            ))
        };
        assert!(payload("A ==cup=={blue id=k7f2m9qa} of tea.").is_ok());
        let marked = format!("=={}==", "a".repeat(crate::format::MAX_TEXT - 4));
        assert!(payload(&marked).is_ok());
        // The marks count: the same text with one more highlight is over the limit.
        assert!(payload(&format!("{marked} ==b==")).is_err());
    }

    #[test]
    fn is_quick_on_a_long_note() {
        let body = "word ==marked== text. ".repeat(50_000);
        let start = std::time::Instant::now();
        assert_eq!(parse_markers(&body).len(), 50_000);
        assert_eq!(plain_text(&body).len(), body.len() - 4 * 50_000);
        assert!(start.elapsed().as_secs_f64() < 2.0);
    }

    #[test]
    fn is_quick_on_hostile_notes() {
        let hostile = [
            "==a ".repeat(50_000),
            "`` `".repeat(50_000),
            "](".repeat(100_000),
            "<a:".repeat(70_000),
            "$a".repeat(100_000),
            "==a=={id=".repeat(20_000),
            "==a=={blue id=abcd ".repeat(20_000),
            "==a==={".repeat(30_000),
        ];
        for body in &hostile {
            let start = std::time::Instant::now();
            parse_markers(body);
            assert!(
                start.elapsed().as_secs_f64() < 2.0,
                "slow on {}",
                &body[..8]
            );
        }
    }
}
