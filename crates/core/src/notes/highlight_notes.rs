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
#[path = "../../tests/unit/notes/highlight_notes.rs"]
mod tests;
