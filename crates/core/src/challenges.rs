//! Coding challenges: what the screen shows, what the judge needs, and which are solved.
//!
//! Attempts go into the review log with the source `challenge`. A challenge never gets
//! a schedule, so it never turns up in a drill.

use rusqlite::{OptionalExtension, TransactionBehavior, params};
use serde::Serialize;

use crate::format::{Compare, Difficulty, Item, Starter, TestCase};
use crate::study::{AGAIN, GOOD};
use crate::{Db, Error, Result};

/// The batch source only the app's own examples have.
const SHIPPED: &str = "seed";

/// A challenge with its topic path, whether its current revision is solved and
/// whether that revision came with the app.
const SELECT: &str = "WITH RECURSIVE tree(id, path) AS (
  SELECT id, name FROM live_topics WHERE parent_id IS NULL
  UNION ALL
  SELECT t.id, tree.path || ' > ' || t.name FROM live_topics t JOIN tree ON t.parent_id = tree.id
)
SELECT i.id, i.revision, i.content, tree.path, b.source,
  -- Read once for the whole list: the log has no index and only grows.
  (i.id, i.revision) IN (SELECT item_id, revision FROM review_log
                         WHERE source = 'challenge' AND rating >= 3)
FROM live_items i
JOIN tree ON tree.id = i.topic_id
JOIN item_revisions r ON r.item_id = i.id AND r.revision = i.revision
JOIN import_batches b ON b.id = r.batch_id
WHERE i.kind = 'challenge' AND (?1 IS NULL OR i.id = ?1)";

#[derive(Debug, Serialize)]
pub struct ChallengeSummary {
    pub id: i64,
    pub title: String,
    pub difficulty: Difficulty,
    pub tags: Vec<String>,
    /// The topic path, as "A > B".
    pub topic: String,
    pub solved: bool,
    /// Came with the app. Anything else holds code written by someone else.
    pub shipped: bool,
}

/// What the screen may show. Hidden tests are only counted.
#[derive(Debug, Serialize)]
pub struct ChallengeView {
    #[serde(flatten)]
    pub summary: ChallengeSummary,
    pub revision: i64,
    pub prompt: String,
    pub function: String,
    pub starter: Starter,
    pub any_order: bool,
    pub examples: Vec<Example>,
    pub hidden: usize,
}

#[derive(Debug, Serialize)]
pub struct Example {
    /// JSON text, so numbers are shown as written.
    pub args: Vec<String>,
    pub expected: String,
}

/// The tests that may be shown, and how many others there are. The topic list and the challenge
/// page both get theirs here. Run results are filtered by the judge.
pub(crate) fn split_tests(tests: &[TestCase]) -> (Vec<Example>, usize) {
    let examples: Vec<Example> = tests
        .iter()
        .filter(|t| !t.hidden)
        .map(|t| Example {
            args: t.args.iter().map(ToString::to_string).collect(),
            expected: t.expected.to_string(),
        })
        .collect();
    let hidden = tests.len() - examples.len();
    (examples, hidden)
}

/// Everything needed to check a solution. It stays in the app.
#[derive(Debug)]
pub struct ChallengeTests {
    pub function: String,
    pub starter: Starter,
    pub any_order: bool,
    pub tests: Vec<TestCase>,
}

struct Row {
    summary: ChallengeSummary,
    revision: i64,
    content: Item,
}

