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
//! attribute block and of the list items open on a line (at most `MAX_ITEMS`).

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

/// An open fenced code block: its character and length, the `>` before it and the spaces before
/// the first of them (a `>` further left starts another quote), the column where the text of its
/// list item starts (0 out of a list), and whether it started a line (and so closes only with a
/// fence that starts one).
#[derive(Clone, Copy)]
struct Fence {
    char: char,
    size: usize,
    quotes: usize,
    lead: usize,
    content: usize,
    top: bool,
}

/// An HTML block going on: the lower-cased text that ends it (empty for a blank line), whether it
/// also goes on over the blank line right after it, and the quotes and item text it started in.
struct Html {
    end: String,
    over_blank: bool,
    quotes: usize,
    col: usize,
}

/// Items nested deeper than any note needs are text, so a line of markers costs no more than a few.
const MAX_ITEMS: usize = 100;

/// The block tags that start an HTML block anywhere, as marked has them.
const HTML_BLOCK_TAGS: &str = "address|article|aside|base|basefont|blockquote|body|caption|center|col|colgroup|dd|details|dialog|dir|div|dl|dt|fieldset|figcaption|figure|footer|form|frame|frameset|h[1-6]|head|header|hr|html|iframe|legend|li|link|main|menu|menuitem|meta|nav|noframes|ol|optgroup|option|p|param|search|section|summary|table|tbody|td|tfoot|th|thead|title|tr|track|ul";

/// A line's blockquote markers (`>`, after up to three spaces, with one space or tab after it),
/// at most `limit`, and where the rest of the line starts.
fn quoted(line: &[char], limit: usize) -> (usize, usize) {
    let mut quotes = 0;
    let mut at = 0;
    while quotes < limit {
        let spaces = line[at..].iter().take_while(|&&c| c == ' ').count();
        if spaces > 3 || line.get(at + spaces) != Some(&'>') {
            break;
        }
        at += spaces + 1;
        if matches!(line.get(at), Some(' ' | '\t')) {
            at += 1;
        }
        quotes += 1;
    }
    (quotes, at)
}

