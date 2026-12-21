//! The YouTube videos a note's Markdown links to, so the app can offer to add one. Only text is
//! read: nothing is requested. Every candidate passes [`parse_link`], so only the links a person
//! could have typed into the app are found. Code blocks and code spans are not read.

use crate::link::{MAX_LINK_BYTES, parse_link};

/// The most videos offered for one note.
pub const MAX_FOUND: usize = 3;
/// Text over this many bytes is not read (a note is far shorter).
const MAX_TEXT_BYTES: usize = 200_000;

/// The ids of the first [`MAX_FOUND`] different videos linked in `markdown`, in order.
pub fn find_links(markdown: &str) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    if markdown.len() > MAX_TEXT_BYTES {
        return found;
    }
    for paragraph in prose(markdown) {
        // A link ends at a space or at what Markdown puts around one.
        for token in without_code_spans(&paragraph).split(|c: char| {
            c.is_whitespace()
                || matches!(
                    c,
                    '<' | '>' | '(' | ')' | '[' | ']' | '{' | '}' | '"' | '\'' | '|'
                )
        }) {
            let Some(id) = video_in(token) else { continue };
            if !found.contains(&id) {
                found.push(id);
                if found.len() == MAX_FOUND {
                    return found;
                }
            }
        }
    }
    found
}

/// The video a word of the text links to, with the punctuation around it taken off one mark at a
/// time (an id may itself end in `_` or `-`, so nothing is cut from a link that already reads).
fn video_in(token: &str) -> Option<String> {
    let lower = token.to_ascii_lowercase();
    if token.len() > MAX_LINK_BYTES || !lower.contains("youtu") {
        return None;
    }
    let mut link = match lower.find("https://") {
        Some(at) => &token[at..],
        None => token.trim_start_matches(['*', '_', '~', '=', ':', ',', '.', ';', '!', '?']),
    };
    for _ in 0..8 {
        if let Ok(id) = parse_link(link) {
            return Some(id);
        }
        let last = link.chars().next_back()?;
        if !matches!(
            last,
            '.' | ',' | ';' | ':' | '!' | '?' | '*' | '_' | '~' | '=' | '/' | '…' | '。'
        ) {
            return None;
        }
        link = &link[..link.len() - last.len_utf8()];
    }
    None
}

/// The paragraphs of the text that are not code blocks, fenced or indented.
fn prose(markdown: &str) -> Vec<String> {
    let mut paragraphs = Vec::new();
    let mut current = String::new();
    let mut fence: Option<(char, usize)> = None;
    // Whether an indented line here would be a code block: after a blank line, outside a list.
    let mut blank = true;
    let mut in_list = false;
    let mut indented_code = false;
    for line in markdown.lines() {
        let body = line.trim_start_matches([' ', '>']);
        let mark = body.chars().next().filter(|c| matches!(c, '`' | '~'));
        let run = mark.map_or(0, |m| body.chars().take_while(|c| *c == m).count());
        if let Some((open, length)) = fence {
            if mark == Some(open) && run >= length && body[run..].trim().is_empty() {
                fence = None;
            }
            continue;
        }
        let empty = body.trim().is_empty();
        let indented = line.starts_with("    ") || line.starts_with('\t');
        if indented && !in_list && !empty && (blank || indented_code) {
            indented_code = true;
            continue;
        }
        indented_code &= empty;
        if run >= 3 {
            fence = mark.map(|m| (m, run));
            paragraphs.push(std::mem::take(&mut current));
            continue;
        }
        if empty {
            paragraphs.push(std::mem::take(&mut current));
        } else {
            if is_list_item(body) {
                in_list = true;
            } else if !indented && blank {
                in_list = false;
            }
            current.push_str(line);
            current.push('\n');
        }
        blank = empty;
    }
    paragraphs.push(current);
    paragraphs
}

