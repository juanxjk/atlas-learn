//! Exam mode: random questions, a score, and answers shown only at the end.

use rand::seq::SliceRandom;
use rusqlite::{OptionalExtension, params};
use serde::Serialize;

use crate::format::{Choice, Item};
use crate::study::{AGAIN, Review, SUBTREE, ShownOption, review};
use crate::{Db, Error, Result};

#[derive(Debug, Serialize)]
pub struct Exam {
    pub id: i64,
    pub requested: usize,
    pub questions: Vec<ExamQuestion>,
}

#[derive(Debug, Serialize)]
pub struct ExamQuestion {
    pub prompt: String,
    pub options: Vec<ShownOption>,
}

#[derive(Debug, Serialize)]
pub struct ExamResult {
    pub correct: usize,
    pub total: usize,
    pub percent: u32,
    pub review: Vec<Reviewed>,
}

#[derive(Debug, Serialize)]
pub struct Reviewed {
    pub prompt: String,
    /// In the order the question was shown.
    pub options: Vec<Choice>,
    pub chosen: Option<usize>,
    pub correct: bool,
}

impl Db {
    /// The questions under the topics, a topic and its parent counted once. Each comes with
    /// whether it is learned.
    fn exam_candidates(&self, topics: &[i64]) -> Result<Vec<(i64, bool)>> {
        let mut found = Vec::new();
        for topic in topics {
            let mut stmt = self.conn.prepare(&format!(
                "{SUBTREE} SELECT i.id, l.item_id IS NOT NULL FROM live_items i
                 LEFT JOIN learned l ON l.item_id = i.id
                 WHERE i.kind = 'multiple_choice' AND i.topic_id IN sub"
            ))?;
            for row in stmt.query_map(params![topic], |r| Ok((r.get(0)?, r.get(1)?)))? {
                found.push(row?);
            }
        }
        found.sort_unstable();
        found.dedup();
        Ok(found)
    }

    /// How many questions an exam over the topics can draw on, and how many learned ones it
    /// leaves out.
    pub fn exam_pool(&self, topics: &[i64]) -> Result<crate::study::Pool> {
        let found = self.exam_candidates(topics)?;
        let learned = found.iter().filter(|(_, learned)| *learned).count();
        Ok(crate::study::Pool {
            available: found.len() - learned,
            learned_excluded: learned,
        })
    }

    /// An exam over the topics. Learned questions are left out.
    pub fn start_exam(&mut self, topics: &[i64], count: usize, now: i64) -> Result<Exam> {
        self.start_exam_with(topics, count, false, now)
    }

    /// [`Db::start_exam`], asking learned questions too when `include_learned`.
    pub fn start_exam_with(
        &mut self,
        topics: &[i64],
        count: usize,
        include_learned: bool,
        now: i64,
    ) -> Result<Exam> {
        let found = self.exam_candidates(topics)?;
        let mut ids: Vec<i64> = found
            .iter()
            .filter(|(_, learned)| include_learned || !learned)
            .map(|(id, _)| *id)
            .collect();
        if ids.is_empty() && !found.is_empty() && count > 0 {
            return Err(Error::Rejected(
                "all the questions are marked as learned".into(),
            ));
        }
        if ids.is_empty() || count == 0 {
            return Err(Error::Rejected("there are no questions to ask".into()));
        }
        let mut rng = rand::rng();
        ids.shuffle(&mut rng);
        ids.truncate(count);

        let mut questions = Vec::new();
        let mut stored = Vec::new();
        for id in ids {
            let (item, revision) = self.item(id)?;
            let Item::MultipleChoice {
                prompt, options, ..
            } = item
            else {
                continue;
            };
            let mut shown: Vec<ShownOption> = options
                .into_iter()
                .enumerate()
                .map(|(index, o)| ShownOption {
                    index,
                    text: o.text,
                })
                .collect();
            shown.shuffle(&mut rng);
            let order: Vec<usize> = shown.iter().map(|o| o.index).collect();
            stored.push((id, revision, serde_json::to_string(&order)?));
            questions.push(ExamQuestion {
                prompt,
                options: shown,
            });
        }

        let tx = self
            .conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        tx.execute(
            "INSERT INTO exams (started_at, requested, include_learned, total)
             VALUES (?1, ?2, ?3, ?4)",
            params![
                now,
                i64::try_from(count).unwrap_or(i64::MAX),
                include_learned,
                stored.len() as i64
            ],
        )?;
        let exam = tx.last_insert_rowid();
        // The topics as chosen. One given twice counts once; one that is gone or in the Trash
        // offered no question and is left out.
        for topic in topics {
            tx.execute(
                "INSERT OR IGNORE INTO exam_topics (exam_id, topic_id)
                 SELECT ?1, id FROM live_topics WHERE id = ?2",
                params![exam, topic],
            )?;
        }
        for (position, (id, revision, order)) in stored.iter().enumerate() {
            tx.execute(
                "INSERT INTO exam_questions (exam_id, position, item_id, revision, option_order)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![exam, position as i64, id, revision, order],
            )?;
        }
        tx.commit()?;
        Ok(Exam {
            id: exam,
            requested: count,
            questions,
        })
    }

