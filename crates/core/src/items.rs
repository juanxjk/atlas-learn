//! Writing and editing items in the app, under the same rules as imports.

use rusqlite::{OptionalExtension, TransactionBehavior, params};
use serde_json::{Value, json};

use crate::format::{self, Item};
use crate::{Db, Error, Result};

/// The batch source of what the user writes in the app. Imports, seeds, GitHub studies and agents
/// each have a source of their own, and `import` is never given this one by a caller.
pub(crate) const APP_EDIT: &str = "edit";
/// The batch source of the examples that ship with the app, which notes trust like the user's own.
const SHIPPED: &str = "seed";

/// A code item as the editor opens it.
#[derive(Debug, serde::Serialize)]
pub struct CodeItem {
    pub id: i64,
    pub revision: i64,
    pub content: Item,
    /// True only when the user made it in the app (a new item or a script saved from the
    /// scratchpad). Code that came in any other way runs only after the user says they read it.
    pub own: bool,
}

/// Runs one item through the import validation and returns it normalized.
/// `key` replaces whatever the item carries.
pub(crate) fn validate(item: &Item, key: Option<String>) -> Result<Item> {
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
    let numbered = |list: &str, one: &str| {
        let (index, rest) = error.strip_prefix(list)?.split_once(']')?;
        Some(format!("{one} {}{rest}", index.parse::<usize>().ok()? + 1))
    };
    numbered("options[", "option")
        .or_else(|| numbered("files[", "file"))
        .unwrap_or_else(|| error.to_string())
}