fn is_list_item(line: &str) -> bool {
    let digits = line.trim_start_matches(|c: char| c.is_ascii_digit());
    line.starts_with("- ")
        || line.starts_with("* ")
        || line.starts_with("+ ")
        || (digits.len() < line.len() && (digits.starts_with(". ") || digits.starts_with(") ")))
}

/// A paragraph with its code spans made spaces. A run of backticks closes at the next run of the
/// same length; one with no partner is just text.
fn without_code_spans(text: &str) -> String {
    // Each run of backticks as (start, length).
    let mut runs: Vec<(usize, usize)> = Vec::new();
    for (at, c) in text.char_indices() {
        if c != '`' {
            continue;
        }
        match runs.last_mut() {
            Some((start, length)) if *start + *length == at => *length += 1,
            _ => runs.push((at, 1)),
        }
    }
    let mut out = String::new();
    let mut kept = 0;
    let mut i = 0;
    while i < runs.len() {
        let (start, length) = runs[i];
        if let Some(j) = (i + 1..runs.len()).find(|j| runs[*j].1 == length) {
            out.push_str(&text[kept..start]);
            out.push(' ');
            kept = runs[j].0 + length;
            i = j + 1;
        } else {
            i += 1;
        }
    }
    out.push_str(&text[kept..]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: &str = "abcDEF_12-x";
    const B: &str = "dQw4w9WgXcQ";

    #[test]
    fn bare_and_markdown_links_are_found_with_their_punctuation_off() {
        for text in [
            format!("https://youtu.be/{A}"),
            format!("see youtu.be/{A}."),
            format!("Watch https://www.youtube.com/watch?v={A}&t=3, then stop."),
            format!("[a talk](https://youtube.com/watch?v={A})"),
            format!("<https://youtu.be/{A}>"),
            format!("**https://youtu.be/{A}**"),
            format!("_youtu.be/{A}_"),
            format!("==https://youtu.be/{A}=={{id=abcd}}"),
            format!("link:https://m.youtube.com/shorts/{A}!"),
            format!("> quoted https://youtu.be/{A}?"),
            format!("- item\n\n    https://youtu.be/{A}"),
        ] {
            assert_eq!(find_links(&text), vec![A], "{text}");
        }
        // An id that ends in a mark is kept whole.
        assert_eq!(find_links("youtu.be/abcDEF_123_"), vec!["abcDEF_123_"]);
    }

    #[test]
    fn code_is_not_read() {
        let url = format!("https://youtu.be/{A}");
        for text in [
            format!("`{url}`"),
            format!("``a ` b {url}``"),
            format!("`a\n{url}` end"),
            format!("```\n{url}\n```"),
            format!("~~~text\n{url}\n~~~"),
            format!("````\n```\n{url}\n````"),
            format!("```\n{url}"),
            format!("> ```\n> {url}\n> ```"),
            format!("text\n\n    {url}\n\n    {url}"),
        ] {
            assert!(find_links(&text).is_empty(), "{text}");
        }
        assert_eq!(find_links(&format!("a ` alone {url}")), vec![A]);
        assert_eq!(find_links(&format!("```\nx\n```\n{url}")), vec![A]);
    }

    #[test]
    fn only_links_the_app_accepts_each_once_and_at_most_three() {
        for text in [
            "youtube",
            "https://youtube.com.evil.test/watch?v=abcDEF_12-x",
            "http://youtu.be/abcDEF_12-x",
            "https://youtu.be/short",
            "https://youtube.com/playlist?list=PL1",
            "https://youtube.com/@someone",
        ] {
            assert!(find_links(text).is_empty(), "{text}");
        }
        let many = format!(
            "youtu.be/{A} youtu.be/{A} youtu.be/{B} youtu.be/___________ youtu.be/-----------"
        );
        assert_eq!(find_links(&many), vec![A, B, "___________"]);
        assert!(find_links(&format!("youtu.be/{A} {}", "x".repeat(MAX_TEXT_BYTES))).is_empty());
    }
}
