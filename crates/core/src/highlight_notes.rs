//! The notes of highlights. The text of a note marks a highlight as `==text=={id=k7f2m9qa}`; what
//! the person wrote about it, its learning status and the card made from it are kept here, under
//! that id, and never in the text. A row lives only while it carries one of them.
//!
//! Like the learned flag, a highlight note is the user's own work: it lives in its own table,
//! creates no revision, is never exported and never reaches the import format, the MCP server or
//! search. Editing the note's text leaves it alone; a note whose id is no longer in the text is
//! simply not shown. Deleting the item deletes its highlight notes.

use rusqlite::{Transaction, params};
use serde::{Deserialize, Serialize};
use unicode_normalization::UnicodeNormalization;

use crate::format::invisible;
use crate::highlights::{is_highlight_id, named_ids};
use crate::{Db, Error, Result};

/// Longest note on a highlight, in characters.
pub const MAX_HIGHLIGHT_NOTE_CHARS: usize = 500;
/// Most highlight notes one call can change, so a request stays small.
pub const MAX_HIGHLIGHT_NOTES_PER_CALL: usize = 500;
/// Most highlight notes one note can keep.
pub const MAX_HIGHLIGHT_NOTES_PER_NOTE: usize = 2000;

/// The learning statuses a highlight can have besides none (the empty text).
pub const STATUSES: [&str; 2] = ["study", "known"];

/// What is kept for one highlight: the id written in the text, what the person wrote about it,
/// its learning status (empty, `study` or `known`) and whether a card was made from it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HighlightNote {
    pub id: String,
    pub note: String,
    #[serde(default)]
    pub status: String,
    /// A card was made from it (its key is kept here, and only core writes it).
    #[serde(default)]
    pub card: bool,
}

/// A change to what is kept for one highlight. A field that is absent is left as it is, so writing a
/// note never changes a status; both given restore a highlight as it was.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HighlightChange {
    pub id: String,
    #[serde(default)]
    pub note: Option<String>,
    #[serde(default)]
    pub status: Option<String>,
}

fn check_status(status: &str) -> Result<()> {
    if status.is_empty() || STATUSES.contains(&status) {
        Ok(())
    } else {
        Err(Error::Rejected("unknown learning status".into()))
    }
}

/// Checks a highlight note and returns it as stored: NFC, trimmed, on one line, within the limit.
fn clean_note(note: &str) -> Result<String> {
    let text: String = note.nfc().collect();
    if text
        .chars()
        .any(|c| matches!(c, '\n' | '\r' | '\u{85}' | '\u{2028}' | '\u{2029}'))
    {
        return Err(Error::Rejected(
            "a highlight note must be on one line".into(),
        ));
    }
    if text.chars().any(|c| c.is_control() || invisible(c)) {
        return Err(Error::Rejected(
            "a highlight note cannot contain control or invisible characters".into(),
        ));
    }
    let text = text.trim();
    if text.chars().count() > MAX_HIGHLIGHT_NOTE_CHARS {
        return Err(Error::Rejected(format!(
            "a highlight note has at most {MAX_HIGHLIGHT_NOTE_CHARS} characters"
        )));
    }
    Ok(text.to_string())
}

pub(crate) fn require_note(tx: &rusqlite::Connection, id: i64) -> Result<()> {
    crate::trash::refuse_trashed(tx, id)?;
    let found: i64 = tx.query_row(
        "SELECT count(*) FROM live_items WHERE id = ?1 AND kind = 'note'",
        params![id],
        |r| r.get(0),
    )?;
    if found == 0 {
        return Err(Error::Rejected(format!(
            "item {id} does not exist or is not a note"
        )));
    }
    Ok(())
}

/// Takes the notes of highlights whose id the text of a note no longer holds ([`named_ids`]). Run in the
/// transaction that stores the text, so a note never outlives its id; the interface keeps what it needs to undo a removal.
/// `content` is the stored item; anything but a note is left alone.
pub(crate) fn prune(tx: &Transaction, item_id: i64, content: &str) -> Result<()> {
    if !crate::db::is_stored_note(content) {
        return Ok(());
    }
    let value: serde_json::Value = serde_json::from_str(content)?;
    let body = value.get("body").and_then(|b| b.as_str()).unwrap_or("");
    let ids: Vec<&str> = named_ids(body).into_iter().collect();
    tx.execute(
        "DELETE FROM highlight_notes WHERE item_id = ?1
         AND hid NOT IN (SELECT value FROM json_each(?2))",
        params![item_id, serde_json::to_string(&ids)?],
    )?;
    Ok(())
}