fn noun(kind: &str) -> &str {
    match kind {
        "multiple_choice" => "question",
        "code" => "code item",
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
        self.create(topic, &note(title, body, tags), now)
    }

    /// Adds a drawing to a topic. The scene goes through the same checks as an import.
    pub fn create_drawing(
        &mut self,
        topic: i64,
        title: &str,
        scene: &str,
        now: i64,
    ) -> Result<i64> {
        self.create(topic, &drawing(title, scene, Vec::new()), now)
    }

    /// Adds a drawing made from the text of a `.excalidraw` file.
    pub fn import_excalidraw(
        &mut self,
        topic: i64,
        title: &str,
        file: &str,
        now: i64,
    ) -> Result<i64> {
        let scene = crate::drawing::from_excalidraw_file(file).map_err(|list| {
            if crate::drawing::reserved_field(file, &list) {
                return Error::Rejected("this file has a reserved field name".into());
            }
            Error::Invalid(list.into_iter().map(|why| format!("file: {why}")).collect())
        })?;
        self.create_drawing(topic, title, &scene, now)
    }

    /// The scene of a drawing, which the item lists leave out.
    pub fn drawing(&self, id: i64) -> Result<StoredDrawing> {
        let (item, revision) = self.item(id)?;
        match item {
            Item::Drawing { title, scene, .. } => Ok(StoredDrawing {
                id,
                revision,
                title,
                scene,
            }),
            _ => Err(Error::Rejected("this item is not a drawing".into())),
        }
    }

    /// Saves a drawing over `revision`, under the same terms as a note. Its tags stay.
    ///
    /// Every save that changes something keeps the whole scene as a new revision, as for any
    /// item. The editor has no autosave: only the reader's Save writes, so revisions stay few.
    pub fn update_drawing(
        &mut self,
        id: i64,
        revision: i64,
        title: &str,
        scene: &str,
        now: i64,
    ) -> Result<i64> {
        self.replace(id, revision, &drawing(title, scene, Vec::new()), true, now)
    }

    /// Stores a new code item written in the app. Any key it carries is dropped.
    pub fn create_code(&mut self, topic: i64, item: Item, now: i64) -> Result<i64> {
        if !matches!(item, Item::Code { .. }) {
            return Err(Error::Rejected("only code can be created here".into()));
        }
        self.create(topic, &item, now)
    }

    /// Stores a new card or question written in the app. Any key it carries is dropped.
    pub fn create_item(&mut self, topic: i64, item: Item, now: i64) -> Result<i64> {
        if !matches!(item, Item::Card { .. } | Item::MultipleChoice { .. }) {
            return Err(Error::Rejected(
                "only cards and questions can be created here".into(),
            ));
        }
        self.create(topic, &item, now)
    }

    /// A code item with its files, which listings leave out, and whether it started in the app.
    pub fn code_item(&self, id: i64) -> Result<CodeItem> {
        let found = self
            .conn
            .query_row(
                "SELECT content, revision FROM live_items WHERE id = ?1 AND kind = 'code'",
                params![id],
                |r| Ok((r.get::<_, String>(0)?, r.get(1)?)),
            )
            .optional()?;
        crate::trash::refuse_trashed(&self.conn, id)?;
        let (content, revision) =
            found.ok_or_else(|| Error::Rejected("this code item no longer exists".into()))?;
        // Only the batch of revision 1, the one the item was first saved with, counts, so editing imported code never makes
        // it the user's. A missing or dangling revision row is not the user's either.
        let first: Option<String> = self
            .conn
            .query_row(
                "SELECT b.source FROM item_revisions r JOIN import_batches b ON b.id = r.batch_id \
                 WHERE r.item_id = ?1 AND r.revision = 1",
                params![id],
                |r| r.get(0),
            )
            .optional()?;
        Ok(CodeItem {
            id,
            revision,
            content: serde_json::from_str(&content)?,
            own: first.as_deref() == Some(APP_EDIT),
        })
    }

    /// Whether a note is the user's own, so the code in it runs without the user saying they read
    /// it: every revision came from what the user wrote in the app or from the examples that ship
    /// with it, and revisions 1 and the current one are there. One revision from an import, a study
    /// from GitHub, an agent or an unknown source, or a missing or dangling revision row, makes it
    /// not own, and an edit never makes it own again. `shown` is the revision the screen shows:
    /// when the note was saved since, the answer is false, since it would be for another text.
    /// Refused for an id that is not a note.
    pub fn note_own(&self, id: i64, shown: i64) -> Result<bool> {
        crate::trash::refuse_trashed(&self.conn, id)?;
        let revision: i64 = self
            .conn
            .query_row(
                "SELECT revision FROM live_items WHERE id = ?1 AND kind = 'note'",
                params![id],
                |r| r.get(0),
            )
            .optional()?
            .ok_or_else(|| Error::Rejected(format!("item {id} does not exist or is not a note")))?;
        if revision != shown {
            return Ok(false);
        }
        Ok(self.conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM item_revisions WHERE item_id = ?1 AND revision = 1)
                AND EXISTS (SELECT 1 FROM item_revisions WHERE item_id = ?1 AND revision = ?2)
                AND NOT EXISTS (
                    SELECT 1 FROM item_revisions r LEFT JOIN import_batches b ON b.id = r.batch_id
                    WHERE r.item_id = ?1 AND (b.source IS NULL OR b.source NOT IN (?3, ?4)))",
            params![id, revision, APP_EDIT, SHIPPED],
            |r| r.get(0),
        )?)
    }

    fn create(&mut self, topic: i64, item: &Item, now: i64) -> Result<i64> {
        let content = crate::db::stored_content(&validate(item, None)?)?;
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let live: bool = tx.query_row(
            "SELECT EXISTS (SELECT 1 FROM live_topics WHERE id = ?1)",
            params![topic],
            |r| r.get(0),
        )?;
        if !live {
            return Err(Error::Rejected("this topic no longer exists".into()));
        }
        let batch = edit_batch(&tx, now)?;
        let id = crate::trash::next_item_id(&tx)?;
        tx.execute(
            "INSERT INTO items (id, topic_id, kind, content, revision) VALUES (?1, ?2, ?3, ?4, 1)",
            params![id, topic, item.kind(), content],
        )?;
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
        self.replace(id, revision, &note(title, body, tags), false, now)
    }

    /// Saves a card, question or code item over `revision`, under the same terms as a note.
    pub fn update_item(&mut self, id: i64, revision: i64, item: Item, now: i64) -> Result<i64> {
        if !matches!(
            item,
            Item::Card { .. } | Item::MultipleChoice { .. } | Item::Code { .. }
        ) {
            return Err(Error::Rejected(
                "only cards, questions and code can be saved here".into(),
            ));
        }
        self.replace(id, revision, &item, false, now)
    }

    /// Adds a revision of an item and returns its number. The key and the kind stay,
    /// and so do the schedule and the review history. With `keep_tags`, so do the stored tags.
    fn replace(
        &mut self,
        id: i64,
        revision: i64,
        item: &Item,
        keep_tags: bool,
        now: i64,
    ) -> Result<i64> {
        let noun = noun(item.kind());
        // Checked before the write lock is taken, so a large scene does not hold it up. The
        // stored key and tags are put back inside the transaction, so a change made meanwhile is
        // not lost; they passed the same checks when they were stored.
        let mut checked = validate(item, None)?;
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        crate::trash::refuse_trashed(&tx, id)?;
        let (kind, key, old, current, tags): (String, Option<String>, String, i64, Option<String>) =
            tx.query_row(
                "SELECT kind, key, content, revision, json_extract(content, '$.tags')
                 FROM live_items WHERE id = ?1",
                params![id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
            )
            .optional()?
            .ok_or_else(|| Error::Rejected(format!("this {noun} no longer exists")))?;
        if kind != item.kind() {
            return Err(Error::Rejected(format!("this item is not a {noun}")));
        }
        if current != revision {
            // A drawing has no text to copy out: it has to be opened again as it is now.
            return Err(Error::Rejected(if matches!(item, Item::Drawing { .. }) {
                "this drawing changed since you opened it; close it and open it again".into()
            } else {
                format!("this {noun} changed since you opened it; copy your text and open it again")
            }));
        }
        let tags = match tags {
            Some(tags) if keep_tags => Some(serde_json::from_str(&tags)?),
            _ if keep_tags => Some(Vec::new()),
            _ => None,
        };
        restore(&mut checked, key, tags);
        // A highlight copied in the editor loses its repeated id before the text is compared and stored.
        let content = crate::db::stored_content(&checked)?;
        if content == old {
            return Ok(current);
        }
        let next = current + 1;
        let batch = edit_batch(&tx, now)?;
        tx.execute(
            "UPDATE items SET content = ?1, revision = ?2 WHERE id = ?3",
            params![content, next, id],
        )?;
        crate::highlight_notes::prune(&tx, id, &content)?;
        tx.execute(
            "INSERT INTO item_revisions (item_id, revision, content, batch_id) VALUES (?1, ?2, ?3, ?4)",
            params![id, next, content, batch],
        )?;
        tx.commit()?;
        Ok(next)
    }
}

/// A drawing as the app shows it for editing.
#[derive(Debug, Clone, serde::Serialize)]
pub struct StoredDrawing {
    pub id: i64,
    pub revision: i64,
    pub title: String,
    pub scene: String,
}

/// Puts the stored key, and the stored tags when given, on an item that has been checked.
fn restore(item: &mut Item, stored_key: Option<String>, stored_tags: Option<Vec<String>>) {
    let (key, tags) = match item {
        Item::Note { key, tags, .. }
        | Item::Card { key, tags, .. }
        | Item::MultipleChoice { key, tags, .. }
        | Item::Challenge { key, tags, .. }
        | Item::Drawing { key, tags, .. }
        | Item::Code { key, tags, .. } => (key, tags),
    };
    *key = stored_key;
    if let Some(stored) = stored_tags {
        *tags = stored;
    }
}

fn drawing(title: &str, scene: &str, tags: Vec<String>) -> Item {
    Item::Drawing {
        key: None,
        tags,
        title: title.into(),
        scene: scene.into(),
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
        "INSERT INTO import_batches (source, format_version, created_at) VALUES (?1, 1, ?2)",
        params![APP_EDIT, now],
    )?;
    Ok(conn.last_insert_rowid())
}
