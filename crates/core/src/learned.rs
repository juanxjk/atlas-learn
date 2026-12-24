//! The learned flag: the user's own progress on a note, a card or a question.
//!
//! It lives in its own table, so setting it creates no revision, is never exported, and does not
//! touch the schedule or the review log. A row means learned; no row means active.

use rusqlite::params;

use crate::{Db, Error, Result};

/// Most items one call can change, so a request stays small.
pub const MAX_IDS: usize = 500;

/// Kinds that can be learned. Drawings and challenges are left out for now.
const LEARNABLE: &str = "('note', 'card', 'multiple_choice')";

impl Db {
    pub(crate) fn is_learned(&self, id: i64) -> Result<bool> {
        Ok(self.conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM learned WHERE item_id = ?1)",
            params![id],
            |r| r.get(0),
        )?)
    }

    /// Marks the items as learned (keeping the time of an earlier mark), or makes them active.
    /// All or nothing: an id that does not exist, or whose kind cannot be learned, changes nothing.
    pub fn set_learned(&mut self, ids: &[i64], learned: bool, now: i64) -> Result<()> {
        if ids.len() > MAX_IDS {
            return Err(Error::Rejected(format!(
                "at most {MAX_IDS} items can be changed at once"
            )));
        }
        let tx = self
            .conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        for id in ids {
            crate::trash::refuse_trashed(&tx, *id)?;
            let found: i64 = tx.query_row(
                &format!("SELECT count(*) FROM live_items WHERE id = ?1 AND kind IN {LEARNABLE}"),
                params![id],
                |r| r.get(0),
            )?;
            if found == 0 {
                return Err(Error::Rejected(format!(
                    "item {id} does not exist or cannot be marked as learned"
                )));
            }
            if learned {
                tx.execute(
                    "INSERT INTO learned (item_id, at) VALUES (?1, ?2)
                     ON CONFLICT (item_id) DO NOTHING",
                    params![id, now],
                )?;
            } else {
                tx.execute("DELETE FROM learned WHERE item_id = ?1", params![id])?;
            }
        }
        tx.commit()?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ImportOptions;

    const NOW: i64 = 1_800_000_000;

    /// A database with a note (key `n`), a card (`c`) and a question (`q`); returns their ids.
    fn library() -> (Db, i64, i64, i64) {
        let mut db = Db::in_memory().unwrap();
        db.import(&payload("Note body", "Front"), "test", create(), NOW)
            .unwrap();
        let id = |key: &str| -> i64 {
            db.conn
                .query_row("SELECT id FROM items WHERE key = ?1", params![key], |r| {
                    r.get(0)
                })
                .unwrap()
        };
        let (n, c, q) = (id("n"), id("c"), id("q"));
        (db, n, c, q)
    }

    fn create() -> ImportOptions {
        ImportOptions {
            create_topics: true,
            update_existing: true,
        }
    }

    fn payload(body: &str, front: &str) -> String {
        format!(
            r#"{{"version":1,"topic":["Rust"],"items":[
            {{"type":"note","key":"n","title":"T","body":"{body}"}},
            {{"type":"card","key":"c","front":"{front}","back":"B"}},
            {{"type":"multiple_choice","key":"q","prompt":"P?",
              "options":[{{"text":"a","correct":true}},{{"text":"b","correct":false,"explanation":"no"}}]}}]}}"#
        )
    }

    fn learned_ids(db: &Db) -> Vec<i64> {
        let mut stmt = db
            .conn
            .prepare("SELECT item_id FROM learned ORDER BY item_id")
            .unwrap();
        stmt.query_map([], |r| r.get(0))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap()
    }

    #[test]
    fn items_can_be_marked_and_made_active_again() {
        let (mut db, n, c, q) = library();
        db.set_learned(&[n, c], true, NOW).unwrap();
        assert_eq!(learned_ids(&db), vec![n, c]);
        db.set_learned(&[c], false, NOW).unwrap();
        assert_eq!(learned_ids(&db), vec![n]);
        db.set_learned(&[q, q], true, NOW).unwrap();
        assert_eq!(learned_ids(&db), vec![n, q]);
    }

    #[test]
    fn marking_again_keeps_the_first_time() {
        let (mut db, n, ..) = library();
        db.set_learned(&[n], true, 100).unwrap();
        db.set_learned(&[n], true, 200).unwrap();
        let at: i64 = db
            .conn
            .query_row("SELECT at FROM learned WHERE item_id = ?1", [n], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(at, 100);
    }

    #[test]
    fn a_bad_id_changes_nothing() {
        let (mut db, n, ..) = library();
        assert!(db.set_learned(&[n, 9_999], true, NOW).is_err());
        assert!(learned_ids(&db).is_empty());
    }

    #[test]
    fn challenges_and_drawings_cannot_be_marked() {
        let (mut db, n, ..) = library();
        let topic: i64 = db
            .conn
            .query_row("SELECT topic_id FROM items WHERE id = ?1", [n], |r| {
                r.get(0)
            })
            .unwrap();
        for (id, kind) in [(1001, "challenge"), (1002, "drawing")] {
            db.conn
                .execute(
                    "INSERT INTO items (id, topic_id, kind, content, revision) VALUES (?1, ?2, ?3, '{}', 1)",
                    params![id, topic, kind],
                )
                .unwrap();
            assert!(db.set_learned(&[id], true, NOW).is_err(), "{kind}");
        }
        assert!(learned_ids(&db).is_empty());
    }

    #[test]
    fn the_number_of_ids_is_limited() {
        let (mut db, n, ..) = library();
        let at_limit = vec![n; MAX_IDS];
        db.set_learned(&at_limit, true, NOW).unwrap();
        let over = vec![n; MAX_IDS + 1];
        assert!(db.set_learned(&over, false, NOW).is_err());
        assert_eq!(
            learned_ids(&db),
            vec![n],
            "the rejected call changed nothing"
        );
    }

    #[test]
    fn learning_does_not_touch_revisions_schedule_or_the_log() {
        let (mut db, _, c, _) = library();
        db.answer_card(c, true, 500, NOW).unwrap();
        let state = |db: &Db| -> (i64, i64, i64, String) {
            let counts = |table: &str| -> i64 {
                db.conn
                    .query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r.get(0))
                    .unwrap()
            };
            let schedule: String = db
                .conn
                .query_row(
                    "SELECT stability || '/' || due || '/' || last_review FROM schedule WHERE item_id = ?1",
                    [c],
                    |r| r.get(0),
                )
                .unwrap();
            (
                counts("item_revisions"),
                counts("review_log"),
                counts("schedule"),
                schedule,
            )
        };
        let before = state(&db);
        db.set_learned(&[c], true, NOW).unwrap();
        db.set_learned(&[c], false, NOW).unwrap();
        assert_eq!(before, state(&db));
    }

    #[test]
    fn the_flag_survives_an_edit_and_a_reimport_by_key() {
        let (mut db, n, c, _) = library();
        db.set_learned(&[n, c], true, NOW).unwrap();
        db.update_note(n, 1, "T2", "edited", vec![], NOW).unwrap();
        db.import(&payload("changed body", "New front"), "test", create(), NOW)
            .unwrap();
        assert_eq!(learned_ids(&db), vec![n, c]);
    }

    #[test]
    fn topics_count_learned_items_with_their_subtopics_and_due_leaves_them_out() {
        let (mut db, n, c, q) = library();
        db.import(
            r#"{"version":1,"topic":["Rust","Deep"],"items":[
               {"type":"card","key":"d","front":"F","back":"B"}]}"#,
            "test",
            create(),
            NOW,
        )
        .unwrap();
        let before = db.topics(NOW).unwrap();
        assert_eq!(before[0].learned, 0);
        assert_eq!(before[0].due, 3);

        db.set_learned(&[n, c], true, NOW).unwrap();
        let after = db.topics(NOW).unwrap();
        assert_eq!(after[0].learned, 2);
        // The card and the note are learned, so the question and the deep card remain.
        assert_eq!(after[0].due, 2);
        assert_eq!(after[0].children[0].learned, 0);
        db.set_learned(&[q], true, NOW).unwrap();
        assert_eq!(db.topics(NOW).unwrap()[0].learned, 3);
    }

    #[test]
    fn the_list_reports_when_an_item_was_marked() {
        let (mut db, n, c, _) = library();
        db.set_learned(&[n], true, 123).unwrap();
        let topic = db.topics(NOW).unwrap()[0].id;
        let listed = db.listed_items(topic).unwrap();
        let at = |id: i64| listed.iter().find(|i| i.id == id).unwrap().learned_at;
        assert_eq!((at(n), at(c)), (Some(123), None));
    }

    #[test]
    fn a_drill_skips_learned_items_unless_asked_and_they_do_not_use_the_new_item_allowance() {
        let (mut db, _, c, q) = library();
        let ids = |db: &Db, include: bool| -> Vec<i64> {
            let topic = db.topics(NOW).unwrap()[0].id;
            let mut ids: Vec<i64> = db
                .drill_with(topic, include, NOW)
                .unwrap()
                .into_iter()
                .map(|p| match p {
                    crate::study::Prompt::Card { id, .. }
                    | crate::study::Prompt::MultipleChoice { id, .. } => id,
                })
                .collect();
            ids.sort_unstable();
            ids
        };
        assert_eq!(ids(&db, false), vec![c, q]);

        db.set_learned(&[c], true, NOW).unwrap();
        assert_eq!(ids(&db, false), vec![q]);
        assert_eq!(ids(&db, true), vec![c, q]);
        let topic = db.topics(NOW).unwrap()[0].id;
        assert_eq!(
            db.drill(topic, NOW).unwrap().len(),
            1,
            "skipping is the default"
        );
        let pool = db.drill_pool(topic, NOW).unwrap();
        assert_eq!((pool.available, pool.learned_excluded), (1, 1));

        // A card served because learned items are included says it is learned.
        let served = db.drill_with(topic, true, NOW).unwrap();
        assert!(served.iter().any(
            |p| matches!(p, crate::study::Prompt::Card { id, learned: true, .. } if *id == c)
        ));
        assert!(served.iter().any(|p| matches!(p, crate::study::Prompt::MultipleChoice { id, learned: false, .. } if *id == q)));

        // A learned card is served and answered when included; it stays learned.
        db.answer_card(c, true, 100, NOW).unwrap();
        assert_eq!(learned_ids(&db), vec![c]);
    }

    #[test]
    fn a_learned_item_that_is_not_due_is_not_counted_as_excluded() {
        let (mut db, _, c, _) = library();
        db.answer_card(c, true, 100, NOW).unwrap();
        db.set_learned(&[c], true, NOW).unwrap();
        let topic = db.topics(NOW).unwrap()[0].id;
        assert_eq!(db.drill_pool(topic, NOW).unwrap().learned_excluded, 0);
        let later = NOW + 400 * 86_400;
        assert_eq!(db.drill_pool(topic, later).unwrap().learned_excluded, 1);
    }

    #[test]
    fn an_exam_skips_learned_questions_unless_asked() {
        let (mut db, _, _, q) = library();
        db.import(
            r#"{"version":1,"topic":["Rust"],"items":[
               {"type":"multiple_choice","key":"q2","prompt":"Two?",
                "options":[{"text":"a","correct":true},{"text":"b","correct":false,"explanation":"no"}]}]}"#,
            "test",
            create(),
            NOW,
        )
        .unwrap();
        let topic = db.topics(NOW).unwrap()[0].id;
        db.set_learned(&[q], true, NOW).unwrap();

        let pool = db.exam_pool(&[topic, topic]).unwrap();
        assert_eq!((pool.available, pool.learned_excluded), (1, 1));
        assert_eq!(db.start_exam(&[topic], 10, NOW).unwrap().questions.len(), 1);
        let all = db.start_exam_with(&[topic], 10, true, NOW).unwrap();
        assert_eq!(all.questions.len(), 2);
    }

    #[test]
    fn an_exam_over_only_learned_questions_says_so_instead_of_being_empty() {
        let (mut db, _, _, q) = library();
        let topic = db.topics(NOW).unwrap()[0].id;
        db.set_learned(&[q], true, NOW).unwrap();
        let error = db.start_exam(&[topic], 5, NOW).unwrap_err().to_string();
        assert!(error.contains("learned"), "{error}");
        assert!(db.start_exam_with(&[topic], 5, true, NOW).is_ok());
    }

    #[test]
    fn the_pool_follows_the_daily_limit_on_new_items() {
        let mut db = Db::in_memory().unwrap();
        let cards: Vec<String> = (0..30)
            .map(|n| format!(r#"{{"type":"card","key":"k{n}","front":"F{n}","back":"B"}}"#))
            .collect();
        let json = format!(
            r#"{{"version":1,"topic":["Rust"],"items":[{}]}}"#,
            cards.join(",")
        );
        db.import(&json, "test", create(), NOW).unwrap();
        let topic = db.topics(NOW).unwrap()[0].id;
        let ids: Vec<i64> = (0..10)
            .map(|n| {
                db.conn
                    .query_row(
                        "SELECT id FROM items WHERE key = ?1",
                        [format!("k{n}")],
                        |r| r.get(0),
                    )
                    .unwrap()
            })
            .collect();
        db.set_learned(&ids, true, NOW).unwrap();
        // 20 active new cards fill the allowance of 20, so learned ones add nothing.
        let pool = db.drill_pool(topic, NOW).unwrap();
        assert_eq!((pool.available, pool.learned_excluded), (20, 0));
        let longer = db.drill_with(topic, true, NOW).unwrap().len();
        assert_eq!(longer, pool.available + pool.learned_excluded);
    }

    /// A write that starts as a read can fail at once with a snapshot error when another program
    /// commits in between, and no busy timeout helps. Taking the write lock first avoids it.
    #[test]
    fn a_write_waits_for_the_write_lock_before_it_reads() {
        let dir = std::env::temp_dir().join(format!(
            "atlas-write-lock-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("profile.db");
        let mut ours = Db::open(&path).unwrap();
        let other = Db::open(&path).unwrap();
        ours.conn.busy_timeout(std::time::Duration::ZERO).unwrap();
        other.conn.execute_batch("BEGIN IMMEDIATE").unwrap();
        // Nothing to change, so a transaction that waits to lock would succeed; this one must not.
        assert!(ours.set_learned(&[], true, 1).is_err());
        other.conn.execute_batch("ROLLBACK").unwrap();
        assert!(ours.set_learned(&[], true, 1).is_ok());
        let _ = std::fs::remove_dir_all(dir);
    }
}
