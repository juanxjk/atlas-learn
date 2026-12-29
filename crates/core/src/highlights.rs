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
//! attribute block and of the quotes and list items open on a line (at most `MAX_CONTAINERS`).

use std::collections::{HashMap, HashSet};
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

/// Whether a web address starts here (`http://` or `https://`, in any case): a marker may close
/// right against it, as in text of a script without spaces, but not after an ASCII word.
fn web_address(s: &[char]) -> bool {
    let start = lower_ascii(&s[..s.len().min(8)]);
    start.starts_with("http://") || start.starts_with("https://")
}

fn is_ascii_word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// The body as characters, with each character's byte position.
struct Text {
    chars: Vec<char>,
    /// Byte position of each character, and one past the end.
    bytes: Vec<usize>,
}

impl Text {
    fn new(body: &str) -> Self {
        let mut chars = Vec::with_capacity(body.len());
        let mut bytes = Vec::with_capacity(body.len() + 1);
        for (at, c) in body.char_indices() {
            chars.push(c);
            bytes.push(at);
        }
        bytes.push(body.len());
        Text { chars, bytes }
    }

    fn at(&self, i: usize) -> Option<char> {
        self.chars.get(i).copied()
    }

    fn starts_with(&self, i: usize, s: &str) -> bool {
        (i..).zip(s.chars()).all(|(k, c)| self.at(k) == Some(c))
    }
}

/// A quote or a list item still open. An item's `width` is how far its text is indented past the
/// text of what holds it; a quote has width 0. `empty`: an item with nothing after its marker yet.
struct Container {
    quote: bool,
    width: usize,
    empty: bool,
}

/// How a line looked inside one container: how far its first character is past that level's
/// text, and where the text from there lies.
struct View {
    indent: usize,
    from: usize,
    to: usize,
}

/// An HTML block going on: the lower-cased text that ends it (empty for a blank line), whether it
/// also goes on over the blank line right after it, and how many containers it started in.
struct Html {
    end: String,
    over_blank: bool,
    depth: usize,
}

/// Containers nested deeper than any note needs are text, so a line of markers costs no more
/// than a few.
const MAX_CONTAINERS: usize = 32;

/// The block tags that start an HTML block anywhere, as marked has them.
const HTML_BLOCK_TAGS: &str = "address|article|aside|base|basefont|blockquote|body|caption|center|col|colgroup|dd|details|dialog|dir|div|dl|dt|fieldset|figcaption|figure|footer|form|frame|frameset|h[1-6]|head|header|hr|html|iframe|legend|li|link|main|menu|menuitem|meta|nav|noframes|ol|optgroup|option|p|param|search|section|summary|table|tbody|td|tfoot|th|thead|title|tr|track|ul";

/// Skips the spaces and tabs of `s` from `i`, at column `col`: a tab goes on to the next multiple
/// of four. Where it stops, and the column there.
fn skip_spaces(s: &[char], mut i: usize, mut col: usize) -> (usize, usize) {
    while let Some(&c) = s.get(i) {
        match c {
            ' ' => col += 1,
            '\t' => col += 4 - col % 4,
            _ => break,
        }
        i += 1;
    }
    (i, col)
}

fn is_blank(s: &[char]) -> bool {
    s.iter().all(|&c| is_space(c))
}

/// The length of a list marker (`-`, `+`, `*`, `1.` or `1)`) at the start of `s`, when a space, a
/// tab or the end of the line follows it.
fn list_marker(s: &[char]) -> Option<usize> {
    let width = match s.first() {
        Some('-' | '+' | '*') => 1,
        Some(c) if c.is_ascii_digit() => {
            let digits = s.iter().take_while(|c| c.is_ascii_digit()).count();
            if digits > 9 || !matches!(s.get(digits), Some('.' | ')')) {
                return None;
            }
            digits + 1
        }
        _ => return None,
    };
    matches!(s.get(width), None | Some(' ' | '\t')).then_some(width)
}

/// A marker that starts a list after a line of text: `-`, `+`, `*`, `1.` or `1)` with text after
/// it. Any other line of text goes on with the text (`2) x`, `-` alone).
fn interrupts(s: &[char]) -> bool {
    let width = match s {
        ['-' | '+' | '*', ..] => 1,
        ['1', '.' | ')', ..] => 2,
        _ => return false,
    };
    let spaces = s[width..]
        .iter()
        .take_while(|&&c| c == ' ' || c == '\t')
        .count();
    spaces > 0 && s.get(width + spaces).is_some()
}

/// A thematic break: three or more of one of `-`, `_`, `*`, with only spaces and tabs between.
fn is_rule(s: &[char]) -> bool {
    let Some(&c @ ('-' | '_' | '*')) = s.first() else {
        return false;
    };
    s.iter().all(|&x| x == c || x == ' ' || x == '\t') && s.iter().filter(|&&x| x == c).count() >= 3
}

fn is_heading(s: &[char]) -> bool {
    let hashes = s.iter().take_while(|&&c| c == '#').count();
    (1..=6).contains(&hashes) && s.get(hashes).is_none_or(|&c| is_space(c))
}

/// An opening fence at the start of `s`: its character and length. A backtick fence has no
/// backtick after it.
fn fence_open(s: &[char]) -> Option<(char, usize)> {
    let c = *s.first()?;
    if c != '`' && c != '~' {
        return None;
    }
    let size = s.iter().take_while(|&&x| x == c).count();
    (size >= 3 && (c == '~' || !s[size..].contains(&'`'))).then_some((c, size))
}

