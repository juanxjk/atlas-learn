//! Writing and editing items in the app, under the same rules as imports.

use rusqlite::{OptionalExtension, TransactionBehavior, params};
use serde_json::{Value, json};

use crate::format::{self, Item};
use crate::{Db, Error, Result};

/// Runs one item through the import validation and returns it normalized.
/// `key` replaces whatever the item carries.
fn validate(item: &Item, key: Option<String>) -> Result<Item> {
    let mut value = serde_json::to_value(item)?;
    if let Value::Object(fields) = &mut value {
        match key {
            Some(key) => fields.insert("key".into(), key.into()),
            None => fields.remove("key"),
        };
    }
    let payload = json!({ "version": 1, "topic": ["edit"], "items": [value] });
    match format::parse(&payload.to_string()) {
        Ok(mut parsed) => Ok(parsed.items.remove(0)),
        Err(Error::Invalid(list)) => Err(Error::Invalid(list.iter().map(|e| local(e)).collect())),
        Err(e) => Err(e),
    }
}

/// The reader is editing one item, so drop the file position and count options from 1.
fn local(error: &str) -> String {
    let error = error.trim_start_matches("items[0].");
    error
        .strip_prefix("options[")
        .and_then(|rest| rest.split_once(']'))
        .and_then(|(index, rest)| {
            Some(format!("option {}{rest}", index.parse::<usize>().ok()? + 1))
        })
        .unwrap_or_else(|| error.to_string())
}

fn noun(kind: &str) -> &str {
    match kind {
        "multiple_choice" => "question",
        other => other,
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
        let content = serde_json::to_string(&validate(&note(title, body, tags), None)?)?;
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

    /// Saves a note over `revision`. Refused if it has changed since it was read.
    pub fn update_note(
        &mut self,
        id: i64,
        revision: i64,
        title: &str,
        body: &str,
        tags: Vec<String>,
        now: i64,
    ) -> Result<i64> {
        self.replace(id, revision, &note(title, body, tags), now)
    }

    /// Saves a card or question over `revision`, under the same terms as a note.
    pub fn update_item(&mut self, id: i64, revision: i64, item: Item, now: i64) -> Result<i64> {
        if !matches!(item, Item::Card { .. } | Item::MultipleChoice { .. }) {
            return Err(Error::Rejected(
                "only cards and questions can be saved here".into(),
            ));
        }
        self.replace(id, revision, &item, now)
    }

    /// Adds a revision of an item and returns its number. The key and the kind stay,
    /// and so do the schedule and the review history.
    fn replace(&mut self, id: i64, revision: i64, item: &Item, now: i64) -> Result<i64> {
        let noun = noun(item.kind());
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
            .ok_or_else(|| Error::Rejected(format!("this {noun} no longer exists")))?;
        if kind != item.kind() {
            return Err(Error::Rejected(format!("this item is not a {noun}")));
        }
        if current != revision {
            return Err(Error::Rejected(format!(
                "this {noun} changed since you opened it; copy your text and open it again"
            )));
        }
        let content = serde_json::to_string(&validate(item, key)?)?;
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

fn note(title: &str, body: &str, tags: Vec<String>) -> Item {
    Item::Note {
        key: None,
        tags,
        title: title.into(),
        body: body.into(),
    }
}

pub(crate) fn edit_batch(conn: &rusqlite::Connection, now: i64) -> Result<i64> {
    conn.execute(
        "INSERT INTO import_batches (source, format_version, created_at) VALUES ('edit', 1, ?1)",
        params![now],
    )?;
    Ok(conn.last_insert_rowid())
}