impl Db {
    /// What is kept for the highlights of a note, ordered by id. Empty for an item that is not a note.
    pub fn highlight_notes(&self, item_id: i64) -> Result<Vec<HighlightNote>> {
        crate::trash::refuse_trashed(&self.conn, item_id)?;
        let mut statement = self.conn.prepare(
            "SELECT hid, note, status, card_key <> '' FROM highlight_notes WHERE item_id = ?1 ORDER BY hid",
        )?;
        let rows = statement.query_map(params![item_id], |r| {
            Ok(HighlightNote {
                id: r.get(0)?,
                note: r.get(1)?,
                status: r.get(2)?,
                card: r.get(3)?,
            })
        })?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }

    /// Writes the notes and statuses of some highlights of a note: a field that is given replaces
    /// the one kept under the id (an empty one clears it), and one that is absent stays. A highlight
    /// left with no note, no status and no card loses its row. The other highlights stay. All or
    /// nothing: an id, a note or a status that is not valid, a note that would keep too many, or an
    /// item that is not a note changes nothing.
    pub fn set_highlight_notes(&mut self, item_id: i64, notes: &[HighlightChange]) -> Result<()> {
        if notes.len() > MAX_HIGHLIGHT_NOTES_PER_CALL {
            return Err(Error::Rejected(format!(
                "at most {MAX_HIGHLIGHT_NOTES_PER_CALL} highlight notes can be changed at once"
            )));
        }
        let cleaned = notes
            .iter()
            .map(|n| {
                if !is_highlight_id(&n.id) {
                    return Err(Error::Rejected(
                        "a highlight id must have 4 to 16 lowercase letters or digits".into(),
                    ));
                }
                let note = n.note.as_deref().map(clean_note).transpose()?;
                if let Some(status) = &n.status {
                    check_status(status)?;
                }
                Ok((n.id.as_str(), note, n.status.as_deref()))
            })
            .collect::<Result<Vec<_>>>()?;
        let tx = self
            .conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        require_note(&tx, item_id)?;
        for (id, note, status) in cleaned {
            if note.is_none() && status.is_none() {
                continue;
            }
            tx.execute(
                "INSERT INTO highlight_notes (item_id, hid, note, status)
                 VALUES (?1, ?2, COALESCE(?3, ''), COALESCE(?4, ''))
                 ON CONFLICT (item_id, hid) DO UPDATE
                 SET note = COALESCE(?3, note), status = COALESCE(?4, status)",
                params![item_id, id, note, status],
            )?;
            // Nothing left to keep: the row goes.
            tx.execute(
                "DELETE FROM highlight_notes WHERE item_id = ?1 AND hid = ?2
                 AND note = '' AND status = '' AND card_key = ''",
                params![item_id, id],
            )?;
        }
        let count: i64 = tx.query_row(
            "SELECT count(*) FROM highlight_notes WHERE item_id = ?1",
            params![item_id],
            |r| r.get(0),
        )?;
        if count as usize > MAX_HIGHLIGHT_NOTES_PER_NOTE {
            return Err(Error::Rejected(format!(
                "a note can keep at most {MAX_HIGHLIGHT_NOTES_PER_NOTE} highlight notes"
            )));
        }
        tx.commit()?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ImportOptions;

    /// A change that writes the note of a highlight.
    fn hn(id: &str, note: &str) -> HighlightChange {
        HighlightChange {
            id: id.into(),
            note: Some(note.into()),
            status: None,
        }
    }

    /// A change that writes the status of a highlight.
    fn st(id: &str, status: &str) -> HighlightChange {
        HighlightChange {
            id: id.into(),
            note: None,
            status: Some(status.into()),
        }
    }

    /// A row as it is listed, with no status and no card.
    fn row(id: &str, note: &str) -> HighlightNote {
        HighlightNote {
            id: id.into(),
            note: note.into(),
            status: String::new(),
            card: false,
        }
    }

    /// A database with one topic, a note and a card; returns the ids of the note and the card.
    fn setup() -> (Db, i64, i64) {
        let mut db = Db::in_memory().unwrap();
        db.import(
            r#"{"version":1,"topic":["T"],"items":[
                {"type":"note","key":"n","title":"Tea","body":"A ==cup=={blue id=k7f2m9qa} of tea."},
                {"type":"card","key":"c","front":"f","back":"b"}]}"#,
            "mcp:test",
            ImportOptions {
                create_topics: true,
                update_existing: false,
            },
            1,
        )
        .unwrap();
        let id = |key: &str| -> i64 {
            db.conn
                .query_row("SELECT id FROM items WHERE key = ?1", [key], |r| r.get(0))
                .unwrap()
        };
        let (note, card) = (id("n"), id("c"));
        (db, note, card)
    }

    #[test]
    fn saving_the_text_takes_the_notes_it_no_longer_names() {
        let (mut db, note, _) = setup();
        db.set_highlight_notes(
            note,
            &[
                hn("k7f2m9qa", "kept"),
                hn("gone1234", "orphan"),
                hn("also5678", "orphan too"),
            ],
        )
        .unwrap();
        let revision: i64 = db
            .conn
            .query_row("SELECT revision FROM items WHERE id = ?1", [note], |r| {
                r.get(0)
            })
            .unwrap();
        // The text names only one of them: the others go with this save.
        db.update_note(
            note,
            revision,
            "Tea",
            "A ==cup of tea=={blue id=k7f2m9qa} now.",
            Vec::new(),
            2,
        )
        .unwrap();
        let ids: Vec<String> = db
            .highlight_notes(note)
            .unwrap()
            .into_iter()
            .map(|n| n.id)
            .collect();
        assert_eq!(ids, ["k7f2m9qa"]);
        // A text with no highlights takes them all.
        let revision: i64 = db
            .conn
            .query_row("SELECT revision FROM items WHERE id = ?1", [note], |r| {
                r.get(0)
            })
            .unwrap();
        db.update_note(note, revision, "Tea", "A cup of tea.", Vec::new(), 3)
            .unwrap();
        assert!(db.highlight_notes(note).unwrap().is_empty());
    }

    #[test]
    fn an_import_that_replaces_the_text_takes_the_notes_too() {
        let (mut db, note, _) = setup();
        db.set_highlight_notes(note, &[hn("k7f2m9qa", "kept")])
            .unwrap();
        db.import(
            r#"{"version":1,"topic":["T"],"items":[{"type":"note","key":"n","title":"Tea","body":"A mug of tea."}]}"#,
            "mcp:test",
            ImportOptions {
                create_topics: true,
                update_existing: true,
            },
            2,
        )
        .unwrap();
        assert!(db.highlight_notes(note).unwrap().is_empty());
    }

    #[test]
    fn a_note_is_kept_while_the_text_holds_its_id() {
        // Inside code, or in a marker an edit broke: not a highlight, but the id is still there.
        for body in [
            "~~~\n==cup=={id=k7f2m9qa}\n~~~",
            "`==cup=={blue id=k7f2m9qa}`",
            "==cup{id=k7f2m9qa}",
        ] {
            let (mut db, note, _) = setup();
            db.set_highlight_notes(note, &[hn("k7f2m9qa", "kept")])
                .unwrap();
            db.update_note(note, 1, "Tea", body, Vec::new(), 2).unwrap();
            assert_eq!(db.highlight_notes(note).unwrap().len(), 1, "{body}");
        }
    }

    #[test]
    fn only_a_whole_id_in_the_body_keeps_a_note() {
        for (title, body) in [
            ("Tea", "==cup=={id=k7f2m9qa1234}"),
            ("Tea", "==cup=={id=k7f2m9qa123456789}"),
            ("Tea", "grid=k7f2m9qa and ?id=k7f2"),
            ("id=k7f2m9qa", "A cup of tea."),
        ] {
            let (mut db, note, _) = setup();
            db.set_highlight_notes(note, &[hn("k7f2m9qa", "gone")])
                .unwrap();
            db.update_note(note, 1, title, body, Vec::new(), 2).unwrap();
            assert!(db.highlight_notes(note).unwrap().is_empty(), "{body}");
        }
    }

    #[test]
    fn a_refused_save_takes_no_note() {
        let (mut db, note, _) = setup();
        db.set_highlight_notes(note, &[hn("k7f2m9qa", "kept")])
            .unwrap();
        assert!(
            db.update_note(note, 7, "Tea", "A cup.", Vec::new(), 2)
                .is_err()
        );
        let long = "a".repeat(20_001);
        assert!(
            db.update_note(note, 1, "Tea", &long, Vec::new(), 2)
                .is_err()
        );
        assert_eq!(db.highlight_notes(note).unwrap().len(), 1);
    }

    fn message(result: Result<()>) -> String {
        match result {
            Err(Error::Rejected(m)) => m,
            other => panic!("expected a rejection, got {other:?}"),
        }
    }

    #[test]
    fn notes_are_written_replaced_removed_and_listed_by_id() {
        let (mut db, note, _) = setup();
        db.set_highlight_notes(note, &[hn("k7f2m9qa", "a mug"), hn("abcd", "first")])
            .unwrap();
        assert_eq!(
            db.highlight_notes(note).unwrap(),
            [row("abcd", "first"), row("k7f2m9qa", "a mug")]
        );
        // Trimmed, NFC; an empty or blank note removes it; others stay.
        db.set_highlight_notes(
            note,
            &[hn("k7f2m9qa", "  cafe\u{301}  "), hn("abcd", "   ")],
        )
        .unwrap();
        assert_eq!(db.highlight_notes(note).unwrap(), [row("k7f2m9qa", "café")]);
        db.set_highlight_notes(note, &[hn("zzzz", "")]).unwrap();
        assert_eq!(db.highlight_notes(note).unwrap().len(), 1);
        db.set_highlight_notes(note, &[]).unwrap();
        assert_eq!(db.highlight_notes(note).unwrap().len(), 1);
    }

    #[test]
    fn only_a_note_takes_highlight_notes() {
        let (mut db, _, card) = setup();
        assert_eq!(
            message(db.set_highlight_notes(card, &[hn("abcd", "x")])),
            format!("item {card} does not exist or is not a note")
        );
        assert_eq!(
            message(db.set_highlight_notes(9999, &[hn("abcd", "x")])),
            "item 9999 does not exist or is not a note"
        );
        assert!(db.highlight_notes(9999).unwrap().is_empty());
    }

    #[test]
    fn ids_must_follow_the_grammar() {
        let (mut db, note, _) = setup();
        for id in [
            "",
            "abc",
            "abcdefgh123456789",
            "ABCD",
            "abcD",
            "ab-cd",
            "ab_cd",
            "ab cd",
            "abcé",
            "abcd\u{200b}",
            "' OR 1=1 --",
        ] {
            assert_eq!(
                message(db.set_highlight_notes(note, &[hn(id, "x")])),
                "a highlight id must have 4 to 16 lowercase letters or digits",
                "{id:?}"
            );
        }
        db.set_highlight_notes(note, &[hn("abcd", "x"), hn("abcdefgh12345678", "y")])
            .unwrap();
    }

    #[test]
    fn notes_are_checked() {
        let (mut db, note, _) = setup();
        for text in ["a\nb", "a\rb", "a\u{2028}b", "a\u{85}b"] {
            assert_eq!(
                message(db.set_highlight_notes(note, &[hn("abcd", text)])),
                "a highlight note must be on one line",
                "{text:?}"
            );
        }
        for text in [
            "a\tb",
            "a\u{0}b",
            "a\u{1b}[31mb",
            "a\u{202e}b",
            "a\u{200b}b",
        ] {
            assert_eq!(
                message(db.set_highlight_notes(note, &[hn("abcd", text)])),
                "a highlight note cannot contain control or invisible characters",
                "{text:?}"
            );
        }
        let at = "é".repeat(MAX_HIGHLIGHT_NOTE_CHARS);
        db.set_highlight_notes(note, &[hn("abcd", &format!("  {at} "))])
            .unwrap();
        assert_eq!(db.highlight_notes(note).unwrap()[0].note, at);
        assert_eq!(
            message(db.set_highlight_notes(note, &[hn("abcd", &format!("{at}e"))])),
            "a highlight note has at most 500 characters"
        );
        // Markup and quotes are kept as written: the note is never parsed.
        let odd = r#"==x=={blue} "quoted" <b>bold</b> {id=abcd}"#;
        db.set_highlight_notes(note, &[hn("abcd", odd)]).unwrap();
        assert_eq!(db.highlight_notes(note).unwrap()[0].note, odd);
    }

    #[test]
    fn a_bad_entry_changes_nothing() {
        let (mut db, note, _) = setup();
        db.set_highlight_notes(note, &[hn("abcd", "kept")]).unwrap();
        assert!(
            db.set_highlight_notes(note, &[hn("abcd", ""), hn("efgh", "new"), hn("x", "bad")])
                .is_err()
        );
        assert_eq!(db.highlight_notes(note).unwrap(), [row("abcd", "kept")]);
    }

    #[test]
    fn calls_and_notes_have_limits() {
        let (mut db, note, _) = setup();
        let batch = |from: usize, n: usize| -> Vec<HighlightChange> {
            (from..from + n)
                .map(|i| hn(&format!("id{i:05}"), "n"))
                .collect()
        };
        assert_eq!(
            message(db.set_highlight_notes(note, &batch(0, MAX_HIGHLIGHT_NOTES_PER_CALL + 1))),
            "at most 500 highlight notes can be changed at once"
        );
        for k in 0..4 {
            db.set_highlight_notes(note, &batch(k * 500, 500)).unwrap();
        }
        assert_eq!(
            db.highlight_notes(note).unwrap().len(),
            MAX_HIGHLIGHT_NOTES_PER_NOTE
        );
        assert_eq!(
            message(db.set_highlight_notes(note, &batch(5000, 1))),
            "a note can keep at most 2000 highlight notes"
        );
        // Replacing one that is there, or removing one to add another, still fits.
        db.set_highlight_notes(note, &[hn("id00000", "changed")])
            .unwrap();
        db.set_highlight_notes(note, &[hn("id00001", ""), hn("new1", "n")])
            .unwrap();
        assert_eq!(
            db.highlight_notes(note).unwrap().len(),
            MAX_HIGHLIGHT_NOTES_PER_NOTE
        );
    }

    #[test]
    fn deleting_the_item_deletes_its_highlight_notes() {
        let (mut db, note, _) = setup();
        db.set_highlight_notes(note, &[hn("abcd", "x")]).unwrap();
        // As undoing an import removes an item: its revisions and schedule first, then the item.
        db.conn
            .execute_batch(&format!(
                "DELETE FROM schedule WHERE item_id = {note};
                 DELETE FROM item_revisions WHERE item_id = {note};
                 DELETE FROM items WHERE id = {note};"
            ))
            .unwrap();
        let left: i64 = db
            .conn
            .query_row("SELECT count(*) FROM highlight_notes", [], |r| r.get(0))
            .unwrap();
        assert_eq!(left, 0);
    }

    #[test]
    fn editing_the_note_keeps_the_notes_its_text_still_names() {
        let (mut db, note, _) = setup();
        db.set_highlight_notes(note, &[hn("k7f2m9qa", "a mug")])
            .unwrap();
        let revision: i64 = db
            .conn
            .query_row("SELECT revision FROM items WHERE id = ?1", [note], |r| {
                r.get(0)
            })
            .unwrap();
        db.update_note(
            note,
            revision,
            "Tea",
            "A cup of ==tea=={id=k7f2m9qa}.",
            Vec::new(),
            5,
        )
        .unwrap();
        assert_eq!(
            db.highlight_notes(note).unwrap(),
            [row("k7f2m9qa", "a mug")]
        );
    }

    #[test]
    fn highlight_notes_never_leave_with_the_note() {
        let (mut db, note, _) = setup();
        db.set_highlight_notes(note, &[hn("k7f2m9qa", "secretmugword")])
            .unwrap();
        assert!(
            db.search_items("secretmugword", None, 5)
                .unwrap()
                .hits
                .is_empty()
        );
        let payloads = db
            .export_payloads(crate::export::Limits {
                max_items: 1000,
                max_bytes: 1 << 20,
            })
            .unwrap();
        assert_eq!(payloads.len(), 1);
        let exported = serde_json::to_string(&payloads).unwrap();
        assert!(exported.contains("id=k7f2m9qa"), "{exported}");
        assert!(!exported.contains("secretmugword"), "{exported}");
    }

    #[test]
    fn a_status_and_a_note_are_written_apart_and_the_row_goes_when_both_are_empty() {
        let (mut db, note, _) = setup();
        db.set_highlight_notes(note, &[st("abcd", "study")])
            .unwrap();
        let listed = db.highlight_notes(note).unwrap();
        assert_eq!(
            (listed[0].note.as_str(), listed[0].status.as_str()),
            ("", "study")
        );
        // A note leaves the status alone, and a status leaves the note alone.
        db.set_highlight_notes(note, &[hn("abcd", "a mug")])
            .unwrap();
        db.set_highlight_notes(note, &[st("abcd", "known")])
            .unwrap();
        let listed = db.highlight_notes(note).unwrap();
        assert_eq!(
            (listed[0].note.as_str(), listed[0].status.as_str()),
            ("a mug", "known")
        );
        // Clearing the note keeps the row while it has a status; clearing that too removes it.
        db.set_highlight_notes(note, &[hn("abcd", "")]).unwrap();
        assert_eq!(db.highlight_notes(note).unwrap()[0].status, "known");
        db.set_highlight_notes(note, &[st("abcd", "")]).unwrap();
        assert!(db.highlight_notes(note).unwrap().is_empty());
        // Both at once restore a highlight as it was; neither changes nothing.
        let both = HighlightChange {
            id: "efgh".into(),
            note: Some("tea".into()),
            status: Some("study".into()),
        };
        db.set_highlight_notes(
            note,
            &[
                both,
                HighlightChange {
                    id: "ijkl".into(),
                    ..Default::default()
                },
            ],
        )
        .unwrap();
        let listed = db.highlight_notes(note).unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(
            (
                listed[0].note.as_str(),
                listed[0].status.as_str(),
                listed[0].card
            ),
            ("tea", "study", false)
        );
    }

    #[test]
    fn only_known_statuses_are_kept() {
        let (mut db, note, _) = setup();
        for status in ["plain", "Known", "learned", " study", "study\u{200b}"] {
            assert_eq!(
                message(db.set_highlight_notes(note, &[st("abcd", status)])),
                "unknown learning status",
                "{status:?}"
            );
        }
        // A bad status in a call changes nothing, notes included.
        assert!(
            db.set_highlight_notes(note, &[hn("abcd", "kept"), st("abcd", "bad")])
                .is_err()
        );
        assert!(db.highlight_notes(note).unwrap().is_empty());
        // The table refuses one written around the check too.
        assert!(
            db.conn
                .execute(
                    "INSERT INTO highlight_notes (item_id, hid, status) VALUES (?1, 'abcd', 'plain')",
                    [note],
                )
                .is_err()
        );
    }

    #[test]
    fn a_status_goes_with_its_highlight_when_the_text_is_saved() {
        let (mut db, note, _) = setup();
        db.set_highlight_notes(note, &[st("k7f2m9qa", "known"), st("gone1234", "study")])
            .unwrap();
        let revision: i64 = db
            .conn
            .query_row("SELECT revision FROM items WHERE id = ?1", [note], |r| {
                r.get(0)
            })
            .unwrap();
        db.update_note(
            note,
            revision,
            "Tea",
            "A ==cup=={id=k7f2m9qa} of tea.",
            Vec::new(),
            2,
        )
        .unwrap();
        let listed = db.highlight_notes(note).unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(
            (listed[0].id.as_str(), listed[0].status.as_str()),
            ("k7f2m9qa", "known")
        );
    }

    #[test]
    fn a_status_never_leaves_with_the_note() {
        let (mut db, note, _) = setup();
        db.set_highlight_notes(note, &[st("k7f2m9qa", "known")])
            .unwrap();
        let payloads = db
            .export_payloads(crate::export::Limits {
                max_items: 1000,
                max_bytes: 1 << 20,
            })
            .unwrap();
        let exported = serde_json::to_string(&payloads).unwrap();
        assert!(!exported.contains("known"), "{exported}");
        assert!(!exported.contains("status"), "{exported}");
    }
}
