//! Video notes: a note that also keeps a YouTube video id, its title and a transcript. The video
//! belongs to the person's own copy, like a highlight note: it lives in its own table, creates no
//! revision, is not part of the content hash, is never exported or imported, and never reaches the
//! MCP server or search. Deleting the item deletes it, and `undo_batch` keeps a note that has one.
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

/// What a video note keeps, as the interface reads it.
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
    /// The video of a note, or `None` when it has none (an item that is not a note never has one). A row of a
    /// database that was not made by this program (a bad id, source or language, or a transcript
    /// that is too heavy) is refused, so it never reaches the interface.
    pub fn video_of(&self, item_id: i64) -> Result<Option<VideoNote>> {
        let row = self
            .conn
            .query_row(
                "SELECT video_id, title, lang, source, octet_length(transcript),
                        octet_length(title)
                 FROM note_videos WHERE item_id = ?1",
                params![item_id],
                |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                        r.get::<_, String>(3)?,
                        r.get::<_, i64>(4)?,
                        r.get::<_, i64>(5)?,
                    ))
                },
            )
            .optional()?;
        let Some((video_id, title, lang, source, size, title_size)) = row else {
            return Ok(None);
        };
        let bad = || Error::Rejected("the stored video of this note is not valid".into());
        if !is_video_id(&video_id) || !is_lang(&lang) || !SOURCES.contains(&source.as_str()) {
            return Err(bad());
        }
        // Bytes, not characters: a value with a NUL or multibyte text must not slip under the cap,
        // and the transcript is not read at all until its size is known.
        if size > MAX_STORED_BYTES || title_size > MAX_STORED_TITLE_BYTES {
            return Err(bad());
        }
        let text: String = self.conn.query_row(
            "SELECT transcript FROM note_videos WHERE item_id = ?1",
            params![item_id],
            |r| r.get(0),
        )?;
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

    /// Stores the video of a note, replacing the one it had. All or nothing, in one write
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

    /// Refuses what cannot take a new video: an item that is not a note, or a note that has one.
    pub fn can_attach_video(&self, item_id: i64) -> Result<()> {
        attachable(&self.conn, item_id)
    }

    /// Gives a note that has no video this one, in one write transaction. The note's title, text
    /// and revision are not touched.
    pub fn attach_video(&mut self, item_id: i64, input: &VideoInput) -> Result<()> {
        let checked = Checked::new(input)?;
        let tx = self
            .conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        attachable(&tx, item_id)?;
        checked.write(&tx, item_id)?;
        tx.commit()?;
        Ok(())
    }

    /// Deletes the video of a note and the transcript saved with it. The note stays as it is.
    pub fn remove_video(&mut self, item_id: i64) -> Result<()> {
        let tx = self
            .conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        crate::highlight_notes::require_note(&tx, item_id)?;
        if tx.execute(
            "DELETE FROM note_videos WHERE item_id = ?1",
            params![item_id],
        )? == 0
        {
            return Err(Error::Rejected("this note has no video".into()));
        }
        tx.commit()?;
        Ok(())
    }

    /// Adds a note to a topic and gives it this video, in one transaction: if the video is refused,
    /// no note is made. The body is what the person starts their notes from (a note cannot be empty).
    pub fn create_video_note(
        &mut self,
        topic: i64,
        title: &str,
        body: &str,
        video: &VideoInput,
        now: i64,
    ) -> Result<i64> {
        let checked = Checked::new(video)?;
        let item = crate::notes::note(title, body, Vec::new());
        self.create_with(topic, &item, now, |tx, id| checked.write(tx, id))
    }
}

fn attachable(conn: &rusqlite::Connection, item_id: i64) -> Result<()> {
    crate::highlight_notes::require_note(conn, item_id)?;
    let taken: bool = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM note_videos WHERE item_id = ?1)",
        params![item_id],
        |r| r.get(0),
    )?;
    if taken {
        return Err(Error::Rejected("this note already has a video".into()));
    }
    Ok(())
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
            "INSERT INTO note_videos (item_id, video_id, title, lang, source, transcript)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT (item_id) DO UPDATE SET video_id = ?2, title = ?3, lang = ?4,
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
mod tests {
    use super::*;
    use crate::ImportOptions;

