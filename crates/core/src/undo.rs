//! Taking back what an AI agent imported: one batch at a time, never at the cost of work the user
//! did afterwards.

use rusqlite::{OptionalExtension, TransactionBehavior, params};
use serde::Serialize;

use crate::agent::clean;
use crate::{Db, Error, Result};

/// Most batches listed at once.
pub const MAX_BATCHES: usize = 50;
/// Characters of a client name that reach the interface.
const MAX_SOURCE: usize = 200;

/// An import made through MCP, as the list in Settings shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AgentBatch {
    pub id: i64,
    /// `mcp:<client name>`, cleaned and cut.
    pub source: String,
    pub created_at: i64,
    /// Items the batch created, counted from its revision 1 rows, whether or not they have been used since.
    pub added: i64,
    /// Items the batch replaced.
    pub updated: i64,
}

/// What an undo did. `kept` counts items it left alone because the user used or edited them.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct UndoReport {
    pub removed: i64,
    pub restored: i64,
    pub kept: i64,
    /// The ids of the removed items, so the app can drop what it keeps in memory for them.
    pub removed_items: Vec<i64>,
}

impl Db {
    /// The newest agent imports, newest first.
    pub fn agent_batches(&self) -> Result<Vec<AgentBatch>> {
        let mut stmt = self.conn.prepare(
            "SELECT b.id, b.source, b.created_at,
                    (SELECT COUNT(*) FROM item_revisions r WHERE r.batch_id = b.id AND r.revision = 1),
                    (SELECT COUNT(*) FROM item_revisions r WHERE r.batch_id = b.id AND r.revision > 1)
             FROM import_batches b
             WHERE b.source LIKE 'mcp:%'
               AND b.id IN (SELECT batch_id FROM item_revisions)
             ORDER BY b.id DESC LIMIT ?1",
        )?;
        let rows = stmt.query_map([MAX_BATCHES as i64], |r| {
            Ok(AgentBatch {
                id: r.get(0)?,
                source: clean(&r.get::<_, String>(1)?, MAX_SOURCE),
                created_at: r.get(2)?,
                added: r.get(3)?,
                updated: r.get(4)?,
            })
        })?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }

    /// Removes what an agent batch added and puts back what it replaced, in one transaction.
    /// An item is left alone when it has a review or an exam answer, is marked as learned, has
    /// highlight notes, was moved to another topic, or was changed after the batch; the batch stays
    /// listed while anything is left, so the rest can be dealt with later.
    pub fn undo_batch(&mut self, batch: i64) -> Result<UndoReport> {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let source: Option<String> = tx
            .query_row(
                "SELECT source FROM import_batches WHERE id = ?1",
                [batch],
                |r| r.get(0),
            )
            .optional()?;
        match source {
            Some(s) if s.starts_with("mcp:") => {}
            _ => return Err(Error::Rejected("that import cannot be undone".into())),
        }
        let touched: Vec<(i64, i64)> = {
            let mut stmt = tx.prepare(
                "SELECT item_id, revision FROM item_revisions WHERE batch_id = ?1 ORDER BY item_id",
            )?;
            stmt.query_map([batch], |r| Ok((r.get(0)?, r.get(1)?)))?
                .collect::<std::result::Result<_, _>>()?
        };
        // One import covers one topic, so the topic most of its items are in is where it put them.
        // An item found elsewhere was moved by the user.
        let mut homes: std::collections::HashMap<i64, i64> = std::collections::HashMap::new();
        for (item, _) in &touched {
            let topic: i64 =
                tx.query_row("SELECT topic_id FROM items WHERE id = ?1", [item], |r| {
                    r.get(0)
                })?;
            *homes.entry(topic).or_default() += 1;
        }
        let home = homes.iter().max_by_key(|(_, n)| **n).map(|(t, _)| *t);
        let mut report = UndoReport::default();
        for (item, revision) in touched {
            let topic: i64 =
                tx.query_row("SELECT topic_id FROM items WHERE id = ?1", [item], |r| {
                    r.get(0)
                })?;
            let current: i64 =
                tx.query_row("SELECT revision FROM items WHERE id = ?1", [item], |r| {
                    r.get(0)
                })?;
            let used: bool = tx.query_row(
                "SELECT EXISTS (SELECT 1 FROM review_log WHERE item_id = ?1 AND revision >= ?2)
                     OR EXISTS (SELECT 1 FROM exam_questions WHERE item_id = ?1 AND revision >= ?2)
                     OR EXISTS (SELECT 1 FROM learned WHERE item_id = ?1)
                     OR EXISTS (SELECT 1 FROM highlight_notes WHERE item_id = ?1)
                     OR EXISTS (SELECT 1 FROM video_transcripts WHERE item_id = ?1)",
                params![item, revision],
                |r| r.get(0),
            )?;
            // What the user put in the Trash is theirs to decide: it stays there.
            let trashed: bool = tx.query_row(
                "SELECT trash_id IS NOT NULL FROM items WHERE id = ?1",
                [item],
                |r| r.get(0),
            )?;
            if trashed || current != revision || used || Some(topic) != home {
                report.kept += 1;
            } else if revision == 1 {
                tx.execute("DELETE FROM schedule WHERE item_id = ?1", [item])?;
                tx.execute("DELETE FROM item_revisions WHERE item_id = ?1", [item])?;
                crate::trash::mark_removed(&tx, item)?;
                tx.execute("DELETE FROM items WHERE id = ?1", [item])?;
                report.removed += 1;
                report.removed_items.push(item);
            } else {
                let before: String = tx.query_row(
                    "SELECT content FROM item_revisions WHERE item_id = ?1 AND revision = ?2",
                    params![item, revision - 1],
                    |r| r.get(0),
                )?;
                tx.execute(
                    "UPDATE items SET content = ?1, revision = ?2 WHERE id = ?3",
                    params![before, revision - 1, item],
                )?;
                tx.execute(
                    "DELETE FROM item_revisions WHERE item_id = ?1 AND revision = ?2",
                    params![item, revision],
                )?;
                report.restored += 1;
            }
        }
        if report.kept == 0 {
            tx.execute("DELETE FROM import_batches WHERE id = ?1", [batch])?;
        }
        tx.commit()?;
        Ok(report)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ImportOptions;

    fn options(update: bool) -> ImportOptions {
        ImportOptions {
            create_topics: true,
            update_existing: update,
        }
    }

    fn card(key: &str, front: &str) -> String {
        format!(
            r#"{{"version":1,"topic":["T"],"items":[{{"type":"card","key":"{key}","front":"{front}","back":"b"}}]}}"#
        )
    }

    fn count(db: &Db, table: &str) -> i64 {
        db.conn
            .query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))
            .unwrap()
    }

    fn last_batch(db: &Db) -> i64 {
        db.agent_batches().unwrap()[0].id
    }

    #[test]
    fn an_added_item_is_removed() {
        let mut db = Db::in_memory().unwrap();
        let before = count(&db, "items");
        db.import(&card("a", "one"), "mcp:test", options(false), 1)
            .unwrap();
        let batch = last_batch(&db);
        let listed = &db.agent_batches().unwrap()[0];
        assert_eq!((listed.added, listed.updated), (1, 0));
        let report = db.undo_batch(batch).unwrap();
        assert_eq!(
            report,
            UndoReport {
                removed: 1,
                restored: 0,
                kept: 0,
                removed_items: report.removed_items.clone(),
            }
        );
        assert_eq!(count(&db, "items"), before);
        assert!(db.agent_batches().unwrap().is_empty());
    }

    #[test]
    fn an_updated_item_goes_back_to_its_earlier_content() {
        let mut db = Db::in_memory().unwrap();
        db.import(&card("a", "first"), "app", options(false), 1)
            .unwrap();
        db.import(&card("a", "second"), "mcp:test", options(true), 2)
            .unwrap();
        let batch = last_batch(&db);
        let report = db.undo_batch(batch).unwrap();
        assert_eq!(report.restored, 1);
        let (content, revision): (String, i64) = db
            .conn
            .query_row(
                "SELECT content, revision FROM items WHERE key = 'a'",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert!(content.contains("first"), "{content}");
        assert_eq!(revision, 1);
    }

    #[test]
    fn work_done_after_the_import_is_kept_and_the_batch_stays() {
        let mut db = Db::in_memory().unwrap();
        let three = r#"{"version":1,"topic":["T"],"items":[
            {"type":"card","key":"rev","front":"r","back":"b"},
            {"type":"card","key":"free","front":"f","back":"b"},
            {"type":"card","key":"edited","front":"e","back":"b"}]}"#;
        db.import(three, "mcp:test", options(false), 1).unwrap();
        let batch = last_batch(&db);
        let id = |db: &Db, key: &str| -> i64 {
            db.conn
                .query_row("SELECT id FROM items WHERE key = ?1", [key], |r| r.get(0))
                .unwrap()
        };
        // Reviewed: kept. Replaced by a later import: kept. Untouched: removed.
        db.conn
            .execute(
                "INSERT INTO review_log (item_id, revision, at, rating, source) VALUES (?1, 1, 3, 3, 'drill')",
                [id(&db, "rev")],
            )
            .unwrap();
        db.import(&card("edited", "changed"), "mcp:later", options(true), 4)
            .unwrap();
        let report = db.undo_batch(batch).unwrap();
        assert_eq!(
            report,
            UndoReport {
                removed: 1,
                restored: 0,
                kept: 2,
                removed_items: report.removed_items.clone(),
            }
        );
        assert_eq!(
            db.conn
                .query_row("SELECT COUNT(*) FROM items WHERE key = 'free'", [], |r| {
                    r.get::<_, i64>(0)
                })
                .unwrap(),
            0
        );
        assert!(
            db.agent_batches().unwrap().iter().any(|b| b.id == batch),
            "the batch stays while something is kept"
        );
        // Run again: nothing more can be done, and nothing breaks.
        assert_eq!(db.undo_batch(batch).unwrap().kept, 2);
    }

    #[test]
    fn a_note_highlighted_after_the_batch_is_kept_with_its_highlights() {
        let mut db = Db::in_memory().unwrap();
        let json = r#"{"version":1,"topic":["T"],"items":[{"type":"note","key":"tea","title":"Tea","body":"A cup of tea."}]}"#;
        db.import(json, "mcp:test", options(false), 1).unwrap();
        let batch = last_batch(&db);
        let (id, revision): (i64, i64) = db
            .conn
            .query_row(
                "SELECT id, revision FROM items WHERE kind = 'note'",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        db.update_note(
            id,
            revision,
            "Tea",
            "A ==cup=={blue} of tea.",
            Vec::new(),
            2,
        )
        .unwrap();
        // A highlight is the person's work: undoing the import never takes it away.
        let report = db.undo_batch(batch).unwrap();
        assert_eq!((report.removed, report.kept), (0, 1));
        let body: String = db
            .conn
            .query_row("SELECT content FROM items WHERE id = ?1", [id], |r| {
                r.get(0)
            })
            .unwrap();
        assert!(body.contains("==cup=={blue}"), "{body}");
    }

    #[test]
    fn a_note_with_highlight_notes_is_kept_with_them() {
        let mut db = Db::in_memory().unwrap();
        // The agent wrote the highlight itself; the person only added a note to it.
        let json = r#"{"version":1,"topic":["T"],"items":[
            {"type":"note","key":"tea","title":"Tea","body":"A ==cup=={id=k7f2m9qa} of tea."},
            {"type":"note","key":"plain","title":"Plain","body":"A ==mug=={id=abcd1234}."}]}"#;
        db.import(json, "mcp:test", options(false), 1).unwrap();
        let batch = last_batch(&db);
        let id: i64 = db
            .conn
            .query_row("SELECT id FROM items WHERE key = 'tea'", [], |r| r.get(0))
            .unwrap();
        db.set_highlight_notes(
            id,
            &[crate::highlight_notes::HighlightChange {
                id: "k7f2m9qa".into(),
                note: Some("a hot drink".into()),
                status: None,
            }],
        )
        .unwrap();
        let report = db.undo_batch(batch).unwrap();
        assert_eq!((report.removed, report.kept), (1, 1), "{report:?}");
        assert_eq!(db.highlight_notes(id).unwrap().len(), 1);
        assert_eq!(count(&db, "items"), 1);
    }

    #[test]
    fn learned_and_moved_items_are_kept() {
        let mut db = Db::in_memory().unwrap();
        let three = r#"{"version":1,"topic":["T"],"items":[
            {"type":"card","key":"learned","front":"l","back":"b"},
            {"type":"card","key":"moved","front":"m","back":"b"},
            {"type":"card","key":"plain","front":"p","back":"b"},
            {"type":"card","key":"plain2","front":"q","back":"b"}]}"#;
        db.import(three, "mcp:test", options(false), 1).unwrap();
        let batch = last_batch(&db);
        let id = |db: &Db, key: &str| -> i64 {
            db.conn
                .query_row("SELECT id FROM items WHERE key = ?1", [key], |r| r.get(0))
                .unwrap()
        };
        db.conn
            .execute(
                "INSERT INTO learned (item_id, at) VALUES (?1, 1)",
                [id(&db, "learned")],
            )
            .unwrap();
        db.conn
            .execute(
                "INSERT INTO topics (name, name_fold) VALUES ('Mine', 'mine')",
                [],
            )
            .unwrap();
        let mine = db.conn.last_insert_rowid();
        db.conn
            .execute(
                "UPDATE items SET topic_id = ?1 WHERE id = ?2",
                params![mine, id(&db, "moved")],
            )
            .unwrap();
        let report = db.undo_batch(batch).unwrap();
        assert_eq!((report.removed, report.kept), (2, 2), "{report:?}");
        assert_eq!(count(&db, "learned"), 1, "the learned mark is the user's");
        assert_eq!(
            db.conn
                .query_row("SELECT topic_id FROM items WHERE key = 'moved'", [], |r| {
                    r.get::<_, i64>(0)
                })
                .unwrap(),
            mine
        );
    }

    #[test]
    fn an_exam_answer_keeps_the_item() {
        let mut db = Db::in_memory().unwrap();
        db.import(&card("a", "x"), "mcp:test", options(false), 1)
            .unwrap();
        let batch = last_batch(&db);
        let item: i64 = db
            .conn
            .query_row("SELECT id FROM items WHERE key = 'a'", [], |r| r.get(0))
            .unwrap();
        db.conn
            .execute("INSERT INTO exams (started_at) VALUES (1)", [])
            .unwrap();
        db.conn
            .execute(
                "INSERT INTO exam_questions (exam_id, position, item_id, revision, option_order) VALUES (1, 0, ?1, 1, '[]')",
                [item],
            )
            .unwrap();
        let report = db.undo_batch(batch).unwrap();
        assert_eq!((report.removed, report.kept), (0, 1));
        assert!(
            db.conn
                .query_row("SELECT 1 FROM items WHERE key = 'a'", [], |r| r
                    .get::<_, i64>(0))
                .is_ok()
        );
    }

    #[test]
    fn only_agent_batches_can_be_undone() {
        let mut db = Db::in_memory().unwrap();
        db.import(&card("a", "x"), "app", options(false), 1)
            .unwrap();
        let app: i64 = db
            .conn
            .query_row("SELECT id FROM import_batches ORDER BY id DESC", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert!(db.undo_batch(app).is_err());
        assert!(db.undo_batch(9999).is_err());
        assert!(db.agent_batches().unwrap().is_empty());
    }

    #[test]
    fn a_hostile_client_name_is_cleaned_in_the_list() {
        let mut db = Db::in_memory().unwrap();
        let name = format!("mcp:<img onerror=x>\u{202E}{}", "n".repeat(10_000));
        db.import(&card("a", "x"), &name, options(false), 1)
            .unwrap();
        let listed = &db.agent_batches().unwrap()[0];
        assert!(listed.source.chars().count() <= MAX_SOURCE + 1);
        assert!(!listed.source.contains('\u{202E}'));
    }
}