    /// `answers` holds, per question, the chosen option's stored index.
    pub fn submit_exam(
        &mut self,
        exam: i64,
        answers: &[Option<usize>],
        now: i64,
    ) -> Result<ExamResult> {
        let tx = self
            .conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let finished: Option<Option<i64>> = tx
            .query_row(
                "SELECT finished_at FROM exams WHERE id = ?1",
                params![exam],
                |r| r.get(0),
            )
            .optional()?;
        match finished {
            None => return Err(Error::Rejected("no such exam".into())),
            Some(Some(_)) => return Err(Error::Rejected("this exam was already submitted".into())),
            Some(None) => {}
        }
        let rows = {
            let mut stmt = tx.prepare(
                "SELECT q.item_id, q.revision, q.option_order, r.content FROM exam_questions q
                 JOIN item_revisions r ON r.item_id = q.item_id AND r.revision = q.revision
                 WHERE q.exam_id = ?1 ORDER BY q.position",
            )?;
            stmt.query_map(params![exam], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, i64>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                ))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?
        };
        if answers.len() > rows.len() {
            return Err(Error::Rejected(
                "a question of this exam was deleted permanently; start a new exam".into(),
            ));
        }
        if answers.len() != rows.len() {
            return Err(Error::Rejected(
                "one answer slot is needed per question".into(),
            ));
        }

        let mut result = Vec::new();
        for (position, ((id, revision, order, content), answer)) in
            rows.into_iter().zip(answers).enumerate()
        {
            let Item::MultipleChoice {
                prompt, options, ..
            } = serde_json::from_str(&content)?
            else {
                return Err(Error::Rejected("exam holds a non-question".into()));
            };
            let order: Vec<usize> = serde_json::from_str(&order)?;
            if answer.is_some_and(|a| a >= options.len()) {
                return Err(Error::Rejected("no such option".into()));
            }
            let correct = answer.is_some_and(|a| options[a].correct);
            // Only answered mistakes reach the schedule.
            if answer.is_some() && !correct {
                review(
                    &tx,
                    Review {
                        id,
                        revision,
                        rating: AGAIN,
                        ms: None,
                        chosen: *answer,
                        source: "exam",
                        now,
                    },
                )?;
            }
            tx.execute(
                "UPDATE exam_questions SET chosen = ?1 WHERE exam_id = ?2 AND position = ?3",
                params![answer.map(|a| a as i64), exam, position as i64],
            )?;
            result.push(Reviewed {
                prompt,
                chosen: answer.and_then(|a| order.iter().position(|&i| i == a)),
                options: order.iter().map(|&i| options[i].clone()).collect(),
                correct,
            });
        }
        let total = result.len();
        let correct = result.iter().filter(|r| r.correct).count();
        tx.execute(
            "UPDATE exams SET finished_at = ?1, correct = ?2 WHERE id = ?3",
            params![now, correct as i64, exam],
        )?;
        tx.commit()?;
        let percent = (correct * 100 + total / 2).checked_div(total).unwrap_or(0) as u32;
        Ok(ExamResult {
            correct,
            total,
            percent,
            review: result,
        })
    }
}