/// A closing fence: its character and length, when `s` is nothing but a run of at least three.
fn closing(s: &[char]) -> Option<(char, usize)> {
    let c = *s.first()?;
    if c != '`' && c != '~' {
        return None;
    }
    let size = s.iter().take_while(|&&x| x == c).count();
    (size >= 3 && s[size..].iter().all(|&x| is_space(x))).then_some((c, size))
}

/// The ASCII capitals of `s` in lower case, nothing else (a Kelvin sign is no `k`), as marked
/// matches HTML without regard to case.
fn lower_ascii(s: &[char]) -> String {
    s.iter().map(|c| c.to_ascii_lowercase()).collect()
}

fn html_patterns() -> &'static (Regex, Regex, Regex, Regex) {
    static PATTERNS: OnceLock<(Regex, Regex, Regex, Regex)> = OnceLock::new();
    PATTERNS.get_or_init(|| {
        let pattern = |p: &str| Regex::new(p).expect("a valid pattern");
        (
            pattern(r"^<(script|pre|style|textarea)(?:[ \t>]|$)"),
            pattern(&format!(r"^</?(?:{HTML_BLOCK_TAGS})(?:[ \t]|/?>|$)")),
            pattern(&format!(r"^</?(?:{HTML_BLOCK_TAGS})$")),
            pattern(
                r#"^(?:<[a-z][a-z0-9-]*(?:[ \t]+[a-z:_][a-z0-9_.:-]*(?:[ \t]*=[ \t]*(?:"[^"]*"|'[^']*'|[^ \t"'=<>`]+))?)*[ \t]*/?>|</[a-z][a-z0-9-]*[ \t]*>)[ \t]*$"#,
            ),
        )
    })
}

/// HTML that starts a line, as marked reads it, or `None`. Then the lower-cased text that ends it,
/// an empty string for a blank line, or `None` when it ends on this line; and whether a block tag
/// alone on its line also goes on over the blank line after it. Any other lone tag starts HTML
/// only where no text goes on.
fn html_start(line: &[char], text_before: bool) -> Option<(Option<String>, bool)> {
    if line.first() != Some(&'<') {
        return None;
    }
    let lower = lower_ascii(line);
    let (raw, block, lone, tag) = html_patterns();
    let (end, from) = if let Some(m) = raw.captures(&lower) {
        (format!("</{}>", &m[1]), 1)
    } else if lower.starts_with("<!--") {
        ("-->".to_string(), 2)
    } else if lower.starts_with("<?") {
        ("?>".to_string(), 2)
    } else if lower.starts_with("<![cdata[") {
        ("]]>".to_string(), 9)
    } else if lower.as_bytes().get(1) == Some(&b'!')
        && lower.as_bytes().get(2).is_some_and(u8::is_ascii_lowercase)
    {
        (">".to_string(), 2)
    } else if block.is_match(&lower) {
        return Some((Some(String::new()), lone.is_match(&lower)));
    } else if !text_before && tag.is_match(&lower) {
        return Some((Some(String::new()), false));
    } else {
        return None;
    };
    Some(((!lower[from..].contains(&end)).then_some(end), false))
}

/// Whether a line that starts with `s` ends a paragraph: a fence, a heading, HTML, a quote, a list
/// marker or a rule.
fn starts_block(s: &[char]) -> bool {
    fence_open(s).is_some()
        || is_heading(s)
        || s.first() == Some(&'>')
        || list_marker(s).is_some()
        || is_rule(s)
        || html_start(s, true).is_some()
}

/// A fence, a heading or a rule at the start of `s`, after at most three spaces.
fn fence_heading_or_rule(s: &[char]) -> bool {
    let t = s.iter().take(3).take_while(|&&c| c == ' ').count();
    fence_open(&s[t..]).is_some() || is_heading(&s[t..]) || is_rule(&s[t..])
}

/// Whether a line of an item's text, cut where the item's text starts (as marked cuts it), keeps
/// a less indented line from going on with it: it looks like indented code, a fence, a heading,
/// block HTML or a rule, with or without the list markers and `>` before it.
fn ends_lazy(cut: &[char]) -> bool {
    let (i, col) = skip_spaces(cut, 0, 0);
    if col >= 4 || fence_heading_or_rule(cut) || (i <= 3 && html_start(&cut[i..], true).is_some()) {
        return true;
    }
    // `^(?: {0,3}(?:(?:[*+-]|\d{1,9}[.)])[ \t]+|>[ \t]?))+` taken away.
    let mut at = 0;
    loop {
        let spaces = cut[at..].iter().take(3).take_while(|&&c| c == ' ').count();
        let k = at + spaces;
        if cut.get(k) == Some(&'>') {
            at = k + 1 + usize::from(matches!(cut.get(k + 1), Some(' ' | '\t')));
        } else if let Some(width) = list_marker(&cut[k..])
            && matches!(cut.get(k + width), Some(' ' | '\t'))
        {
            at = k
                + width
                + cut[k + width..]
                    .iter()
                    .take_while(|&&c| c == ' ' || c == '\t')
                    .count();
        } else {
            break;
        }
    }
    fence_heading_or_rule(&cut[at..])
}

