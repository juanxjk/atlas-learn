//! Transcripts of the videos in notes: for each YouTube video of a note, its id, title and
//! transcript. They belong to the person's own copy, like a highlight note: they live in their own
//! table, create no revision, are not part of the content hash, are never exported or imported, and
//! never reach the MCP server or search. Deleting the item deletes them, and `undo_batch` keeps a
//! note that has one.
//!
//! The transcript is plain text only. Its lines are stored as a JSON list of `{t, text}`, where `t`
//! is the start in seconds or `null` for a line with no time, so a line whose text begins like a
//! time can never be mistaken for one.

use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};
use unicode_normalization::UnicodeNormalization;

use crate::format::invisible;
use crate::{Db, Error, Result};

/// Most characters (code points, after NFC) a transcript can hold.
pub const MAX_TRANSCRIPT_CHARS: usize = 1_000_000;
/// Most lines a transcript can hold.
pub const MAX_TRANSCRIPT_LINES: usize = 20_000;
/// Longest line of a transcript, time apart, in characters.
pub const MAX_LINE_CHARS: usize = 2_000;
/// Longest title, in characters.
pub const MAX_TITLE_CHARS: usize = 300;
/// Largest start a line can have: 99:59:59.
pub const MAX_SECONDS: u32 = 99 * 3600 + 59 * 60 + 59;
/// What a stored transcript may weigh when read back, so a hostile database file cannot fill memory.
const MAX_STORED_BYTES: i64 = 8_000_000;
/// What a stored language code may weigh, in bytes (35 characters).
const MAX_STORED_LANG_BYTES: i64 = 100;
/// What a stored title may weigh, in bytes (300 characters of at most 4 bytes, with room).
const MAX_STORED_TITLE_BYTES: i64 = 2_000;

/// Where a transcript came from.
pub const SOURCES: [&str; 2] = ["fetched", "pasted"];

/// One line of a transcript.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Line {
    /// Start in seconds, or `None` when the line has no time.
    pub t: Option<u32>,
    pub text: String,
}

/// What is kept for one video of a note, as the interface reads it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VideoNote {
    pub video_id: String,
    pub title: String,
    pub lang: String,
    pub source: String,
    pub transcript: Vec<Line>,
}

/// What the interface or the fetch gives to store.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VideoInput {
    pub video_id: String,
    pub title: String,
    #[serde(default)]
    pub lang: String,
    pub source: String,
    pub transcript: Vec<Line>,
}