    const ID: &str = "abcDEF_12-x";

    fn db_with_note() -> (Db, i64) {
        let mut db = Db::in_memory().unwrap();
        let json = r#"{"version":1,"topic":["T"],"items":[
            {"type":"note","key":"n","title":"Tea","body":"A cup of tea."},
            {"type":"card","key":"c","front":"f","back":"b"}]}"#;
        let options = ImportOptions {
            create_topics: true,
            update_existing: false,
        };
        db.import(json, "mcp:test", options, 1).unwrap();
        let id = db
            .conn
            .query_row("SELECT id FROM items WHERE key = 'n'", [], |r| r.get(0))
            .unwrap();
        (db, id)
    }

    fn card_id(db: &Db) -> i64 {
        db.conn
            .query_row("SELECT id FROM items WHERE key = 'c'", [], |r| r.get(0))
            .unwrap()
    }

    fn input(lines: Vec<Line>) -> VideoInput {
        VideoInput {
            video_id: ID.into(),
            title: "A talk".into(),
            lang: "en".into(),
            source: "pasted".into(),
            transcript: lines,
        }
    }

    fn line(t: Option<u32>, text: &str) -> Line {
        Line {
            t,
            text: text.into(),
        }
    }

    fn items_state(db: &Db) -> (i64, String) {
        db.conn
            .query_row(
                "SELECT revision, content FROM items WHERE key = 'n'",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap()
    }

    #[test]
    fn video_limits_hold_at_the_limit_and_fail_one_over() {
        // 1,000,000 characters in 20,000 lines of 50.
        let line50 = "a".repeat(50);
        let at: String = (0..20_000).map(|_| format!("{line50}\n")).collect();
        assert_eq!(parse_transcript(&at).unwrap().len(), 20_000);
        let over: String = (0..20_001).map(|_| "a\n").collect();
        assert!(parse_transcript(&over).is_err(), "20,001 lines");
        // A line of 2,000 code points, and 2,001.
        assert!(parse_transcript(&"a".repeat(2_000)).is_ok());
        assert!(parse_transcript(&"a".repeat(2_001)).is_err());
        // Emoji count as one character each, not as bytes or UTF-16 units.
        assert!(parse_transcript(&"😀".repeat(2_000)).is_ok());
        assert!(parse_transcript(&"😀".repeat(2_001)).is_err());
        // 500 lines of 2,000 is exactly 1,000,000; one more character is over.
        let full: String = (0..500)
            .map(|_| format!("{}\n", "a".repeat(2_000)))
            .collect();
        assert_eq!(parse_transcript(&full).unwrap().len(), 500);
        assert!(parse_transcript(&format!("{full}a")).is_err());
        // Title: 300 and 301.
        let (mut db, id) = db_with_note();
        let mut v = input(vec![]);
        v.title = "t".repeat(300);
        db.set_video(id, &v).unwrap();
        v.title = "t".repeat(301);
        assert!(db.set_video(id, &v).is_err());
        assert_eq!(db.video_of(id).unwrap().unwrap().title.len(), 300);
    }

    #[test]
    fn the_limit_counts_the_text_after_nfc() {
        // Two code points that fold to one: 2,000 of them make a 2,000-character line.
        let text = "e\u{301}".repeat(2_000);
        let lines = parse_transcript(&text).unwrap();
        assert_eq!(lines[0].text.chars().count(), 2_000);
        assert_eq!(lines[0].text, "é".repeat(2_000));
    }

    #[test]
    fn empty_and_minimal_transcripts() {
        assert!(parse_transcript("").unwrap().is_empty());
        assert!(parse_transcript("  \n\t\n\r\n").unwrap().is_empty());
        assert_eq!(
            parse_transcript("0:00 a\n").unwrap(),
            vec![line(Some(0), "a")]
        );
        assert_eq!(
            parse_transcript("hello").unwrap(),
            vec![line(None, "hello")]
        );
        // A time alone is a line with no text, so it is dropped.
        assert!(parse_transcript("1:30").unwrap().is_empty());
    }

    #[test]
    fn controls_are_refused_and_line_endings_are_normalized() {
        for bad in [
            "a\u{0}b",
            "a\u{1b}[31m",
            "a\u{85}b",
            "a\u{2028}b",
            "a\u{202e}b",
            "a\u{2067}b",
        ] {
            assert!(parse_transcript(bad).is_err(), "{bad:?}");
        }
        let lines = parse_transcript("\u{feff}0:01 one\r\n0:02\ttwo\r0:03 three").unwrap();
        assert_eq!(
            lines,
            vec![
                line(Some(1), "one"),
                line(Some(2), "two"),
                line(Some(3), "three")
            ]
        );
        // A zero-width space or a direction mark is allowed in a caption, not in a title.
        assert!(parse_transcript("a\u{200f}b").is_ok());
        let (mut db, id) = db_with_note();
        let mut v = input(vec![]);
        v.title = "a\u{202e}b".into();
        assert!(db.set_video(id, &v).is_err());
        v.title = "a\u{200b}b".into();
        assert!(db.set_video(id, &v).is_err());
        v.title = "a\nb".into();
        assert!(db.set_video(id, &v).is_err());
    }

    #[test]
    fn times_are_pinned() {
        for (text, want) in [
            ("0:00", Some(0)),
            ("00:00", Some(0)),
            ("59:59", Some(3599)),
            ("1:02:03", Some(3723)),
            ("99:59:59", Some(MAX_SECONDS)),
            ("60:00", None),
            ("1:60", None),
            ("1:5", None),
            ("-1:00", None),
            ("100:00:00", None),
            ("1:02:03.500", None),
            ("99999999999:00", None),
            ("١:٠٠", None),
            ("１:００", None),
        ] {
            assert_eq!(parse_time(text), want, "{text}");
        }
        assert_eq!(format_time(0), "0:00");
        assert_eq!(format_time(90), "1:30");
        assert_eq!(format_time(3600), "1:00:00");
        // A stored time round-trips, and text that looks like a time stays text.
        let lines = parse_transcript("1:30 12:30 is lunch\n12:30 is lunch").unwrap();
        assert_eq!(
            lines,
            vec![
                line(Some(90), "12:30 is lunch"),
                line(Some(750), "is lunch")
            ]
        );
        let (mut db, id) = db_with_note();
        db.set_video(id, &input(vec![line(None, "12:30 is lunch")]))
            .unwrap();
        let back = db.video_of(id).unwrap().unwrap();
        assert_eq!(back.transcript, vec![line(None, "12:30 is lunch")]);
    }

    #[test]
    fn hostile_text_is_stored_as_text_and_changes_nothing_else() {
        let (mut db, id) = db_with_note();
        let before = items_state(&db);
        let hostile = [
            "<script>alert(1)</script>",
            "<img src=x onerror=alert(1)>",
            "javascript:alert(1)",
            "[x](javascript:alert(1))",
            "==w=={id=abcd}",
            r"$\def\x{}$",
        ];
        let lines: Vec<Line> = hostile.iter().map(|t| line(Some(1), t)).collect();
        let mut v = input(lines.clone());
        v.title = "<b>t</b> ==w=={id=abcd}".into();
        db.set_video(id, &v).unwrap();
        let back = db.video_of(id).unwrap().unwrap();
        assert_eq!(back.transcript, lines);
        assert_eq!(back.title, v.title);
        assert_eq!(
            items_state(&db),
            before,
            "no revision, no change to the item"
        );
        assert!(db.highlight_notes(id).unwrap().is_empty());
    }

    #[test]
    fn only_a_note_can_have_a_video() {
        let (mut db, note) = db_with_note();
        let card = card_id(&db);
        for bad in [card, 0, -1, 9999] {
            assert!(db.set_video(bad, &input(vec![])).is_err(), "{bad}");
        }
        assert!(db.video_of(card).unwrap().is_none());
        assert!(db.video_of(note).unwrap().is_none());
        let rows: i64 = db
            .conn
            .query_row("SELECT count(*) FROM note_videos", [], |r| r.get(0))
            .unwrap();
        assert_eq!(rows, 0);
    }

    #[test]
    fn a_bad_id_language_or_source_is_refused() {
        let (mut db, id) = db_with_note();
        for bad_id in [
            "abc",
            "abcDEF_12-xy",
            "abcDEF_12-?",
            "abc?list=PL",
            "a/../../xyz",
            "",
        ] {
            let mut v = input(vec![]);
            v.video_id = bad_id.into();
            assert!(db.set_video(id, &v).is_err(), "{bad_id:?}");
        }
        let mut v = input(vec![]);
        v.lang = "en\"><x".into();
        assert!(db.set_video(id, &v).is_err());
        v.lang = "x".repeat(36);
        assert!(db.set_video(id, &v).is_err());
        v.lang = "pt-BR".into();
        v.source = "evil".into();
        assert!(db.set_video(id, &v).is_err());
        assert!(db.video_of(id).unwrap().is_none(), "nothing was written");
    }

    #[test]
    fn deleting_the_item_deletes_its_video_and_a_new_note_does_not_inherit_it() {
        let (mut db, id) = db_with_note();
        db.set_video(id, &input(vec![line(Some(1), "a")])).unwrap();
        db.conn.execute("PRAGMA foreign_keys = ON", []).unwrap();
        // As undo does: the item's schedule and revisions go first.
        for sql in [
            "DELETE FROM schedule WHERE item_id = ?1",
            "DELETE FROM item_revisions WHERE item_id = ?1",
            "DELETE FROM items WHERE id = ?1",
        ] {
            db.conn.execute(sql, [id]).unwrap();
        }
        let rows: i64 = db
            .conn
            .query_row("SELECT count(*) FROM note_videos", [], |r| r.get(0))
            .unwrap();
        assert_eq!(rows, 0);
        // The id is free again for the next note, which starts with no video.
        let json = r#"{"version":1,"topic":["T"],"items":[
            {"type":"note","key":"m","title":"M","body":"b"}]}"#;
        let options = ImportOptions {
            create_topics: true,
            update_existing: false,
        };
        db.import(json, "mcp:test", options, 2).unwrap();
        let new: i64 = db
            .conn
            .query_row("SELECT id FROM items WHERE key = 'm'", [], |r| r.get(0))
            .unwrap();
        assert!(db.video_of(new).unwrap().is_none());
    }

    #[test]
    fn undoing_a_batch_keeps_a_note_with_a_video_and_removes_the_other() {
        let mut db = Db::in_memory().unwrap();
        let json = r#"{"version":1,"topic":["T"],"items":[
            {"type":"note","key":"a","title":"A","body":"x"},
            {"type":"note","key":"b","title":"B","body":"y"}]}"#;
        let options = ImportOptions {
            create_topics: true,
            update_existing: false,
        };
        db.import(json, "mcp:test", options, 1).unwrap();
        let batch = db.agent_batches().unwrap()[0].id;
        let a: i64 = db
            .conn
            .query_row("SELECT id FROM items WHERE key = 'a'", [], |r| r.get(0))
            .unwrap();
        db.set_video(a, &input(vec![line(Some(1), "a")])).unwrap();
        let report = db.undo_batch(batch).unwrap();
        assert_eq!((report.removed, report.kept), (1, 1), "{report:?}");
        assert!(db.video_of(a).unwrap().is_some());
        let left: i64 = db
            .conn
            .query_row("SELECT count(*) FROM items", [], |r| r.get(0))
            .unwrap();
        assert_eq!(left, 1);
    }

    #[test]
    fn an_update_by_key_leaves_the_video_alone_and_a_second_run_is_unchanged() {
        let (mut db, id) = db_with_note();
        db.set_video(id, &input(vec![line(Some(1), "a")])).unwrap();
        let json = r#"{"version":1,"topic":["T"],"items":[
            {"type":"note","key":"n","title":"Tea","body":"A new body."}]}"#;
        let options = ImportOptions {
            create_topics: true,
            update_existing: true,
        };
        let first = db.import(json, "mcp:test", options, 2).unwrap();
        assert_eq!(first.updated, 1);
        assert!(db.video_of(id).unwrap().is_some());
        let second = db.import(json, "mcp:test", options, 3).unwrap();
        assert_eq!((second.updated, second.unchanged), (0, 1));
        assert_eq!(db.video_of(id).unwrap().unwrap().transcript.len(), 1);
    }

    #[test]
    fn search_never_reads_the_video() {
        let (mut db, id) = db_with_note();
        let mut v = input(vec![line(Some(1), "zebrafish")]);
        v.title = "quokka".into();
        db.set_video(id, &v).unwrap();
        for word in ["zebrafish", "quokka"] {
            assert!(db.search_items(word, None, 10).unwrap().hits.is_empty());
        }
        assert_eq!(db.search_items("tea", None, 10).unwrap().hits.len(), 1);
    }

    #[test]
    fn a_failed_write_changes_nothing_and_a_replace_works() {
        let (mut db, id) = db_with_note();
        db.set_video(id, &input(vec![line(Some(1), "first")]))
            .unwrap();
        let mut bad = input(vec![line(Some(1), "second")]);
        bad.title = "a\u{0}b".into();
        assert!(db.set_video(id, &bad).is_err());
        assert_eq!(
            db.video_of(id).unwrap().unwrap().transcript,
            vec![line(Some(1), "first")]
        );
        let mut next = input(vec![line(Some(2), "second")]);
        next.source = "fetched".into();
        db.set_video(id, &next).unwrap();
        let back = db.video_of(id).unwrap().unwrap();
        assert_eq!(back.source, "fetched");
        assert_eq!(back.transcript, vec![line(Some(2), "second")]);
    }

    #[test]
    fn a_stored_row_is_held_to_the_same_rules_when_read_back() {
        let (db, id) = db_with_note();
        let put = |transcript: &str| {
            db.conn.execute("DELETE FROM note_videos", []).unwrap();
            db.conn
                .execute(
                    "INSERT INTO note_videos (item_id, video_id, title, lang, source, transcript)
                     VALUES (?1, ?2, 't', 'en', 'pasted', ?3)",
                    params![id, ID, transcript],
                )
                .unwrap();
        };
        // Lines the storing code would have refused.
        put(r#"[{"t":1,"text":"a\u202eb"}]"#);
        assert!(db.video_of(id).is_err(), "bidi override");
        put(r#"[{"t":1,"text":"a\u0001b"}]"#);
        assert!(db.video_of(id).is_err(), "control character");
        put(r#"[{"t":4000000,"text":"late"}]"#);
        assert!(db.video_of(id).is_err(), "time over the largest");
        let many = format!("[{}]", vec![r#"{"t":1,"text":"x"}"#; 20_001].join(","));
        put(&many);
        assert!(db.video_of(id).is_err(), "more lines than allowed");
        put(r#"[{"t":1,"text":"ok"}]"#);
        assert!(db.video_of(id).is_ok());
        // Size is bytes: multibyte text and a NUL cannot hide a heavy value.
        let heavy = format!(r#"[{{"t":1,"text":"{}"}}]"#, "é".repeat(4_100_000));
        put(&heavy);
        assert!(db.video_of(id).is_err(), "multibyte over the cap");
        let nul = format!("[\u{0}{}", "a".repeat(8_100_000));
        db.conn.execute("DELETE FROM note_videos", []).unwrap();
        db.conn
            .execute(
                "INSERT INTO note_videos (item_id, video_id, title, lang, source, transcript)
                 VALUES (?1, ?2, 't', 'en', 'pasted', ?3)",
                params![id, ID, nul],
            )
            .unwrap();
        assert!(db.video_of(id).is_err(), "a NUL does not hide the size");
        // A title that is heavy in bytes.
        db.conn.execute("DELETE FROM note_videos", []).unwrap();
        db.conn
            .execute(
                "INSERT INTO note_videos (item_id, video_id, title, lang, source, transcript)
                 VALUES (?1, ?2, ?3, 'en', 'pasted', '[]')",
                params![id, ID, "é".repeat(5_000)],
            )
            .unwrap();
        assert!(db.video_of(id).is_err());
    }

    #[test]
    fn a_hostile_database_row_never_reaches_the_interface() {
        let (db, id) = db_with_note();
        let put = |video_id: &str, source: &str, lang: &str, transcript: &str| {
            db.conn.execute("DELETE FROM note_videos", []).unwrap();
            db.conn
                .execute(
                    "INSERT INTO note_videos (item_id, video_id, title, lang, source, transcript)
                     VALUES (?1, ?2, 't', ?3, ?4, ?5)",
                    params![id, video_id, lang, source, transcript],
                )
                .unwrap();
        };
        put(ID, "pasted", "en", "[]");
        assert!(db.video_of(id).unwrap().is_some());
        // 11 characters, but not an id.
        for bad in ["abc?list=PL", "a/../../xyz", "<script>xx>"] {
            put(bad, "pasted", "en", "[]");
            assert!(db.video_of(id).is_err(), "{bad}");
        }
        put(ID, "pasted", "en\"><x", "[]");
        assert!(db.video_of(id).is_err());
        put(ID, "pasted", "en", "not json");
        assert!(db.video_of(id).is_err());
        // The table itself refuses a source it does not know and an id of the wrong length.
        assert!(
            db.conn
                .execute(
                    "INSERT INTO note_videos (item_id, video_id, source) VALUES (?1, ?2, 'evil')",
                    params![id + 100, ID],
                )
                .is_err()
        );
        // A transcript too heavy to read back.
        let heavy = format!("[{{\"t\":1,\"text\":\"{}\"}}]", "a".repeat(8_100_000));
        put(ID, "pasted", "en", &heavy);
        assert!(db.video_of(id).is_err());
    }

    #[test]
    fn a_schema_3_file_without_the_table_gets_it_once_on_open() {
        let dir = std::env::temp_dir().join(format!("atlas-video-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("p.db");
        {
            let db = Db::open(&path).unwrap();
            db.conn.execute("DROP TABLE note_videos", []).unwrap();
        }
        for _ in 0..2 {
            let mut db = Db::open(&path).unwrap();
            let (db_ref, id) = {
                let json = r#"{"version":1,"topic":["T"],"items":[
                    {"type":"note","key":"n","title":"N","body":"b"}]}"#;
                let options = ImportOptions {
                    create_topics: true,
                    update_existing: true,
                };
                db.import(json, "app", options, 1).unwrap();
                let id: i64 = db
                    .conn
                    .query_row("SELECT id FROM items WHERE key = 'n'", [], |r| r.get(0))
                    .unwrap();
                (&mut db, id)
            };
            db_ref
                .set_video(id, &input(vec![line(Some(1), "a")]))
                .unwrap();
            assert!(db_ref.video_of(id).unwrap().is_some());
        }
        // The shared open never adds it, and still opens either shape.
        {
            let db = Db::open(&path).unwrap();
            db.conn.execute("DROP TABLE note_videos", []).unwrap();
        }
        assert!(Db::open_shared(&path).is_ok());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The same table is read by `videoTime.test.ts`, so both languages read a time the same way.
    #[test]
    fn times_match_the_shared_table() {
        let table: serde_json::Value =
            serde_json::from_str(include_str!("../tests/video_time_cases.json")).unwrap();
        let parse = table["parse"].as_array().unwrap();
        assert!(parse.len() >= 30);
        for case in parse {
            let text = case["text"].as_str().unwrap();
            let want = case["seconds"].as_u64().map(|s| s as u32);
            assert_eq!(parse_time(text), want, "parse {text:?}");
        }
        for case in table["format"].as_array().unwrap() {
            let seconds = case["seconds"].as_u64().unwrap() as u32;
            assert_eq!(format_time(seconds), case["text"].as_str().unwrap());
            assert_eq!(parse_time(&format_time(seconds)), Some(seconds));
        }
    }

    fn texts(lines: &[Line]) -> Vec<(Option<u32>, &str)> {
        lines.iter().map(|l| (l.t, l.text.as_str())).collect()
    }

    #[test]
    fn webvtt_becomes_timed_lines() {
        let vtt = "\u{feff}WEBVTT\r\nKind: captions\r\nLanguage: en\r\n\r\nSTYLE\r\n::cue { color: red }\r\n\r\nNOTE a comment\r\n\r\nintro-1\r\n00:00:01.000 --> 00:00:03.500 align:start position:0%\r\n<c.colorE5E5E5>Hello</c> <00:00:02.000><c>there</c>\r\n\r\n2\r\n01:05.250 --> 01:08.000\r\n[Music]\r\nsecond &amp; line &lt;b&gt;\r\n\r\n01:02:03.000 --> 01:02:04.000\r\n&amp;lt; once\r\n";
        let lines = transcript_from_paste(vtt).unwrap();
        assert_eq!(
            texts(&lines),
            vec![
                (Some(1), "Hello there"),
                (Some(65), "[Music] second & line <b>"),
                (Some(3723), "&lt; once"),
            ]
        );
    }

    #[test]
    fn srt_becomes_timed_lines() {
        let srt = "1\n00:00:00,500 --> 00:00:02,000\nFirst line\n\n2\n00:00:02,500 --> 00:00:04,000\nSecond\nover two lines\n\n10\n00:10:00,000 --> 00:10:01,000\nTen minutes\n";
        assert_eq!(
            texts(&transcript_from_paste(srt).unwrap()),
            vec![
                (Some(0), "First line"),
                (Some(2), "Second over two lines"),
                (Some(600), "Ten minutes"),
            ]
        );
    }

    #[test]
    fn a_cue_with_hostile_text_stays_text() {
        let vtt = "WEBVTT\n\n00:00:01.000 --> 00:00:02.000\n<script>alert(1)</script><img src=x onerror=alert(2)> a < b > c\n";
        let lines = transcript_from_paste(vtt).unwrap();
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].text, "alert(1) a < b > c");
        // A control character in a cue is refused like anywhere else.
        assert!(
            transcript_from_paste("WEBVTT\n\n00:00:01.000 --> 00:00:02.000\nbad\u{7}\n").is_err()
        );
    }

    #[test]
    fn a_cue_time_that_is_not_one_is_refused_with_nothing_kept() {
        for bad in [
            "xx:00 --> 00:02\ntext",
            "1 --> 2\ntext",
            "00:75:00.000 --> 00:76:00.000\ntext",
            "100:00:00.000 --> 100:00:01.000\ntext",
            "-0:01 --> 0:02\ntext",
            "٠٠:٠١ --> 00:02\ntext",
        ] {
            assert!(transcript_from_paste(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn the_show_transcript_copy_joins_each_time_to_its_text() {
        let copy = "0:00\nHello and welcome\n0:03\n[Music]\n1:02:03\nvery late\n\n12:30 stays as it is\nand an untimed line\n";
        assert_eq!(
            texts(&transcript_from_paste(copy).unwrap()),
            vec![
                (Some(0), "Hello and welcome"),
                (Some(3), "[Music]"),
                (Some(3723), "very late"),
                (Some(750), "stays as it is"),
                (None, "and an untimed line"),
            ]
        );
    }

    #[test]
    fn plain_pasted_text_goes_through_unchanged() {
        let plain = "\u{feff}0:05 hello\r\n\r\nno time\r\n1:00 [Music]\r\n";
        assert_eq!(
            texts(&transcript_from_paste(plain).unwrap()),
            vec![(Some(5), "hello"), (None, "no time"), (Some(60), "[Music]")]
        );
        assert!(transcript_from_paste("").unwrap().is_empty());
        assert!(transcript_from_paste("WEBVTT\n").unwrap().is_empty());
        // The same limits as `parse_transcript`.
        let over: String = (0..20_001).map(|_| "a\n").collect();
        assert!(transcript_from_paste(&over).is_err());
    }

    #[test]
    fn a_video_note_is_made_with_its_video_or_not_at_all() {
        let (mut db, _) = db_with_note();
        let topic: i64 = db
            .conn
            .query_row("SELECT topic_id FROM items WHERE key = 'n'", [], |r| {
                r.get(0)
            })
            .unwrap();
        let count = |db: &Db| -> (i64, i64, i64) {
            let n = |sql: &str| db.conn.query_row(sql, [], |r| r.get(0)).unwrap();
            (
                n("SELECT count(*) FROM items"),
                n("SELECT count(*) FROM item_revisions"),
                n("SELECT count(*) FROM note_videos"),
            )
        };
        let before = count(&db);
        let good = input(vec![line(Some(3), "hi")]);
        let id = db
            .create_video_note(topic, "A talk", "My notes", &good, 5)
            .unwrap();
        assert_eq!(count(&db), (before.0 + 1, before.1 + 1, before.2 + 1));
        assert_eq!(db.video_of(id).unwrap().unwrap().transcript.len(), 1);
        let created: String = db
            .conn
            .query_row("SELECT content FROM items WHERE id = ?1", [id], |r| {
                r.get(0)
            })
            .unwrap();
        assert!(created.contains("A talk") && created.contains("My notes"));
        // Each refusal leaves no note behind.
        let mut bad_id = good.clone();
        bad_id.video_id = "short".into();
        let mut bad_title = good.clone();
        bad_title.title = "x\u{7}".into();
        let mut bad_source = good.clone();
        bad_source.source = "scraped".into();
        let mut bad_line = good.clone();
        bad_line.transcript = vec![line(Some(1), "a\nb")];
        let mut bad_time = good.clone();
        bad_time.transcript = vec![line(Some(MAX_SECONDS + 1), "late")];
        for bad in [bad_id, bad_title, bad_source, bad_line, bad_time] {
            let now = count(&db);
            assert!(
                db.create_video_note(topic, "A talk", "My notes", &bad, 6)
                    .is_err()
            );
            assert_eq!(count(&db), now);
        }
        // A note title the note format refuses, and a topic that is not there.
        let now = count(&db);
        assert!(
            db.create_video_note(topic, &"t".repeat(30_000), "My notes", &good, 6)
                .is_err()
        );
        assert!(
            db.create_video_note(99_999, "A talk", "My notes", &good, 6)
                .is_err()
        );
        // An empty body is refused as in any note, and nothing is left.
        assert!(db.create_video_note(topic, "A talk", "", &good, 6).is_err());
        assert_eq!(count(&db), now);
    }

    #[test]
    fn a_video_is_attached_and_removed_without_touching_the_note() {
        let mut db = Db::in_memory().unwrap();
        let topic = db.create_topic(None, "T").unwrap();
        let note = db
            .create_note(topic, "My title", "youtu.be/x", Vec::new(), 1)
            .unwrap();
        let before = db.items(topic).unwrap();
        let video = input(vec![line(Some(1), "a")]);
        db.can_attach_video(note).unwrap();
        db.attach_video(note, &video).unwrap();
        assert_eq!(db.video_of(note).unwrap().unwrap().transcript.len(), 1);
        // A second one is refused, and the first stays.
        assert!(db.can_attach_video(note).is_err());
        assert!(db.attach_video(note, &input(vec![])).is_err());
        assert_eq!(db.video_of(note).unwrap().unwrap().transcript.len(), 1);
        db.remove_video(note).unwrap();
        assert!(db.video_of(note).unwrap().is_none());
        assert!(db.remove_video(note).is_err());
        assert_eq!(
            serde_json::to_value(db.items(topic).unwrap()).unwrap(),
            serde_json::to_value(before).unwrap()
        );
        for bad in [0, -1, 99_999] {
            assert!(db.attach_video(bad, &video).is_err(), "{bad}");
            assert!(db.remove_video(bad).is_err(), "{bad}");
        }
    }
}