/// Skips the spaces and tabs of `s` from `i`, at column `col`: a tab goes on to the next multiple
/// of four past `origin`. Where it stops, and the column there.
fn skip_spaces(s: &[char], mut i: usize, mut col: usize, origin: usize) -> (usize, usize) {
    while let Some(&c) = s.get(i) {
        match c {
            ' ' => col += 1,
            '\t' => col += 4 - col.saturating_sub(origin) % 4,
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
    let (i, col) = skip_spaces(cut, 0, 0, 0);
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

/// A line that starts at column `col` with `text`, cut at column `at` as marked cuts it: spaces
/// before, or the text cut short. Columns past the start count UTF-16 units, as in the interface;
/// half of a character outside the Basic Multilingual Plane stays as U+FFFD.
fn cut_at(col: usize, text: &[char], at: usize) -> Vec<char> {
    if col >= at {
        let mut out = vec![' '; col - at];
        out.extend_from_slice(text);
        return out;
    }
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
    let mut skip = at - col;
    let mut k = 0;
    while skip > 0 && k < spread.len() {
        let w = spread[k].len_utf16();
        if w > skip {
            let mut out = vec!['\u{FFFD}'];
            out.extend_from_slice(&spread[k + 1..]);
            return out;
        }
        skip -= w;
        k += 1;
    }
    spread[k..].to_vec()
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

    // Lines of HTML blocks, shown as they are: no inline code or formula in them. And the lines
    // that start a new block rather than go on with the text above: inline code never runs over one.
    let mut raw = vec![false; n + 1];
    let mut starts = vec![false; n + 1];

    // Fenced code blocks, line by line. A fence at the start of a line closes only with a fence
    // that starts a line. One in a quote or a list item (`> ~~~`, `- ~~~`, or indented under a
    // list item) closes with a fence indented at most three past the item's text, after as many
    // `>`. It also ends with its quote or its item: at a line with fewer `>`, or one that is not
    // blank and starts left of the item's text, unless marked takes that line into the code as
    // well. That line is then read again as a line of its own. In doubt, a fence opens late and
    // ends early: the worst that does is show code as text, never hide a highlight.
    let mut at = 0;
    let mut fence: Option<Fence> = None;
    // The column where the text of each list item still open starts, innermost last, in the
    // quotes they were read in (and the spaces before the first `>` of a quote in an item).
    let mut items: Vec<usize> = Vec::new();
    let mut item_quotes = 0;
    let mut quote_lead: Option<usize> = None;
    // The line before was text that goes on (a paragraph), so a list marker in the same item may
    // only be more of it; and where that item's text starts: a marker left of it ends the item.
    let mut text = false;
    let mut text_col = 0;
    let mut text_quotes = 0;
    // The column and the text of the line before (`ends_lazy`), and whether it was blank.
    let mut last_col = 0;
    let mut last_text = (0, 0);
    let mut last_blank = true;
    // An item with nothing after its marker, on the line before: a blank line after it ends it.
    let mut empty = false;
    let mut html: Option<Html> = None;
    while at <= n {
        let end = s[at..]
            .iter()
            .position(|&c| c == '\n')
            .map_or(n, |p| at + p);
        let line = &s[at..end];
        let line_lead = line.iter().take_while(|&&c| c == ' ').count();
        if let Some(f) = fence {
            let (quotes, from) = quoted(line, f.quotes);
            let rest = &line[from..];
            let (li, lcol) = skip_spaces(rest, 0, 0, 0);
            let in_quote = quotes == f.quotes && (quotes == 0 || line_lead >= f.lead);
            let blank = is_blank(rest);
            // A line left of the item's text goes on in its code as marked takes it: when the
            // line before could go on.
            let goes_on = f.top
                || lcol >= f.content
                || blank
                || (!last_blank
                    && items
                        .iter()
                        .filter(|&&c| c > lcol)
                        .chain(std::iter::once(&f.content))
                        .all(|&c| !ends_lazy(&cut_at(last_col, &s[last_text.0..last_text.1], c)))
                    && !(lcol
                        - items
                            .iter()
                            .copied()
                            .filter(|&c| c <= lcol)
                            .max()
                            .unwrap_or(0)
                        <= 3
                        && starts_block(&rest[li..])));
            if in_quote && goes_on {
                fill(&mut code, at, end + 1);
                last_col = lcol;
                last_text = (at + from + li, end);
                last_blank = blank;
                let indented = if f.top {
                    li <= 3 && rest[..li].iter().all(|&c| c == ' ')
                } else {
                    lcol <= f.content + 3
                };
                if let Some((c, len)) = closing(&rest[li..])
                    && c == f.char
                    && len >= f.size
                    && indented
                {
                    fence = None;
                }
                text = false;
                starts[at] = true;
                at = end + 1;
                continue;
            }
            fence = None;
        }
        if let Some(h) = &mut html {
            let (quotes, from) = quoted(line, h.quotes);
            let rest = &line[from..];
            let blank = is_blank(rest);
            if quotes < h.quotes || (!blank && skip_spaces(rest, 0, 0, 0).1 < h.col) {
                html = None;
            } else {
                for r in &mut raw[at..=end] {
                    *r = true;
                }
                last_blank = blank;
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
                text = false;
                starts[at] = true;
                at = end + 1;
                continue;
            }
        }
        let (quotes, from) = quoted(line, usize::MAX);
        let rest = &line[from..];
        // A deeper quote starts its own text, and its own lists, as does a `>` left of the one
        // that started a quote in a list item. A line after a list in a quote may go on in its
        // item, where marked takes a block start in at any indent.
        let deeper = quotes > item_quotes
            || (quotes > 0 && quotes == item_quotes && quote_lead.is_some_and(|l| line_lead < l));
        let quoted_item = quotes < item_quotes && !items.is_empty();
        let keep = quoted_item && text && !starts_block(&rest[skip_spaces(rest, 0, 0, 0).0..]);
        if deeper {
            text = false;
        }
        if (quotes != item_quotes && !keep) || deeper {
            quote_lead = (quotes > item_quotes && items.last().is_some_and(|&c| c <= line_lead))
                .then_some(line_lead);
            items.clear();
            item_quotes = quotes;
        }
        let mut text_before = text;
        last_blank = is_blank(rest);
        if last_blank {
            text = false;
            if empty {
                items.pop();
            }
            empty = false;
        } else {
            // A line that starts left of an item's text ends that item, unless it is more of the
            // item's paragraph: then it starts no list, code or HTML. A block start ends the
            // paragraph, by its place in the item the line stays in.
            let (mut i, mut col) = skip_spaces(rest, 0, 0, 0);
            let stays = items.iter().take_while(|&&c| c <= col).count();
            let within = if stays > 0 { items[stays - 1] } else { 0 };
            let leaving = stays < items.len();
            let lazy = leaving
                && text_before
                && items[stays..]
                    .iter()
                    .all(|&c| !ends_lazy(&cut_at(last_col, &s[last_text.0..last_text.1], c)))
                && !(col - within <= 3 && starts_block(&rest[i..]));
            if leaving && !lazy {
                items.truncate(stays);
                text_before = false;
            }
            // List markers, each opening an item whose text starts after one to four spaces (one
            // column past the marker when more follow, or none). A marker four or more past the
            // text of the item it is in is text, and a rule is no marker. Tabs are counted from
            // the text of the item a marker is in; after the marker of an item in an item their
            // columns are not sure, so no fence opens on the line.
            let mut listy = false;
            let mut unsure = false;
            empty = false;
            loop {
                if lazy {
                    break;
                }
                let parent = items.last().copied().unwrap_or(0);
                let width = if col.saturating_sub(parent) <= 3 && items.len() < MAX_ITEMS {
                    list_marker(&rest[i..])
                } else {
                    None
                };
                let more = text_before && !listy && col >= text_col && quotes == text_quotes;
                let Some(width) = width else { break };
                if is_rule(&rest[i..]) || (more && !interrupts(&rest[i..])) {
                    break;
                }
                let (ai, acol) = skip_spaces(rest, i + width, col + width, parent);
                if parent > 0 && rest[i + width..ai].contains(&'\t') {
                    unsure = true;
                }
                empty = ai == rest.len();
                let plain = ai == rest.len() || acol - (col + width) > 4;
                items.push(if plain { col + width + 1 } else { acol });
                listy = true;
                (i, col) = (ai, acol);
                if plain {
                    break;
                }
            }
            let content = items.last().copied().unwrap_or(0);
            let after = &rest[i..];
            // Four or more past the text it is in: no fence, and indented code unless it is more
            // of a paragraph.
            let deep = col >= content + 4;
            let indented = deep && (listy || !text_before);
            let run = if lazy { None } else { fence_open(after) };
            if let Some((c, size)) = run {
                if quotes == 0
                    && !listy
                    && i <= 3
                    && rest[..i].iter().all(|&c| c == ' ')
                    && items.is_empty()
                {
                    fence = Some(Fence {
                        char: c,
                        size,
                        quotes: 0,
                        lead: 0,
                        content: 0,
                        top: true,
                    });
                } else if !deep && !unsure && (quotes > 0 || !items.is_empty()) {
                    fence = Some(Fence {
                        char: c,
                        size,
                        quotes,
                        lead: line_lead,
                        content,
                        top: false,
                    });
                }
            }
            let block = if run.is_some() || deep || lazy {
                None
            } else {
                html_start(after, text_before)
            };
            if let Some((html_end, over_blank)) = &block {
                for r in &mut raw[at..=end] {
                    *r = true;
                }
                if let Some(e) = html_end {
                    html = Some(Html {
                        end: e.clone(),
                        over_blank: *over_blank,
                        quotes,
                        col: content,
                    });
                }
            }
            // A fence, even one not taken as such, starts a block of its own.
            text = lazy
                || (deep && !indented && !(quoted_item && starts_block(after)))
                || (run.is_none()
                    && !deep
                    && block.is_none()
                    && !after.is_empty()
                    && !is_heading(after)
                    && !is_rule(after)
                    && after[0] != '>');
            let (li, lcol) = skip_spaces(rest, 0, 0, 0);
            last_col = lcol;
            last_text = (at + from + li, end);
            if !text_before || listy || deeper {
                starts[at] = true;
            }
            if !text_before || listy || quotes != text_quotes {
                text_col = content;
                text_quotes = quotes;
            }
        }
        if !text {
            starts[at] = true;
        }
        if fence.is_some() {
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

/// Every highlight id written anywhere in `body` as `id=`, whether or not the parser reads a marker
/// there. What is kept for a highlight goes only when its id has left the text, so a marker the
/// parser misses (read as code, or broken by an edit) never costs a note or a status.
pub fn named_ids(body: &str) -> HashSet<&str> {
    body.match_indices("id=")
        .filter(|(at, _)| !body[..*at].ends_with(char::is_alphanumeric))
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
    let plain = plain_text(body);
    for empty_block in [false, true] {
        let out = rewrite(empty_block);
        let after = parse_markers(&out);
        if shape(&out, &after) == before && plain_text(&out) == plain {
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
        assert!(start.elapsed().as_secs_f64() < 2.0);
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
                start.elapsed().as_secs_f64() < 3.0,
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