/// `text`, which starts at column `col`, with each tab written as the spaces it stands for and the
/// first `skip` cut away. Counted in UTF-16 units, as the interface cuts it: half of a character
/// outside the Basic Multilingual Plane stays as U+FFFD.
fn cut_columns(text: &[char], col: usize, skip: usize) -> Vec<char> {
    let mut spread = Vec::with_capacity(text.len());
    let mut units = 0;
    for &c in text {
        if c == '\t' {
            let width = 4 - (col + units) % 4;
            spread.extend(std::iter::repeat_n(' ', width));
            units += width;
        } else {
            spread.push(c);
            units += c.len_utf16();
        }
    }
    let mut skip = skip;
    let mut k = 0;
    while skip > 0 && k < spread.len() {
        let width = spread[k].len_utf16();
        if width > skip {
            spread[k] = '\u{FFFD}';
            break;
        }
        skip -= width;
        k += 1;
    }
    spread.split_off(k)
}

/// Where the inline formula (`$...$`) that starts at `i` ends: `^\$((?:\\.|[^$\\\n])+?)\$` over the
/// next [`FORMULA_WINDOW`] UTF-16 units, the rule the interface draws formulas by.
pub(crate) fn formula_at(s: &[char], i: usize) -> Option<usize> {
    let mut units = 1;
    let mut j = i + 1;
    while j < s.len() && units + s[j].len_utf16() <= FORMULA_WINDOW {
        match s[j] {
            '$' if j > i + 1 => return Some(j + 1),
            '$' | '\n' => return None,
            '\\' => match s.get(j + 1) {
                Some('\n' | '\r' | '\u{2028}' | '\u{2029}') | None => return None,
                Some(next) => {
                    units += 1 + next.len_utf16();
                    j += 2;
                }
            },
            c => {
                units += c.len_utf16();
                j += 1;
            }
        }
    }
    None
}

/// Where the formula that holds the character at `k` ends.
fn formula_end(formula: &[usize], mut k: usize) -> usize {
    let start = formula[k];
    while formula.get(k) == Some(&start) {
        k += 1;
    }
    k
}

/// Where link addresses end, the twin of `linkEnds` in the interface: it reads as Marked does, an
/// address without spaces, its brackets in pairs to any depth, or `<...>`, then an optional title.
/// An address with a bracket left open ends at its first `)`. Every answer comes from tables filled
/// once, so a long run of `](` is read once.
struct LinkEnds<'a> {
    s: &'a [char],
    /// From each position: the next one that is no space, the next space, the next `)` of any
    /// kind, where the address that starts there stops, and the next `>` or `<`.
    solid: Vec<usize>,
    space: Vec<usize>,
    paren: Vec<usize>,
    stop: Vec<usize>,
    angle: Vec<usize>,
    /// The next unescaped `"`, `'` and `)` on the line, which close a title.
    closers: [Vec<usize>; 3],
}

impl<'a> LinkEnds<'a> {
    fn new(s: &'a [char]) -> Self {
        let n = s.len();
        let table = || vec![n; n + 3];
        let mut t = LinkEnds {
            s,
            solid: table(),
            space: table(),
            paren: table(),
            stop: table(),
            angle: table(),
            closers: [table(), table(), table()],
        };
        let mut escaped = vec![false; n + 1];
        for i in 1..=n {
            escaped[i] = s[i - 1] == '\\' && !escaped[i - 1];
        }
        for i in (0..n).rev() {
            let c = s[i];
            let line = c == '\n' || c == '\r';
            let blank = is_space(c);
            t.solid[i] = if blank && !line { t.solid[i + 1] } else { i };
            t.space[i] = if blank { i } else { t.space[i + 1] };
            t.paren[i] = if c == ')' { i } else { t.paren[i + 1] };
            t.angle[i] = if line {
                n
            } else if c == '>' || c == '<' {
                i
            } else {
                t.angle[i + 1]
            };
            for (closer, next) in ['"', '\'', ')'].into_iter().zip(&mut t.closers) {
                next[i] = if line {
                    n
                } else if c == closer && !escaped[i] {
                    i
                } else {
                    next[i + 1]
                };
            }
            t.stop[i] = if blank || c == ')' {
                i
            } else if c == '\\' && i + 1 < n && !is_space(s[i + 1]) {
                t.stop[i + 2]
            } else if c == '(' && s.get(t.stop[i + 1]) == Some(&')') {
                t.stop[t.stop[i + 1] + 1]
            } else {
                t.stop[i + 1]
            };
        }
        t
    }

    /// After the address: spaces, maybe a title, spaces and the `)`.
    fn close(&self, after: usize) -> Option<usize> {
        let mut i = self.solid[after];
        if self.s.get(i) == Some(&')') {
            return Some(i + 1);
        }
        if i == after {
            return None;
        }
        let kind = match self.s.get(i) {
            Some('"') => 0,
            Some('\'') => 1,
            Some('(') => 2,
            _ => return None,
        };
        let end = self.closers[kind][i + 1];
        if end >= self.s.len() {
            return None;
        }
        i = self.solid[end + 1];
        (self.s.get(i) == Some(&')')).then_some(i + 1)
    }

    /// For the position after a `](`: the one after the `)` that closes the link, if there is one.
    fn end(&self, from: usize) -> Option<usize> {
        let start = self.solid[from];
        if self.s.get(start) == Some(&'<') {
            let shut = self.angle[start + 1];
            if self.s.get(shut) == Some(&'>')
                && let Some(end) = self.close(shut + 1)
            {
                return Some(end);
            }
        }
        self.close(self.stop[start])
            .or_else(|| (self.paren[start] < self.space[start]).then(|| self.paren[start] + 1))
    }
}