/// A YouTube video id: 11 characters of `A-Z a-z 0-9 _ -`.
pub fn is_video_id(id: &str) -> bool {
    id.len() == 11
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

pub fn is_lang(lang: &str) -> bool {
    lang.is_empty()
        || (lang.len() <= 35 && lang.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-'))
}

/// Direction overrides, embeddings and isolates, which can make text read differently from how it
/// is stored. The other invisible characters (a direction mark in Arabic text, say) are allowed in
/// a caption.
pub fn bidi_control(c: char) -> bool {
    matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}

/// Formats seconds as `m:ss`, or `h:mm:ss` from an hour on.
pub fn format_time(t: u32) -> String {
    let (h, m, s) = (t / 3600, t / 60 % 60, t % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

/// Reads `m:ss` or `h:mm:ss` (ASCII digits only; seconds and, with hours, minutes under 60; minutes
/// under 60 without hours; hours up to 99). Anything else is not a time.
pub fn parse_time(text: &str) -> Option<u32> {
    let parts: Vec<&str> = text.split(':').collect();
    if !(2..=3).contains(&parts.len()) {
        return None;
    }
    let number = |p: &str, min_len: usize, max_len: usize| -> Option<u32> {
        if p.len() < min_len || p.len() > max_len || !p.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        p.parse().ok()
    };
    let (h, m, s) = if parts.len() == 3 {
        (
            number(parts[0], 1, 2)?,
            number(parts[1], 2, 2)?,
            number(parts[2], 2, 2)?,
        )
    } else {
        (0, number(parts[0], 1, 2)?, number(parts[1], 2, 2)?)
    };
    (m < 60 && s < 60).then_some(h * 3600 + m * 60 + s)
}

/// Cleans one line of text: NFC, controls and direction overrides refused, trimmed.
fn clean_text(text: &str) -> Result<String> {
    let text: String = text.nfc().collect();
    if text
        .chars()
        .any(|c| c.is_control() || bidi_control(c) || matches!(c, '\u{2028}' | '\u{2029}'))
    {
        return Err(Error::Rejected(
            "a transcript cannot contain control characters".into(),
        ));
    }
    Ok(text.trim().to_string())
}

/// Turns pasted text into transcript lines. A BOM is dropped, CRLF and CR become line breaks and a
/// tab becomes a space. A line that starts with a time (`m:ss` or `h:mm:ss`, then a space or the end)
/// keeps it; any other line has no time. Empty lines are dropped. Anything over a limit, or with a
/// control character, is refused and nothing is returned.
pub fn parse_transcript(pasted: &str) -> Result<Vec<Line>> {
    let pasted = pasted.strip_prefix('\u{feff}').unwrap_or(pasted);
    let normalized: String = pasted
        .replace("\r\n", "\n")
        .replace('\r', "\n")
        .replace('\t', " ");
    let mut lines = Vec::new();
    for raw in normalized.split('\n') {
        let raw = raw.trim();
        if raw.is_empty() {
            continue;
        }
        let (head, rest) = raw.split_once(' ').unwrap_or((raw, ""));
        let (t, text) = match parse_time(head) {
            Some(t) => (Some(t), rest),
            None => (None, raw),
        };
        let text = clean_text(text)?;
        if text.is_empty() {
            continue;
        }
        lines.push(Line { t, text });
    }
    check_lines(&lines)?;
    Ok(lines)
}

/// Turns what a person copies or saves into text that `parse_transcript` reads: a WebVTT or SRT
/// file (its header, cue numbers, settings and `-->` timing lines go, each cue becomes `m:ss text`
/// from its start time, tags such as `<c>` and `<00:00:01.500>` are removed and the few common
/// entities are decoded once), or YouTube's "Show transcript" copy, where a time stands alone on a
/// line above its text. A bracket such as `[Music]` stays text. Then the usual limits apply.
pub fn transcript_from_paste(pasted: &str) -> Result<Vec<Line>> {
    let text = pasted.strip_prefix('\u{feff}').unwrap_or(pasted);
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    let joined =
        if text.trim_start().starts_with("WEBVTT") || text.lines().any(|l| l.contains("-->")) {
            from_cues(&text)?
        } else {
            join_lone_times(&text)
        };
    parse_transcript(&joined)
}

/// The start of a cue timing line: `hh:mm:ss.mmm`, `mm:ss.mmm` or SRT's `hh:mm:ss,mmm`, in seconds.
fn cue_start(timing: &str) -> Result<u32> {
    let bad = || Error::Rejected("a caption has a time that cannot be read".into());
    let start = timing.split("-->").next().unwrap_or("").trim();
    let whole = start.split(['.', ',']).next().unwrap_or("");
    let parts: Vec<&str> = whole.split(':').collect();
    if !(2..=3).contains(&parts.len()) {
        return Err(bad());
    }
    let mut total: u64 = 0;
    for (i, part) in parts.iter().enumerate() {
        if part.is_empty() || part.len() > 4 || !part.bytes().all(|b| b.is_ascii_digit()) {
            return Err(bad());
        }
        let value = part.parse::<u64>().map_err(|_| bad())?;
        if i > 0 && value >= 60 {
            return Err(bad());
        }
        total = total * 60 + value;
    }
    u32::try_from(total)
        .ok()
        .filter(|t| *t <= MAX_SECONDS)
        .ok_or_else(|| Error::Rejected("a transcript time is too large".into()))
}

/// Removes `<...>` tags and decodes `&amp; &lt; &gt; &quot; &#39; &nbsp;` once.
fn cue_text(line: &str) -> String {
    let mut without = String::with_capacity(line.len());
    let mut rest = line;
    while let Some(open) = rest.find('<') {
        without.push_str(&rest[..open]);
        // A tag starts with a letter, a digit or a slash (`<c>`, `</c>`, `<00:00:01.500>`); a spaced `<` is text.
        let starts_tag = rest[open + 1..]
            .bytes()
            .next()
            .is_some_and(|b| b.is_ascii_alphanumeric() || b == b'/');
        match rest[open + 1..].find(['<', '>']) {
            Some(i) if starts_tag && rest.as_bytes()[open + 1 + i] == b'>' => {
                rest = &rest[open + i + 2..];
            }
            _ => {
                without.push('<');
                rest = &rest[open + 1..];
            }
        }
    }
    without.push_str(rest);
    const ENTITIES: [(&str, &str); 6] = [
        ("&amp;", "&"),
        ("&lt;", "<"),
        ("&gt;", ">"),
        ("&quot;", "\""),
        ("&#39;", "'"),
        ("&nbsp;", " "),
    ];
    let mut out = String::with_capacity(without.len());
    let mut tail = without.as_str();
    while let Some(at) = tail.find('&') {
        out.push_str(&tail[..at]);
        let candidate = &tail[at..];
        match ENTITIES
            .iter()
            .find(|(name, _)| candidate.starts_with(name))
        {
            Some((name, value)) => {
                out.push_str(value);
                tail = &candidate[name.len()..];
            }
            None => {
                out.push('&');
                tail = &candidate[1..];
            }
        }
    }
    out.push_str(tail);
    out
}

/// One `m:ss text` line for each cue of a WebVTT or SRT text; blocks with no timing line (the
/// header, notes, styles, a bare cue number) are skipped.
fn from_cues(text: &str) -> Result<String> {
    fn flush(block: &mut Vec<&str>, out: &mut String) -> Result<()> {
        if let Some(at) = block.iter().position(|l| l.contains("-->")) {
            let start = cue_start(block[at])?;
            let spoken: Vec<String> = block[at + 1..]
                .iter()
                .map(|l| cue_text(l).trim().to_string())
                .filter(|l| !l.is_empty())
                .collect();
            if !spoken.is_empty() {
                out.push_str(&format!("{} {}\n", format_time(start), spoken.join(" ")));
            }
        }
        block.clear();
        Ok(())
    }
    let mut out = String::new();
    let mut block: Vec<&str> = Vec::new();
    for line in text.lines() {
        if line.trim().is_empty() {
            flush(&mut block, &mut out)?;
        } else {
            block.push(line);
        }
    }
    flush(&mut block, &mut out)?;
    Ok(out)
}

/// Puts a time that stands alone on its line in front of the text on the next line.
fn join_lone_times(text: &str) -> String {
    let lines: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < lines.len() {
        let lone = parse_time(lines[i]).is_some();
        match lines.get(i + 1) {
            Some(next) if lone && parse_time(next).is_none() => {
                out.push_str(&format!("{} {}\n", lines[i], next));
                i += 2;
            }
            _ => {
                out.push_str(lines[i]);
                out.push('\n');
                i += 1;
            }
        }
    }
    out
}

fn check_lines(lines: &[Line]) -> Result<()> {
    if lines.len() > MAX_TRANSCRIPT_LINES {
        return Err(Error::Rejected(format!(
            "a transcript has at most {MAX_TRANSCRIPT_LINES} lines"
        )));
    }
    let mut total = 0usize;
    for line in lines {
        let n = line.text.chars().count();
        if n > MAX_LINE_CHARS {
            return Err(Error::Rejected(format!(
                "a transcript line has at most {MAX_LINE_CHARS} characters"
            )));
        }
        if line.t.is_some_and(|t| t > MAX_SECONDS) {
            return Err(Error::Rejected("a transcript time is too large".into()));
        }
        total += n;
        if total > MAX_TRANSCRIPT_CHARS {
            return Err(Error::Rejected(format!(
                "a transcript has at most {MAX_TRANSCRIPT_CHARS} characters"
            )));
        }
    }
    Ok(())
}

/// Checks lines given by the interface or the fetch, as stored: NFC, one line each, no controls.
pub fn clean_lines(lines: &[Line]) -> Result<Vec<Line>> {
    let cleaned = lines
        .iter()
        .map(|l| {
            let text = clean_text(&l.text)?;
            Ok(Line { t: l.t, text })
        })
        .collect::<Result<Vec<_>>>()?;
    let cleaned: Vec<Line> = cleaned.into_iter().filter(|l| !l.text.is_empty()).collect();
    check_lines(&cleaned)?;
    Ok(cleaned)
}

fn clean_title(title: &str) -> Result<String> {
    let title: String = title.nfc().collect();
    if title.chars().any(|c| c.is_control() || invisible(c)) {
        return Err(Error::Rejected(
            "a video title cannot contain control or invisible characters".into(),
        ));
    }
    let title = title.trim().to_string();
    if title.chars().count() > MAX_TITLE_CHARS {
        return Err(Error::Rejected(format!(
            "a video title has at most {MAX_TITLE_CHARS} characters"
        )));
    }
    Ok(title)
}

impl Db {
    /// What is kept for one video of a note, or `None` when nothing is (an item that is not a note
    /// has nothing kept). A row of a database that was not made by this program (a bad id, source or
    /// language, or a transcript that is too heavy) is refused, so it never reaches the interface.
    pub fn video_of(&self, item_id: i64, video_id: &str) -> Result<Option<VideoNote>> {
        crate::trash::refuse_trashed(&self.conn, item_id)?;
        // Sizes first, in bytes, before any value is read: a profile file made elsewhere may hold a huge title,
        // language or transcript, and none of them is loaded until its size is known.
        let row = self
            .conn
            .query_row(
                "SELECT video_id, source, octet_length(lang), octet_length(title),
                        octet_length(transcript)
                 FROM video_transcripts WHERE item_id = ?1 AND video_id = ?2",
                params![item_id, video_id],
                |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, i64>(2)?,
                        r.get::<_, i64>(3)?,
                        r.get::<_, i64>(4)?,
                    ))
                },
            )
            .optional()?;
        let Some((video_id, source, lang_size, title_size, size)) = row else {
            return Ok(None);
        };
        let bad = || Error::Rejected("the stored video of this note is not valid".into());
        // Bytes, not characters: a value with a NUL or multibyte text must not slip under the cap.
        if !is_video_id(&video_id)
            || !SOURCES.contains(&source.as_str())
            || lang_size > MAX_STORED_LANG_BYTES
            || size > MAX_STORED_BYTES
            || title_size > MAX_STORED_TITLE_BYTES
        {
            return Err(bad());
        }
        let (title, lang, text): (String, String, String) = self.conn.query_row(
            "SELECT title, lang, transcript FROM video_transcripts WHERE item_id = ?1 AND video_id = ?2",
            params![item_id, video_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )?;
        if !is_lang(&lang) {
            return Err(bad());
        }
        let transcript: Vec<Line> = serde_json::from_str(&text).map_err(|_| bad())?;
        // The same rules as when it was stored: a file made elsewhere may break any of them.
        let transcript = clean_lines(&transcript).map_err(|_| bad())?;
        let title = clean_title(&title).map_err(|_| bad())?;
        Ok(Some(VideoNote {
            video_id,
            title,
            lang,
            source,
            transcript,
        }))
    }

    /// Stores one video of a note, replacing what was kept for that video. All or nothing, in one write
    /// transaction: the item must be a note, the id, language and source must be valid, and the
    /// title and lines must pass the checks above.
    pub fn set_video(&mut self, item_id: i64, input: &VideoInput) -> Result<()> {
        let checked = Checked::new(input)?;
        let tx = self
            .conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        crate::highlight_notes::require_note(&tx, item_id)?;
        checked.write(&tx, item_id)?;
        tx.commit()?;
        Ok(())
    }
}

/// A video that passed every check, ready to write.
struct Checked<'a> {
    input: &'a VideoInput,
    title: String,
    stored: String,
}

impl<'a> Checked<'a> {
    fn new(input: &'a VideoInput) -> Result<Self> {
        if !is_video_id(&input.video_id) {
            return Err(Error::Rejected("that is not a YouTube video id".into()));
        }
        if !is_lang(&input.lang) {
            return Err(Error::Rejected("that is not a language code".into()));
        }
        if !SOURCES.contains(&input.source.as_str()) {
            return Err(Error::Rejected("unknown transcript source".into()));
        }
        let title = clean_title(&input.title)?;
        let lines = clean_lines(&input.transcript)?;
        let stored = serde_json::to_string(&lines)?;
        Ok(Checked {
            input,
            title,
            stored,
        })
    }

    fn write(&self, tx: &rusqlite::Transaction, item_id: i64) -> Result<()> {
        tx.execute(
            "INSERT INTO video_transcripts (item_id, video_id, title, lang, source, transcript)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT (item_id, video_id) DO UPDATE SET title = ?3, lang = ?4,
               source = ?5, transcript = ?6",
            params![
                item_id,
                self.input.video_id,
                self.title,
                self.input.lang,
                self.input.source,
                self.stored
            ],
        )?;
        Ok(())
    }
}

#[cfg(test)]
#[path = "../../tests/unit/notes/video_notes.rs"]
mod tests;