#[cfg(test)]
mod tests {
    use rusqlite::Connection;

    use super::*;
    use crate::db::ImportOptions;
    use crate::trash::Destination;

    const NOW: i64 = 1_000;
    const BEFORE: &str = include_str!("../tests/fixtures/before_exam_settings.sql");

    /// Adds one question to a new topic at the top level and returns the topic.
    fn topic(db: &mut Db, name: &str) -> i64 {
        let payload = format!(
            r#"{{"version":1,"topic":["{name}"],"items":[{{"type":"multiple_choice","prompt":"{name}?","options":[{{"text":"a","correct":true}},{{"text":"b","correct":false,"explanation":"no"}}]}}]}}"#
        );
        let options = ImportOptions {
            create_topics: true,
            ..Default::default()
        };
        db.import(&payload, "app", options, NOW).unwrap().topic_id
    }

    /// `requested`, `include_learned`, `total`.
    fn settings(db: &Db, exam: i64) -> (Option<i64>, Option<bool>, Option<i64>) {
        db.conn
            .query_row(
                "SELECT requested, include_learned, total FROM exams WHERE id = ?1",
                [exam],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .unwrap()
    }

    fn chosen(db: &Db, exam: i64) -> Vec<i64> {
        db.conn
            .prepare("SELECT topic_id FROM exam_topics WHERE exam_id = ?1 ORDER BY topic_id")
            .unwrap()
            .query_map([exam], |r| r.get(0))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap()
    }

    #[test]
    fn an_exam_keeps_what_was_chosen() {
        let mut db = Db::in_memory().unwrap();
        let (a, b) = (topic(&mut db, "A"), topic(&mut db, "B"));
        let first = db.start_exam(&[b, a, b, 999], 10, NOW).unwrap().id;
        assert_eq!(settings(&db, first), (Some(10), Some(false), Some(2)));
        assert_eq!(chosen(&db, first), [a, b]);
        let second = db.start_exam_with(&[a], 1, true, NOW).unwrap().id;
        assert_eq!(settings(&db, second), (Some(1), Some(true), Some(1)));
        assert_eq!(chosen(&db, second), [a]);
        let huge = db.start_exam(&[a], usize::MAX, NOW).unwrap().id;
        assert_eq!(settings(&db, huge).0, Some(i64::MAX));
    }

    #[test]
    fn a_parent_and_its_subtopic_are_both_kept() {
        let mut db = Db::in_memory().unwrap();
        let a = topic(&mut db, "A");
        let child = db.create_topic(Some(a), "Child").unwrap();
        let exam = db.start_exam(&[a, child], 5, NOW).unwrap().id;
        assert_eq!(chosen(&db, exam), [a, child]);
    }

    #[test]
    fn a_merged_topic_is_followed_to_where_it_went() {
        let mut db = Db::in_memory().unwrap();
        let (a, b) = (topic(&mut db, "A"), topic(&mut db, "B"));
        let under_a = db.create_topic(Some(a), "Same").unwrap();
        let under_b = db.create_topic(Some(b), "Same").unwrap();
        let one = db.start_exam(&[a, under_a], 5, NOW).unwrap().id;
        let both = db.start_exam(&[a, b], 5, NOW).unwrap().id;
        db.merge_topic(a, b, NOW).unwrap();
        assert_eq!(chosen(&db, one), [b, under_b]);
        assert_eq!(chosen(&db, both), [b]);
    }

    #[test]
    fn the_trash_keeps_a_topic_and_purging_it_keeps_the_exam() {
        let mut db = Db::in_memory().unwrap();
        let (a, b) = (topic(&mut db, "A"), topic(&mut db, "B"));
        let exam = db.start_exam(&[a, b], 5, NOW).unwrap().id;
        let entry = db.trash_topic(a, NOW).unwrap();
        assert_eq!(chosen(&db, exam), [a, b]);
        db.restore_entry(entry, Destination::Original, NOW).unwrap();
        assert_eq!(chosen(&db, exam), [a, b]);
        let entry = db.trash_topic(a, NOW).unwrap();
        db.purge_entries(&[entry]).unwrap();
        assert_eq!(chosen(&db, exam), [b]);
        assert_eq!(settings(&db, exam), (Some(5), Some(false), Some(2)));
    }

    fn shape(db: &Db) -> Vec<String> {
        db.conn
            .prepare(
                "SELECT name FROM pragma_table_info('exams') UNION ALL
                 SELECT name FROM main.sqlite_schema WHERE name LIKE 'exam_topics%'
                 ORDER BY 1",
            )
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap()
    }

    #[test]
    fn a_database_without_the_settings_gets_them_and_keeps_its_exams() {
        let whole = shape(&Db::in_memory().unwrap());
        let table = "CREATE TABLE exam_topics (
          exam_id INTEGER NOT NULL REFERENCES exams(id) ON DELETE CASCADE,
          topic_id INTEGER NOT NULL REFERENCES topics(id) ON DELETE CASCADE,
          PRIMARY KEY (exam_id, topic_id));";
        let all_columns = "ALTER TABLE exams ADD COLUMN requested INTEGER;
          ALTER TABLE exams ADD COLUMN include_learned INTEGER;
          ALTER TABLE exams ADD COLUMN total INTEGER;";
        // Every released-looking version, then shapes that hold only some of the pieces.
        let cases = [
            (1, String::new()),
            (2, String::new()),
            (3, String::new()),
            (3, all_columns.to_string()),
            (3, "ALTER TABLE exams ADD COLUMN total INTEGER;".to_string()),
            (
                3,
                "ALTER TABLE exams ADD COLUMN requested INTEGER;".to_string(),
            ),
            (3, table.to_string()),
            (
                3,
                "ALTER TABLE exams ADD COLUMN Requested INTEGER;".to_string(),
            ),
        ];
        for (case, (version, extra)) in cases.iter().enumerate() {
            let dir = std::env::temp_dir().join(format!(
                "atlas-exam-{}-{}-{case}",
                std::process::id(),
                crate::db::unix_now()
            ));
            std::fs::create_dir_all(&dir).unwrap();
            let path = dir.join("atlas.db");
            let old = Connection::open(&path).unwrap();
            old.execute_batch(&format!(
                "{BEFORE} {extra} PRAGMA user_version = {version};
                 INSERT INTO exams (id, started_at, finished_at, correct) VALUES (7, 1, 2, 3);"
            ))
            .unwrap();
            drop(old);
            // The MCP program leaves the shape as it is.
            if *version == 3 && extra.is_empty() {
                let shared = Db::open_shared(&path).unwrap();
                assert!(!shape(&shared).contains(&"total".to_string()));
            }
            drop(Db::open(&path).unwrap());
            let mut db = Db::open(&path).unwrap();
            let lower = |names: Vec<String>| {
                let mut names: Vec<_> = names.iter().map(|n| n.to_ascii_lowercase()).collect();
                names.sort();
                names
            };
            assert_eq!(lower(shape(&db)), lower(whole.clone()), "case {case}");
            assert_eq!(settings(&db, 7), (None, None, None));
            let correct: i64 = db
                .conn
                .query_row("SELECT correct FROM exams WHERE id = 7", [], |r| r.get(0))
                .unwrap();
            assert_eq!(correct, 3);
            let (a, b) = (topic(&mut db, "A"), topic(&mut db, "B"));
            let exam = db.start_exam(&[a], 1, NOW).unwrap().id;
            db.merge_topic(a, b, NOW).unwrap();
            assert_eq!(chosen(&db, exam), [b]);
            drop(db);
            std::fs::remove_dir_all(dir).unwrap();
        }
    }
}