/// Marks an address. One that runs into a formula is an address: the formula cannot be held by a
/// highlight.
fn address(code: &mut [bool], formula: &mut [usize], from: usize, to: usize) {
    let to = to.min(code.len());
    code[from..to].fill(true);
    let mut end = to;
    for at in from..to {
        let own = formula[at];
        while own != 0 && formula.get(end) == Some(&own) {
            end += 1;
        }
    }
    formula[from..end].fill(0);
}

/// The characters that are code, formulas or addresses, those escaped by a backslash, and those of
/// inline formulas (`$...$`), which a highlight may hold whole: for each, where the formula starts
/// plus one, and 0 for every other character. Last, whether a fenced block was opened.
fn masks(t: &Text) -> (Vec<bool>, Vec<bool>, Vec<usize>, bool) {
    let s = &t.chars;
    let n = s.len();
    let mut code = vec![false; n];
    let mut escaped = vec![false; n];
    let mut formula = vec![0; n];
    let fill = |code: &mut Vec<bool>, from: usize, to: usize| {
        for c in &mut code[from..to.min(n)] {
            *c = true;
        }
    };

    // Lines of HTML blocks, shown as they are: no inline code or formula in them. And the lines
    // that start a new block rather than go on with the text above: inline code never runs over one.
    let mut raw = vec![false; n + 1];
    let mut starts = vec![false; n + 1];

    // Blocks, line by line, as Markdown reads them: a stack of the quotes and list items still
    // open, the outermost first. Each line goes on in as many of them as it can, may open more,
    // and then holds one leaf: code, HTML or text.
    let mut at = 0;
    let mut stack: Vec<Container> = Vec::new();
    let mut fence: Option<(char, usize)> = None;
    let mut fenced = false;
    let mut html: Option<Html> = None;
    // The line before was text that goes on (a paragraph); and how it looked inside each
    // container, as Marked reads one level at a time.
    let mut text = false;
    let mut last: Vec<View> = Vec::new();
    let mut views: Vec<View> = Vec::new();
    while at <= n {
        // A line ends with `\n`, `\r\n` or a lone `\r`, as Marked reads it.
        let end = s[at..]
            .iter()
            .position(|&c| c == '\n' || c == '\r')
            .map_or(n, |p| at + p);
        let next = end
            + if s[end..].starts_with(&['\r', '\n']) {
                2
            } else {
                1
            };
        let line = &s[at..end];
        // `i` is the next character that is no space or tab, at column `col`; the open
        // container's text starts at `base`.
        let (mut i, mut col) = skip_spaces(line, 0, 0);
        let mut base = 0;
        views.clear();
        let view = |i: usize, col: usize, base: usize| View {
            indent: col.saturating_sub(base),
            from: at + i,
            to: end,
        };
        views.push(view(i, col, base));
        // Answers kept for `stays` below, as nested items mostly ask the same: whether the line
        // starts a block, and whether the line above lets it go on.
        let mut block: Option<bool> = None;
        let mut asked: Option<(usize, usize, usize, bool)> = None;
        let mut matched = 0;
        for c in &stack {
            if c.quote {
                if !(col.saturating_sub(base) <= 3 && line.get(i) == Some(&'>')) {
                    break;
                }
                base = col + 1 + usize::from(matches!(line.get(i + 1), Some(' ' | '\t')));
                (i, col) = skip_spaces(line, i + 1, col + 1);
                block = None;
            } else if !is_blank(&line[i..]) && col.saturating_sub(base) >= c.width {
                base += c.width;
            } else if !is_blank(&line[i..]) {
                // Whether Marked keeps a line left of an item's text in the item: nothing blank
                // above it, it starts no block, and the line above is no code, fence, heading,
                // HTML or rule.
                let above = last.get(matched.min(last.len().saturating_sub(1)));
                let stays = above.is_some_and(|above| {
                    if is_blank(&s[above.from..above.to])
                        || (col.saturating_sub(base) <= 3
                            && *block.get_or_insert_with(|| starts_block(&line[i..])))
                    {
                        return false;
                    }
                    // Marked cuts the line above by the item's width, even into its characters.
                    let pad = above.indent.saturating_sub(c.width);
                    let skip = c.width.saturating_sub(above.indent);
                    match asked {
                        Some((f, k, p, lazy)) if f == above.from && k == skip && p == pad => lazy,
                        _ => {
                            let mut cut = vec![' '; pad];
                            let text = &s[above.from..above.to];
                            if skip == 0 {
                                cut.extend_from_slice(text);
                            } else {
                                cut.extend(cut_columns(text, above.indent, skip));
                            }
                            let lazy = !ends_lazy(&cut);
                            asked = Some((above.from, skip, pad, lazy));
                            lazy
                        }
                    }
                });
                if !stays {
                    break;
                }
            } else if c.empty {
                break;
            }
            matched += 1;
            views.push(view(i, col, base));
        }
        let blank = is_blank(&line[i..]);
        let all = matched == stack.len();
        if let Some((c, size)) = fence {
            if all {
                fill(&mut code, at, next);
                if col.saturating_sub(base) <= 3
                    && closing(&line[i..]).is_some_and(|(x, len)| x == c && len >= size)
                {
                    fence = None;
                }
                std::mem::swap(&mut last, &mut views);
                text = false;
                starts[at] = true;
                at = next;
                continue;
            }
            fence = None;
        }
        if let Some(h) = &mut html {
            if matched < h.depth {
                html = None;
            } else {
                for r in &mut raw[at..=end] {
                    *r = true;
                }
                let ends = if blank {
                    h.end.is_empty() && !h.over_blank
                } else {
                    !h.end.is_empty() && lower_ascii(line).contains(&h.end)
                };
                if ends {
                    html = None;
                } else {
                    h.over_blank = false;
                }
                std::mem::swap(&mut last, &mut views);
                text = false;
                starts[at] = true;
                at = next;
                continue;
            }
        }
        let text_before = text;
        // A line that leaves a quote is more of its paragraph unless it starts a block.
        let lazy_text = !all
            && stack[matched].quote
            && text
            && !blank
            && !(col.saturating_sub(base) <= 3 && starts_block(&line[i..]));
        if !all && !lazy_text {
            stack.truncate(matched);
            text = false;
        }
        // New containers. A rule is no list marker, and only some markers end a paragraph.
        let mut opened = false;
        while !lazy_text && col.saturating_sub(base) <= 3 && stack.len() < MAX_CONTAINERS {
            if line.get(i) == Some(&'>') {
                stack.push(Container {
                    quote: true,
                    width: 0,
                    empty: false,
                });
                base = col + 1 + usize::from(matches!(line.get(i + 1), Some(' ' | '\t')));
                (i, col) = skip_spaces(line, i + 1, col + 1);
            } else {
                let rest = &line[i..];
                let Some(width) = list_marker(rest) else {
                    break;
                };
                if is_rule(rest) || (text && !interrupts(rest)) {
                    break;
                }
                let marker_end = col + width;
                let (after_i, after_col) = skip_spaces(line, i + width, marker_end);
                let empty = after_i == line.len();
                let text_col = if empty || after_col - marker_end > 4 {
                    marker_end + 1
                } else {
                    after_col
                };
                stack.push(Container {
                    quote: false,
                    width: text_col.saturating_sub(base),
                    empty,
                });
                base = text_col;
                (i, col) = (after_i, after_col);
            }
            opened = true;
            text = false;
            views.push(view(i, col, base));
        }
        let rest = &line[i..];
        if !opened
            && all
            && !blank
            && let Some(c) = stack.last_mut()
        {
            c.empty = false;
        }
        let indent = col.saturating_sub(base);
        if is_blank(rest) {
            text = false;
        } else if indent >= 4 && !text {
            fill(&mut code, at, next);
        } else {
            let run = if indent <= 3 && !lazy_text {
                fence_open(rest)
            } else {
                None
            };
            let block = if run.is_some() || lazy_text || indent > 3 {
                None
            } else {
                html_start(rest, text)
            };
            if run.is_some() {
                fence = run;
                fenced = true;
                fill(&mut code, at, next);
                text = false;
            } else if let Some((html_end, over_blank)) = block {
                for r in &mut raw[at..=end] {
                    *r = true;
                }
                if let Some(e) = html_end {
                    html = Some(Html {
                        end: e,
                        over_blank,
                        depth: stack.len(),
                    });
                }
                text = false;
            } else {
                text = lazy_text || indent > 3 || (!is_heading(rest) && !is_rule(rest));
            }
        }
        std::mem::swap(&mut last, &mut views);
        if !text_before || opened || !text {
            starts[at] = true;
        }
        at = next;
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

    // Where the next code block, HTML or new block starts, from each character on: inline code
    // never runs into one.
    let mut next_block = vec![n + 1; n + 2];
    for k in (0..=n).rev() {
        next_block[k] = if code.get(k).copied().unwrap_or(false) || raw[k] || starts[k] {
            k
        } else {
            next_block[k + 1]
        };
    }

    // Inline code, then formulas (`$$...$$` and `$...$`), outside what is already code and
    // outside HTML.
    let mut i = 0;
    while i < n {
        if code[i] || raw[i] {
            i += 1;
            continue;
        }
        match s[i] {
            '\\' => i += 2,
            '`' => {
                let size = s[i..].iter().take_while(|&&c| c == '`').count();
                let found = runs
                    .get(&size)
                    .and_then(|runs| {
                        let p = runs.partition_point(|&st| st < i + size);
                        runs.get(p).copied()
                    })
                    .filter(|&close| close + size <= next_block[i + 1]);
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
            '$' => match formula_at(s, i) {
                Some(end) => {
                    fill(&mut code, i, end);
                    formula[i..end].fill(i + 1);
                    i = end;
                }
                None => i += 1,
            },
            _ => i += 1,
        }
    }

    // Link addresses, `<autolinks>` and bare addresses: `==` in them is part of the address.
    let links = LinkEnds::new(s);
    let mut k = 0;
    while k + 1 < n {
        if formula[k] != 0 {
            k = formula_end(&formula, k);
            continue;
        }
        match (s[k] == ']' && s[k + 1] == '(')
            .then(|| links.end(k + 2))
            .flatten()
        {
            Some(end) => {
                address(&mut code, &mut formula, k, end);
                k = end;
            }
            None => k += 1,
        }
    }
    // `<[a-z][a-z0-9+.-]*:[^>\s]*>`, ignoring case.
    let mut k = 0;
    while k < n {
        if formula[k] != 0 {
            k = formula_end(&formula, k);
            continue;
        }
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
            address(&mut code, &mut formula, k, j + 1);
            k = j + 1;
        } else {
            // Every `<` before `j` runs into the same space or end.
            k = j;
        }
    }
    // `\bhttps?:\/\/[^\s<>)]*`, ignoring case.
    let mut k = 0;
    while k < n {
        if formula[k] != 0 {
            k = formula_end(&formula, k);
            continue;
        }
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
                address(&mut code, &mut formula, k, j);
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
    (code, escaped, formula, fenced)
}

/// Whether a fenced block opens anywhere in a note's text, in quotes and list items too.
pub(crate) fn has_fence(body: &str) -> bool {
    masks(&Text::new(body)).3
}

/// Whether `id` is a valid highlight id: `[a-z0-9]{4,16}`, the key of the highlight's note.
pub fn is_highlight_id(id: &str) -> bool {
    (MIN_ID..=MAX_ID).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
}

/// A letter or a number as the interface's `[\p{L}\p{N}]` counts them.
fn letter_or_number() -> &'static Regex {
    static PATTERN: OnceLock<Regex> = OnceLock::new();
    PATTERN.get_or_init(|| Regex::new(r"^[\p{L}\p{N}]$").expect("a valid pattern"))
}

/// Every highlight id written anywhere in `body` as `id=`, whether or not the parser reads a marker
/// there. What is kept for a highlight goes only when its id has left the text, so a marker the
/// parser misses (read as code, or broken by an edit) never costs a note or a status.
pub fn named_ids(body: &str) -> HashSet<&str> {
    body.match_indices("id=")
        .filter(|(at, _)| {
            let mut utf8 = [0; 4];
            let before = body[..*at].chars().next_back();
            before.is_none_or(|c| !letter_or_number().is_match(c.encode_utf8(&mut utf8)))
        })
        .filter_map(|(at, key)| {
            let rest = &body[at + key.len()..];
            let end = rest
                .find(|c: char| !(c.is_ascii_lowercase() || c.is_ascii_digit()))
                .unwrap_or(rest.len());
            Some(&rest[..end]).filter(|id| is_highlight_id(id))
        })
        .collect()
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
    let (code, escaped, formula, _) = masks(&t);

    // For each position, the first one at or after it where a search for a closer stops: a line
    // break, code, or a valid closer. Which it is depends only on the position, so this holds for
    // every opener.
    const NONE: usize = usize::MAX;
    let mut stop = vec![NONE; n + 1];
    let mut is_closer = vec![false; n];
    for j in (0..n.saturating_sub(1)).rev() {
        let c = s[j];
        // A highlight holds an inline formula whole: an `==` in it is TeX.
        let here = if c == '\n' || c == '\r' || (code[j] && !escaped[j] && formula[j] == 0) {
            true
        } else if formula[j] != 0 {
            false
        } else if c == '=' && s[j + 1] == '=' && !escaped[j] && !escaped[j + 1] {
            let before = if j == 0 { None } else { Some(s[j - 1]) };
            let next = s.get(j + 2).copied();
            let refused = before == Some('=')
                || before.is_some_and(is_space)
                || next == Some('=')
                || (next.is_some_and(is_word)
                    && (before.is_some_and(is_ascii_word) || !web_address(&s[j + 2..])));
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
    plain_of(body, &parse_markers(body))
}

/// [`plain_text`] of a body whose markers are already read.
fn plain_of(body: &str, markers: &[Marker]) -> String {
    if markers.is_empty() {
        return body.to_string();
    }
    let mut out = String::with_capacity(body.len());
    let mut at = 0;
    for m in markers {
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

/// The body with each highlight id kept only on its first marker: a later marker with the same id
/// (a highlighted passage copied in the editor) loses the `id=` and keeps its color, or loses its
/// block when nothing is left. The visible text and every marker's text and color stay: when
/// taking a block out would change how the body reads, the later marker keeps an empty `{}` block
/// instead, and if even that would, the body is left as it is (cards and the list of words then
/// ignore the repeated id). Linear in the length of the body.
pub fn dedupe_ids(body: &str) -> std::borrow::Cow<'_, str> {
    use std::borrow::Cow;
    if !body.contains("id=") {
        return Cow::Borrowed(body);
    }
    let markers = parse_markers(body);
    let mut seen = std::collections::HashSet::new();
    let repeated: Vec<&Marker> = markers
        .iter()
        .filter(|m| !m.id.is_empty() && !seen.insert(m.id.as_str()))
        .collect();
    if repeated.is_empty() {
        return Cow::Borrowed(body);
    }
    let rewrite = |empty_block: bool| {
        let mut out = String::with_capacity(body.len());
        let mut at = 0;
        for m in &repeated {
            out.push_str(&body[at..m.attr_from]);
            match m.color {
                Some(color) => {
                    out.push('{');
                    out.push_str(color);
                    out.push('}');
                }
                None if empty_block => out.push_str("{}"),
                None => {}
            }
            at = m.attr_to;
        }
        out.push_str(&body[at..]);
        out
    };
    // What a person sees of each marker, in reading order.
    let shape = |text: &str, list: &[Marker]| -> Vec<(String, Option<&'static str>)> {
        list.iter()
            .map(|m| (text[m.text_from..m.text_to].to_string(), m.color))
            .collect()
    };
    let before = shape(body, &markers);
    let plain = plain_of(body, &markers);
    for empty_block in [false, true] {
        let out = rewrite(empty_block);
        let after = parse_markers(&out);
        if shape(&out, &after) == before && plain_of(&out, &after) == plain {
            return Cow::Owned(out);
        }
    }
    Cow::Borrowed(body)
}

/// The ids written on more than one marker of a body.
pub fn repeated_ids(markers: &[Marker]) -> std::collections::HashSet<&str> {
    let mut seen = std::collections::HashSet::new();
    markers
        .iter()
        .filter(|m| !m.id.is_empty() && !seen.insert(m.id.as_str()))
        .map(|m| m.id.as_str())
        .collect()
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
        // Far above a slow runner's time, far below what reading it in quadratic time would take.
        assert!(start.elapsed().as_secs_f64() < 20.0);
    }

    fn ids(body: &str) -> Vec<String> {
        parse_markers(body).into_iter().map(|m| m.id).collect()
    }

    #[test]
    fn a_repeated_id_stays_only_on_its_first_marker() {
        let body = "A ==cup=={blue id=aaaa} and ==tea=={id=bbbb}. Copy: ==cup=={blue id=aaaa}, ==tea=={id=bbbb} and ==cup=={id=aaaa}.";
        let out = dedupe_ids(body);
        assert_eq!(
            out,
            "A ==cup=={blue id=aaaa} and ==tea=={id=bbbb}. Copy: ==cup=={blue}, ==tea== and ==cup==."
        );
        assert_eq!(ids(&out), ["aaaa", "bbbb", "", "", ""]);
        assert_eq!(plain_text(&out), plain_text(body));
        // A second pass changes nothing.
        assert_eq!(dedupe_ids(&out), out);
    }

    #[test]
    fn a_body_with_no_repeat_is_returned_as_it_is() {
        for body in [
            "",
            "no marks",
            "==a=={id=aaaa} ==b=={id=bbbb} ==c==",
            "id= but no marker",
        ] {
            assert!(matches!(dedupe_ids(body), std::borrow::Cow::Borrowed(_)));
        }
    }

    #[test]
    fn the_visible_text_never_changes() {
        // Taking the block out would let a letter follow the closer (`==cup==s`), so an empty block stays.
        let body = "==cup=={id=aaaa} ==cup=={id=aaaa}s";
        let out = dedupe_ids(body);
        assert_eq!(out, "==cup=={id=aaaa} ==cup=={}s");
        assert_eq!(plain_text(&out), plain_text(body));
        assert_eq!(ids(&out), ["aaaa", ""]);
        // A literal block written after the marker would become its block: an empty block stays too.
        let body = "==a=={id=aaaa} ==a=={id=aaaa}{blue}";
        let out = dedupe_ids(body);
        assert_eq!(out, "==a=={id=aaaa} ==a=={}{blue}");
        assert_eq!(plain_text(&out), plain_text(body));
    }

    #[test]
    fn code_and_escapes_are_left_alone() {
        let body = "==a=={id=aaaa}\n```\n==a=={id=aaaa}\n```\n`==a=={id=aaaa}` \\==a=={id=aaaa} ==a=={id=aaaa}";
        let out = dedupe_ids(body);
        assert_eq!(
            out,
            "==a=={id=aaaa}\n```\n==a=={id=aaaa}\n```\n`==a=={id=aaaa}` \\==a=={id=aaaa} ==a=="
        );
        assert_eq!(plain_text(&out), plain_text(body));
    }

    #[test]
    fn dedupe_never_rewrites_an_id_inside_a_fence() {
        for code in [
            "~~~lua\n==a=={id=aaaa}\n~~~",
            "````\n```\n==a=={id=aaaa}\n```\n````",
            "```lua\n==a=={id=aaaa}\nprint(1)",
            "- item\n\n  ```lua\n  ==a=={id=aaaa}\n  ```",
            "- item\n\n  ~~~\n  ==a=={id=aaaa}\n  ~~~",
            "1. step\n\n    ~~~\n    ==a=={id=aaaa}\n    ~~~",
            "- ~~~\n  ==a=={id=aaaa}\n  ~~~",
            "> ~~~\n> ==a=={id=aaaa}\n> ~~~",
        ] {
            let body = format!("==a=={{id=aaaa}}\n\n{code}");
            assert_eq!(ids(&body), ["aaaa"], "{code}");
            assert_eq!(dedupe_ids(&body), body, "{code}");
        }
        // After the fence, a copy loses its id again.
        let body = "==a=={id=aaaa}\n\n> ~~~\n> ==a=={id=aaaa}\n> ~~~\n\n==a=={id=aaaa}";
        assert_eq!(
            dedupe_ids(body),
            "==a=={id=aaaa}\n\n> ~~~\n> ==a=={id=aaaa}\n> ~~~\n\n==a=="
        );
    }

    #[test]
    fn dedupe_keeps_the_id_on_the_highlight_after_a_copy_in_code() {
        for code in [
            "- > ```\n  > ==a=={id=aaaa}\n  > ```",
            " > ```\n> ==a=={id=aaaa}\n> ```",
            "- item\n\n      ==a=={id=aaaa}",
        ] {
            let body = format!("{code}\n\n==a=={{id=aaaa}}");
            assert_eq!(ids(&body), ["aaaa"], "{code}");
            assert_eq!(dedupe_ids(&body), body, "{code}");
        }
    }

    #[test]
    fn every_shared_case_reads_the_same_with_crlf_and_cr_line_ends() {
        let cases: Vec<Case> = serde_json::from_str(include_str!(
            "../../../apps/desktop/src/lib/highlightCases.json"
        ))
        .unwrap();
        for case in cases {
            for eol in ["\r\n", "\r"] {
                let body = case.body.replace("\r\n", "\n").replace('\n', eol);
                assert_eq!(
                    parse_markers(&body).len(),
                    parse_markers(&case.body).len(),
                    "{} {eol:?}",
                    case.name
                );
            }
        }
    }

    /// Notes at the 20,000-character limit made to cost the block pass the most.
    fn hostile_blocks() -> Vec<String> {
        let fill = |start: String, unit: &str| {
            let mut body = start;
            while body.len() < 19_990 {
                body.push_str(unit);
            }
            body.truncate(19_990);
            body + "\n\n==a=="
        };
        vec![
            fill("- ".repeat(100), "x\n"),
            fill("- ".repeat(100) + "a\n", "x\n"),
            fill("> ".repeat(100) + "a\n", "x\n"),
            fill("- ".repeat(100) + "a\n", "\n"),
            fill(String::new(), "> "),
            fill(String::new(), ">\t"),
            fill(String::new(), "- ~~~\n"),
            fill(String::new(), &("- ".repeat(100) + "x\n")),
        ]
    }

    #[test]
    fn hostile_lists_quotes_and_fences_are_read_quickly() {
        for body in hostile_blocks() {
            let start = std::time::Instant::now();
            assert_eq!(parse_markers(&body).len(), 1, "{}", &body[..12]);
            assert!(
                start.elapsed().as_secs_f64() < 2.0,
                "slow on {}",
                &body[..12]
            );
        }
    }

    #[test]
    fn reads_the_generated_cases_as_the_interface_does() {
        let cases: Vec<serde_json::Value> = serde_json::from_str(include_str!(
            "../../../apps/desktop/src/lib/highlightRandomCases.json"
        ))
        .unwrap();
        assert!(cases.len() >= 300);
        for case in cases {
            let body = case["body"].as_str().unwrap();
            let read: Vec<serde_json::Value> = parse_markers(body)
                .into_iter()
                .map(|m| {
                    serde_json::json!({
                        "text": &body[m.text_from..m.text_to],
                        "color": m.color.unwrap_or_default(),
                        "id": m.id,
                    })
                })
                .collect();
            assert_eq!(serde_json::Value::from(read), case["markers"], "{body:?}");
        }
    }

    #[test]
    fn ids_are_named_as_the_interface_names_them() {
        let named = named_ids("id=id=abcd \u{24d0}id=efgh {id=ijkl} grid=mnop");
        let mut named: Vec<_> = named.into_iter().collect();
        named.sort();
        assert_eq!(named, ["abcd", "efgh", "ijkl"]);
    }

    #[test]
    fn dedupe_follows_the_parser_on_every_shared_case() {
        let cases: Vec<Case> = serde_json::from_str(include_str!(
            "../../../apps/desktop/src/lib/highlightCases.json"
        ))
        .unwrap();
        for case in &cases {
            // Each case twice: every id in the second copy is a repeat.
            let body = format!("{}\n\n{}", case.body, case.body);
            let out = dedupe_ids(&body);
            assert_eq!(
                plain_text(&out),
                plain_text(&body),
                "plain of {}",
                case.name
            );
            let found = ids(&out);
            assert_eq!(found.len(), ids(&body).len(), "markers of {}", case.name);
            let named: Vec<&String> = found.iter().filter(|i| !i.is_empty()).collect();
            let unique: std::collections::HashSet<&&String> = named.iter().collect();
            if out != body {
                assert_eq!(named.len(), unique.len(), "repeats left in {}", case.name);
            }
        }
    }

    #[test]
    fn repeated_ids_are_found() {
        let markers = parse_markers("==a=={id=aaaa} ==b=={id=bbbb} ==c=={id=aaaa} ==d==");
        let found = repeated_ids(&markers);
        assert_eq!(found.len(), 1);
        assert!(found.contains("aaaa"));
    }

    #[test]
    fn dedupe_is_quick_on_many_and_hostile_markers() {
        let many: String = (0..2000)
            .map(|i| format!("==w{i}=={{blue id=id{:04}}} ", i % 1000))
            .collect();
        let hostile = [
            many,
            "==a=={id=aaaa} ".repeat(50_000),
            "==a=={id=aaaa}a ".repeat(30_000),
            "==a=={id=aaaa}{blue} ".repeat(30_000),
            "==a=={id=".repeat(20_000),
            "$==a=={id=aaaa}".repeat(20_000),
        ];
        for body in &hostile {
            let start = std::time::Instant::now();
            let out = dedupe_ids(body);
            assert_eq!(plain_text(&out), plain_text(body));
            assert!(
                start.elapsed().as_secs_f64() < 30.0,
                "slow on {}",
                &body[..12]
            );
        }
        let out = dedupe_ids(&hostile[0]);
        assert_eq!(ids(&out).iter().filter(|i| !i.is_empty()).count(), 1000);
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
        // A long run of link openers, with an `==` so that the note is read at all.
        let links = ["](", "](<", "](a \"", "](a (", "](a ", "](   ", "](\\"]
            .map(|unit| format!("{}==a==", unit.repeat(200_000 / unit.len())));
        for body in hostile.iter().chain(&links) {
            let start = std::time::Instant::now();
            parse_markers(body);
            assert!(
                start.elapsed().as_secs_f64() < 5.0,
                "slow on {}",
                &body[..8]
            );
        }
    }
}
