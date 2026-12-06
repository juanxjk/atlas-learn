//! Writing and editing notes in the app, under the same rules as imports.

use rusqlite::{OptionalExtension, TransactionBehavior, params};

use crate::format::{self, Item, Payload};
use crate::{Db, Error, Result};

/// Runs a note through the import validation and returns it normalized.
fn validate(key: Option<String>, title: &str, body: &str, tags: Vec<String>) -> Result<Item> {
    let payload = Payload {
        version: 1,
        topic: vec!["note".into()],
        items: vec![Item::Note {
            key,
            tags,
            title: title.into(),
            body: body.into(),
        }],
    };
    match format::parse(&serde_json::to_string(&payload)?) {
        Ok(mut parsed) => Ok(parsed.items.remove(0)),
        // The reader is editing one note, so drop the file position.
        Err(Error::Invalid(list)) => Err(Error::Invalid(
            list.into_iter()
                .map(|e| e.trim_start_matches("items[0].").to_string())
                .collect(),
        )),
        Err(e) => Err(e),
    }
}

impl Db {
    pub fn create_note(
        &mut self,
        topic: i64,
        title: &str,
        body: &str,
        tags: Vec<String>,
        now: i64,
    ) -> Result<i64> {
        let content = serde_json::to_string(&validate(None, title, body, tags)?)?;
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let batch = edit_batch(&tx, now)?;
        tx.execute(
            "INSERT INTO items (topic_id, kind, content, revision) VALUES (?1, 'note', ?2, 1)",
            params![topic, content],
        )?;
        let id = tx.last_insert_rowid();
        tx.execute(
            "INSERT INTO item_revisions (item_id, revision, content, batch_id) VALUES (?1, 1, ?2, ?3)",
            params![id, content, batch],
        )?;
        tx.commit()?;
        Ok(id)
    }

    /// Saves over `revision`. Refused if the note has changed since it was read.
    pub fn update_note(
        &mut self,
        id: i64,
        revision: i64,
        title: &str,
        body: &str,
        tags: Vec<String>,
        now: i64,
    ) -> Result<i64> {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let (kind, key, old, current): (String, Option<String>, String, i64) = tx
            .query_row(
                "SELECT kind, key, content, revision FROM items WHERE id = ?1",
                params![id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .optional()?
            .ok_or_else(|| Error::Rejected("this note no longer exists".into()))?;
        if kind != "note" {
            return Err(Error::Rejected("only notes can be edited".into()));
        }
        if current != revision {
            return Err(Error::Rejected(
                "this note changed since you opened it; copy your text and open it again".into(),
            ));
        }
        let content = serde_json::to_string(&validate(key, title, body, tags)?)?;
        if content == old {
            return Ok(current);
        }
        let next = current + 1;
        let batch = edit_batch(&tx, now)?;
        tx.execute(
            "UPDATE items SET content = ?1, revision = ?2 WHERE id = ?3",
            params![content, next, id],
        )?;
        tx.execute(
            "INSERT INTO item_revisions (item_id, revision, content, batch_id) VALUES (?1, ?2, ?3, ?4)",
            params![id, next, content, batch],
        )?;
        tx.commit()?;
        Ok(next)
    }
}

pub(crate) fn edit_batch(conn: &rusqlite::Connection, now: i64) -> Result<i64> {
    conn.execute(
        "INSERT INTO import_batches (source, format_version, created_at) VALUES ('edit', 1, ?1)",
        params![now],
    )?;
    Ok(conn.last_insert_rowid())
}