impl Db {
    fn challenge_rows(&self, id: Option<i64>) -> Result<Vec<Row>> {
        let mut stmt = self.conn.prepare(SELECT)?;
        let rows = stmt
            .query_map(params![id], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, i64>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, String>(4)?,
                    r.get::<_, bool>(5)?,
                ))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        rows.into_iter()
            .map(|(id, revision, content, topic, source, solved)| {
                let content: Item = serde_json::from_str(&content)?;
                let Item::Challenge {
                    title,
                    difficulty,
                    tags,
                    ..
                } = &content
                else {
                    return Err(Error::Rejected("this item is not a challenge".into()));
                };
                Ok(Row {
                    summary: ChallengeSummary {
                        id,
                        title: title.clone(),
                        difficulty: *difficulty,
                        tags: tags.clone(),
                        topic,
                        solved,
                        shipped: source == SHIPPED,
                    },
                    revision,
                    content,
                })
            })
            .collect()
    }

    fn challenge_row(&self, id: i64) -> Result<Row> {
        crate::trash::refuse_trashed(&self.conn, id)?;
        self.challenge_rows(Some(id))?
            .pop()
            .ok_or_else(|| Error::Rejected("this challenge no longer exists".into()))
    }

    /// Every challenge, by topic and then from easy to hard.
    pub fn challenges(&self) -> Result<Vec<ChallengeSummary>> {
        let mut rows = self.challenge_rows(None)?;
        rows.sort_by_cached_key(|row| {
            (
                row.summary.topic.to_lowercase(),
                row.summary.difficulty,
                row.summary.id,
            )
        });
        Ok(rows.into_iter().map(|row| row.summary).collect())
    }

    pub fn challenge(&self, id: i64) -> Result<ChallengeView> {
        let Row {
            summary,
            revision,
            content,
        } = self.challenge_row(id)?;
        let Item::Challenge {
            prompt,
            function,
            starter,
            compare,
            tests,
            ..
        } = content
        else {
            return Err(Error::Rejected("this item is not a challenge".into()));
        };
        let (examples, hidden) = split_tests(&tests);
        Ok(ChallengeView {
            summary,
            revision,
            prompt,
            function,
            starter,
            any_order: compare == Compare::AnyOrder,
            examples,
            hidden,
        })
    }

    /// The tests of the revision the user is looking at.
    pub fn challenge_tests(&self, id: i64, revision: i64) -> Result<ChallengeTests> {
        let row = self.challenge_row(id)?;
        check_revision(row.revision, revision)?;
        let Item::Challenge {
            function,
            starter,
            compare,
            tests,
            ..
        } = row.content
        else {
            return Err(Error::Rejected("this item is not a challenge".into()));
        };
        Ok(ChallengeTests {
            function,
            starter,
            any_order: compare == Compare::AnyOrder,
            tests,
        })
    }

    /// Records a submitted solution: when, whether every test passed, and its time.
    pub fn record_attempt(
        &mut self,
        id: i64,
        revision: i64,
        passed: bool,
        ms: i64,
        now: i64,
    ) -> Result<()> {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        crate::trash::refuse_trashed(&tx, id)?;
        let current: Option<i64> = tx
            .query_row(
                "SELECT revision FROM live_items WHERE id = ?1 AND kind = 'challenge'",
                params![id],
                |r| r.get(0),
            )
            .optional()?;
        let current =
            current.ok_or_else(|| Error::Rejected("this challenge no longer exists".into()))?;
        check_revision(current, revision)?;
        tx.execute(
            "INSERT INTO review_log (item_id, revision, at, rating, response_ms, source)
             VALUES (?1, ?2, ?3, ?4, ?5, 'challenge')",
            params![
                id,
                revision,
                now,
                if passed { GOOD } else { AGAIN },
                ms.max(0)
            ],
        )?;
        Ok(tx.commit()?)
    }
}

fn check_revision(current: i64, seen: i64) -> Result<()> {
    if current == seen {
        Ok(())
    } else {
        Err(Error::Rejected(
            "this challenge changed since you opened it; copy your code and open it again".into(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn payload(starter: &str) -> String {
        serde_json::json!({"version":1,"topic":["T"],"items":[{
            "type":"challenge","key":"sum","title":"Sum","difficulty":"easy","prompt":"Add.",
            "function":"sum","starter":{"lua":starter},
            "tests":[{"args":[1],"expected":1}]}]})
        .to_string()
    }

    const FIRST: &str = "function sum(n)\nend\n";
    const OTHER: &str = "function sum(n)\n  return 0\nend\n";

    fn options() -> crate::ImportOptions {
        crate::ImportOptions {
            create_topics: true,
            update_existing: true,
        }
    }

    #[test]
    fn a_challenge_from_an_agent_never_counts_as_shipped_whatever_its_name() {
        for source in ["mcp:test", "mcp:seed", "app", "github"] {
            let mut db = Db::in_memory().unwrap();
            db.import(&payload(FIRST), source, options(), 1).unwrap();
            assert!(!db.challenges().unwrap()[0].shipped, "{source}");
        }
    }

    #[test]
    fn an_agent_replacing_a_shipped_challenge_loses_its_mark_until_undone() {
        let mut db = Db::in_memory().unwrap();
        db.import(&payload(FIRST), SHIPPED, options(), 1).unwrap();
        let id = db.challenges().unwrap()[0].id;
        db.record_attempt(id, 1, true, 5, 2).unwrap();
        db.import(&payload(OTHER), "mcp:test", options(), 3)
            .unwrap();
        let after = &db.challenges().unwrap()[0];
        assert!(!after.shipped && !after.solved);
        let batch = db.agent_batches().unwrap()[0].id;
        db.undo_batch(batch).unwrap();
        let back = &db.challenges().unwrap()[0];
        assert!(back.shipped && back.solved);
    }

    #[test]
    fn undo_names_the_items_it_removed() {
        let mut db = Db::in_memory().unwrap();
        db.import(&payload(FIRST), "mcp:test", options(), 1)
            .unwrap();
        let id = db.challenges().unwrap()[0].id;
        let batch = db.agent_batches().unwrap()[0].id;
        assert_eq!(db.undo_batch(batch).unwrap().removed_items, [id]);
    }

    #[test]
    fn undo_keeps_an_agent_challenge_the_user_submitted() {
        let mut db = Db::in_memory().unwrap();
        db.import(&payload(FIRST), "mcp:test", options(), 1)
            .unwrap();
        let id = db.challenges().unwrap()[0].id;
        db.record_attempt(id, 1, false, 5, 2).unwrap();
        let batch = db.agent_batches().unwrap()[0].id;
        let report = db.undo_batch(batch).unwrap();
        assert_eq!((report.removed, report.kept), (0, 1));
        assert!(report.removed_items.is_empty());
        assert_eq!(db.challenges().unwrap().len(), 1);
    }
}
