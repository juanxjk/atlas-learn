//! Browsing the topic tree and drilling with FSRS.

pub mod challenges;
pub mod exam;
pub mod learned;

use std::collections::HashMap;

use fsrs::{FSRS, MemoryState};
use rand::seq::SliceRandom;
use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;
use serde_json::{Value, json};

use crate::challenges::split_tests;
use crate::format::{Compare, Item};
use crate::{Db, Error, Result};

/// New items introduced by drilling per local day.
pub const NEW_PER_DAY: i64 = 20;
const RETENTION: f32 = 0.9;
const DAY: f32 = 86_400.0;

pub const AGAIN: u32 = 1;
pub const HARD: u32 = 2;
pub const GOOD: u32 = 3;

/// Ids of a topic and everything under it. Takes the topic id as `?1`.
pub(crate) const SUBTREE: &str = "WITH RECURSIVE sub(id) AS (
  SELECT ?1 UNION ALL SELECT t.id FROM live_topics t JOIN sub ON t.parent_id = sub.id) ";

#[derive(Debug, Serialize)]
pub struct Topic {
    pub id: i64,
    pub name: String,
    /// Counts include subtopics.
    pub notes: i64,
    pub cards: i64,
    pub questions: i64,
    pub challenges: i64,
    pub code: i64,
    pub drawings: i64,
    /// Items and subtopics in the Trash that were under this topic or its subtopics: a topic with
    /// any is not empty.
    pub trashed: i64,
    /// Items a drill session would serve now, learned ones left out.
    pub due: usize,
    /// Notes, cards and questions marked as learned, subtopics included.
    pub learned: i64,
    pub children: Vec<Topic>,
}

#[derive(Debug, Serialize)]
pub struct StoredItem {
    pub id: i64,
    pub revision: i64,
    pub content: Item,
}

/// An item as the browsing screen shows it.
#[derive(Debug, Serialize)]
pub struct ListedItem {
    pub id: i64,
    pub revision: i64,
    pub content: serde_json::Value,
    /// When it was marked as learned, if it is.
    pub learned_at: Option<i64>,
}

#[derive(Default, Clone, Copy)]
struct Counts {
    notes: i64,
    cards: i64,
    questions: i64,
    challenges: i64,
    code: i64,
    drawings: i64,
    trashed: i64,
    due: i64,
    new: i64,
    learned: i64,
}

/// Builds the children of `parent` and returns them with their summed counts.
fn build(
    parent: Option<i64>,
    children: &HashMap<Option<i64>, Vec<(i64, String)>>,
    own: &HashMap<i64, Counts>,
    allowance: i64,
) -> (Vec<Topic>, Counts) {
    let mut total = Counts::default();
    let mut list = Vec::new();
    for (id, name) in children.get(&parent).into_iter().flatten() {
        let (below, mut counts) = build(Some(*id), children, own, allowance);
        let mine = own.get(id).copied().unwrap_or_default();
        counts.notes += mine.notes;
        counts.cards += mine.cards;
        counts.questions += mine.questions;
        counts.challenges += mine.challenges;
        counts.code += mine.code;
        counts.drawings += mine.drawings;
        counts.trashed += mine.trashed;
        counts.due += mine.due;
        counts.new += mine.new;
        counts.learned += mine.learned;
        total.notes += counts.notes;
        total.cards += counts.cards;
        total.questions += counts.questions;
        total.challenges += counts.challenges;
        total.code += counts.code;
        total.drawings += counts.drawings;
        total.trashed += counts.trashed;
        total.due += counts.due;
        total.new += counts.new;
        total.learned += counts.learned;
        list.push(Topic {
            id: *id,
            name: name.clone(),
            notes: counts.notes,
            cards: counts.cards,
            questions: counts.questions,
            challenges: counts.challenges,
            code: counts.code,
            drawings: counts.drawings,
            trashed: counts.trashed,
            due: (counts.due + counts.new.min(allowance)) as usize,
            learned: counts.learned,
            children: below,
        });
    }
    (list, total)
}

/// What a drill shows before the answer. Never says which option is correct.
#[derive(Debug, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Prompt {
    Card {
        id: i64,
        front: String,
        back: String,
        learned: bool,
    },
    MultipleChoice {
        id: i64,
        prompt: String,
        options: Vec<ShownOption>,
        learned: bool,
    },
}

/// What a review would serve, shown before it starts.
#[derive(Debug, Serialize)]
pub struct Pool {
    pub available: usize,
    /// Learned items that a review leaves out and "include learned" would add.
    pub learned_excluded: usize,
}

#[derive(Debug, Serialize)]
pub struct ShownOption {
    /// Position in the stored question.
    pub index: usize,
    pub text: String,
}

#[derive(Debug, Serialize)]
pub struct Feedback {
    pub correct: bool,
    pub correct_index: usize,
    /// Why the chosen option is wrong, or the note on the correct one.
    pub explanation: Option<String>,
}

impl Db {
    /// The topic tree with counts. One pass over the data, however many topics there are.
    pub fn topics(&self, now: i64) -> Result<Vec<Topic>> {
        let mut own: HashMap<i64, Counts> = HashMap::new();
        let mut stmt = self.conn.prepare(
            "SELECT i.topic_id,
                    sum(i.kind = 'note'),
                    sum(i.kind = 'card'),
                    sum(i.kind = 'multiple_choice'),
                    sum(i.kind IN ('card', 'multiple_choice') AND s.due <= ?1 AND l.item_id IS NULL),
                    sum(i.kind IN ('card', 'multiple_choice') AND s.item_id IS NULL AND l.item_id IS NULL),
                    sum(i.kind = 'challenge'),
                    sum(l.item_id IS NOT NULL),
                    sum(i.kind = 'code'),
                    sum(i.kind = 'drawing')
             FROM live_items i LEFT JOIN schedule s ON s.item_id = i.id
                          LEFT JOIN learned l ON l.item_id = i.id
             GROUP BY i.topic_id",
        )?;
        let rows = stmt.query_map(params![now], |r| {
            let count = |i| r.get::<_, Option<i64>>(i).map(Option::unwrap_or_default);
            let counts = Counts {
                notes: count(1)?,
                cards: count(2)?,
                questions: count(3)?,
                due: count(4)?,
                new: count(5)?,
                challenges: count(6)?,
                learned: count(7)?,
                code: count(8)?,
                drawings: count(9)?,
                trashed: 0,
            };
            Ok((r.get::<_, i64>(0)?, counts))
        })?;
        for row in rows {
            let (topic, counts) = row?;
            own.insert(topic, counts);
        }

        let mut stmt = self.conn.prepare(
            "SELECT topic, count(*) FROM (
               SELECT topic_id AS topic FROM items WHERE trash_id IS NOT NULL
               UNION ALL
               SELECT parent_id FROM topics WHERE trash_id IS NOT NULL AND parent_id IS NOT NULL
             ) GROUP BY topic",
        )?;
        let rows = stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)))?;
        for row in rows {
            let (topic, trashed) = row?;
            own.entry(topic).or_default().trashed = trashed;
        }

        let mut children: HashMap<Option<i64>, Vec<(i64, String)>> = HashMap::new();
        let mut stmt = self
            .conn
            .prepare("SELECT id, parent_id, name FROM live_topics ORDER BY position, name_fold")?;
        let rows = stmt.query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, Option<i64>>(1)?,
                r.get::<_, String>(2)?,
            ))
        })?;
        for row in rows {
            let (id, parent, name) = row?;
            children.entry(parent).or_default().push((id, name));
        }

        let allowance = (NEW_PER_DAY - self.introduced_today(now)?).max(0);
        Ok(build(None, &children, &own, allowance).0)
    }

    fn introduced_today(&self, now: i64) -> Result<i64> {
        Ok(self.conn.query_row(
            "SELECT count(*) FROM schedule WHERE introduced_at IS NOT NULL
             AND date(introduced_at, 'unixepoch', 'localtime') = date(?1, 'unixepoch', 'localtime')",
            params![now],
            |r| r.get(0),
        )?)
    }

    pub fn items(&self, topic: i64) -> Result<Vec<StoredItem>> {
        let mut stmt = self.conn.prepare(&format!(
            "{SUBTREE} SELECT id, content, revision FROM live_items WHERE topic_id IN sub ORDER BY topic_id, id"
        ))?;
        let rows = stmt
            .query_map(params![topic], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, i64>(2)?,
                ))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        rows.into_iter()
            .map(|(id, content, revision)| {
                Ok(StoredItem {
                    id,
                    revision,
                    content: serde_json::from_str(&content)?,
                })
            })
            .collect()
    }

    /// The items of [`Db::items`] for the screen, as [`listed`] shows them.
    ///
    /// A drawing's scene and a code item's file contents are fetched when it is opened, not with
    /// the list: SQLite takes them out before the row reaches Rust, so a topic full of large
    /// drawings or code lists as fast as one of notes.
    pub fn listed_items(&self, topic: i64) -> Result<Vec<ListedItem>> {
        /// A drawing as listed, without its scene.
        #[derive(serde::Deserialize)]
        struct ListedDrawing {
            key: Option<String>,
            #[serde(default)]
            tags: Vec<String>,
            title: String,
        }
        let mut stmt = self.conn.prepare(&format!(
            "{SUBTREE} SELECT i.id, i.kind = 'drawing',
               CASE i.kind
                 WHEN 'drawing' THEN json_remove(i.content, '$.scene')
                 WHEN 'code' THEN json_set(i.content, '$.files', json((
                   SELECT json_group_array(json_object('name', value ->> 'name', 'content', ''))
                   FROM json_each(i.content, '$.files'))))
                 ELSE i.content END,
               revision, l.at
             FROM live_items i LEFT JOIN learned l ON l.item_id = i.id
             WHERE i.topic_id IN sub ORDER BY i.topic_id, i.id"
        ))?;
        let rows = stmt
            .query_map(params![topic], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, bool>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, i64>(3)?,
                    r.get::<_, Option<i64>>(4)?,
                ))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        rows.into_iter()
            .map(|(id, is_drawing, content, revision, learned_at)| {
                let content = if is_drawing {
                    let d: ListedDrawing = serde_json::from_str(&content)?;
                    json!({ "type": "drawing", "key": d.key, "tags": d.tags, "title": d.title })
                } else {
                    listed(serde_json::from_str(&content)?)?
                };
                Ok(ListedItem {
                    id,
                    revision,
                    content,
                    learned_at,
                })
            })
            .collect()
    }
}

/// What the list shows of an item that is not a drawing. A challenge sends its visible tests as
/// examples and only the number of hidden ones, so their values are not sent along. A code item
/// keeps its file names; the contents come with [`Db::code_item`].
fn listed(item: Item) -> Result<Value> {
    Ok(match &item {
        Item::Challenge {
            title,
            prompt,
            difficulty,
            function,
            compare,
            tests,
            ..
        } => {
            let (examples, hidden) = split_tests(tests);
            json!({
                "type": item.kind(),
                "title": title,
                "prompt": prompt,
                "difficulty": difficulty,
                "function": function,
                "any_order": *compare == Compare::AnyOrder,
                "examples": examples,
                "hidden": hidden,
            })
        }
        Item::Code {
            title,
            description,
            tags,
            files,
            ..
        } => json!({
            "type": item.kind(),
            "title": title,
            "description": description,
            "tags": tags,
            "files": files.iter().map(|f| &f.name).collect::<Vec<_>>(),
        }),
        other => serde_json::to_value(other)?,
    })
}

impl Db {
    /// Due items, then new items up to today's remaining allowance. Learned items are left out
    /// unless `include_learned`.
    fn queue_ids(&self, topic: i64, include_learned: bool, now: i64) -> Result<Vec<i64>> {
        let ids = |sql: &str, extra: i64| -> Result<Vec<i64>> {
            let mut stmt = self.conn.prepare(&format!("{SUBTREE} {sql}"))?;
            let rows = stmt.query_map(params![topic, extra, include_learned], |r| r.get(0))?;
            Ok(rows.collect::<rusqlite::Result<Vec<i64>>>()?)
        };
        let mut queue = ids(
            "SELECT i.id FROM live_items i JOIN schedule s ON s.item_id = i.id
             LEFT JOIN learned l ON l.item_id = i.id
             WHERE i.topic_id IN sub AND i.kind IN ('card', 'multiple_choice') AND s.due <= ?2
               AND (?3 OR l.item_id IS NULL)",
            now,
        )?;
        let introduced = self.introduced_today(now)?;
        queue.extend(ids(
            "SELECT i.id FROM live_items i LEFT JOIN schedule s ON s.item_id = i.id
             LEFT JOIN learned l ON l.item_id = i.id
             WHERE i.topic_id IN sub AND i.kind IN ('card', 'multiple_choice')
               AND s.item_id IS NULL AND (?3 OR l.item_id IS NULL)
             ORDER BY random() LIMIT ?2",
            (NEW_PER_DAY - introduced).max(0),
        )?);
        Ok(queue)
    }

    /// How many items a drill would serve, and how many more learned ones "include learned"
    /// would add. Both follow the daily limit on new items, so the two figures add up to what
    /// the longer session serves.
    pub fn drill_pool(&self, topic: i64, now: i64) -> Result<Pool> {
        let available = self.queue_ids(topic, false, now)?.len();
        // Due, learned or not; new and not learned; new and learned.
        let (due_learned, new_active, new_learned): (i64, i64, i64) = self.conn.query_row(
            &format!(
                "{SUBTREE} SELECT
                   coalesce(sum(s.item_id IS NOT NULL AND s.due <= ?2 AND l.item_id IS NOT NULL), 0),
                   coalesce(sum(s.item_id IS NULL AND l.item_id IS NULL), 0),
                   coalesce(sum(s.item_id IS NULL AND l.item_id IS NOT NULL), 0)
                 FROM live_items i
                 LEFT JOIN schedule s ON s.item_id = i.id
                 LEFT JOIN learned l ON l.item_id = i.id
                 WHERE i.topic_id IN sub AND i.kind IN ('card', 'multiple_choice')"
            ),
            params![topic, now],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )?;
        let allowance = (NEW_PER_DAY - self.introduced_today(now)?).max(0);
        let extra_new = (new_active + new_learned).min(allowance) - new_active.min(allowance);
        Ok(Pool {
            available,
            learned_excluded: (due_learned + extra_new) as usize,
        })
    }

    /// A drill session over a topic and its subtopics, mixed together. Learned items are left out.
    pub fn drill(&self, topic: i64, now: i64) -> Result<Vec<Prompt>> {
        self.drill_with(topic, false, now)
    }

    /// [`Db::drill`], with learned items served too when `include_learned`.
    pub fn drill_with(&self, topic: i64, include_learned: bool, now: i64) -> Result<Vec<Prompt>> {
        let mut ids = self.queue_ids(topic, include_learned, now)?;
        let mut rng = rand::rng();
        ids.shuffle(&mut rng);
        ids.into_iter()
            .map(|id| match self.item(id)?.0 {
                Item::Card { front, back, .. } => Ok(Prompt::Card {
                    id,
                    front,
                    back,
                    learned: self.is_learned(id)?,
                }),
                Item::MultipleChoice {
                    prompt, options, ..
                } => {
                    let mut shown: Vec<ShownOption> = options
                        .into_iter()
                        .enumerate()
                        .map(|(index, o)| ShownOption {
                            index,
                            text: o.text,
                        })
                        .collect();
                    shown.shuffle(&mut rng);
                    Ok(Prompt::MultipleChoice {
                        id,
                        prompt,
                        options: shown,
                        learned: self.is_learned(id)?,
                    })
                }
                Item::Note { .. }
                | Item::Challenge { .. }
                | Item::Drawing { .. }
                | Item::Code { .. } => Err(Error::Rejected(
                    "only cards and questions are drilled".into(),
                )),
            })
            .collect()
    }

    /// The current content and revision of an item.
    pub(crate) fn item(&self, id: i64) -> Result<(Item, i64)> {
        crate::trash::refuse_trashed(&self.conn, id)?;
        let (content, revision): (String, i64) = self
            .conn
            .query_row(
                "SELECT content, revision FROM live_items WHERE id = ?1",
                params![id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?
            .ok_or_else(|| Error::Rejected("this item no longer exists".into()))?;
        Ok((serde_json::from_str(&content)?, revision))
    }

    pub fn answer_card(&mut self, id: i64, remembered: bool, ms: i64, now: i64) -> Result<()> {
        let (item, revision) = self.item(id)?;
        if !matches!(item, Item::Card { .. }) {
            return Err(Error::Rejected("this item is not a card".into()));
        }
        let rating = if remembered { GOOD } else { AGAIN };
        let tx = self
            .conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        crate::trash::refuse_trashed(&tx, id)?;
        review(
            &tx,
            Review {
                id,
                revision,
                rating,
                ms: Some(ms),
                chosen: None,
                source: "drill",
                now,
            },
        )?;
        Ok(tx.commit()?)
    }

    pub fn answer_choice(
        &mut self,
        id: i64,
        chosen: usize,
        guessed: bool,
        ms: i64,
        now: i64,
    ) -> Result<Feedback> {
        let (item, revision) = self.item(id)?;
        let Item::MultipleChoice { options, .. } = item else {
            return Err(Error::Rejected("this item is not a question".into()));
        };
        let option = options
            .get(chosen)
            .ok_or_else(|| Error::Rejected("no such option".into()))?;
        let correct_index = options.iter().position(|o| o.correct).unwrap_or(0);
        let rating = match (option.correct, guessed) {
            (false, _) => AGAIN,
            (true, true) => HARD,
            (true, false) => GOOD,
        };
        let tx = self
            .conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        crate::trash::refuse_trashed(&tx, id)?;
        review(
            &tx,
            Review {
                id,
                revision,
                rating,
                ms: Some(ms),
                chosen: Some(chosen),
                source: "drill",
                now,
            },
        )?;
        tx.commit()?;
        Ok(Feedback {
            correct: option.correct,
            correct_index,
            explanation: option.explanation.clone(),
        })
    }
}

pub(crate) struct Review {
    pub id: i64,
    pub revision: i64,
    pub rating: u32,
    pub ms: Option<i64>,
    pub chosen: Option<usize>,
    pub source: &'static str,
    pub now: i64,
}

/// Logs a review and moves the item's schedule.
pub(crate) fn review(conn: &Connection, r: Review) -> Result<()> {
    let previous: Option<(f32, f32, f32, i64)> = conn
        .query_row(
            "SELECT stability, difficulty, stability_fast, last_review FROM schedule WHERE item_id = ?1",
            params![r.id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        )
        .optional()?;
    let state = previous.map(|(stability, difficulty, stability_fast, _)| MemoryState {
        stability,
        difficulty,
        stability_fast,
    });
    let elapsed = previous.map_or(0.0, |(.., last)| (r.now - last).max(0) as f32 / DAY);
    let next = FSRS::default()
        .next_states_with_elapsed_days(state, RETENTION, elapsed)
        .map_err(|e| Error::Scheduling(e.to_string()))?;
    let chosen = match r.rating {
        AGAIN => next.again,
        HARD => next.hard,
        GOOD => next.good,
        _ => next.easy,
    };
    // A minute at least, so a missed item does not come back within the same click.
    let due = r.now + ((chosen.interval * DAY) as i64).max(60);
    // Only drilling uses up the daily allowance of new items.
    let introduced = (r.source == "drill" && previous.is_none()).then_some(r.now);
    conn.execute(
        "INSERT INTO schedule (item_id, stability, difficulty, stability_fast, last_review, due, introduced_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
         ON CONFLICT (item_id) DO UPDATE SET stability = ?2, difficulty = ?3, stability_fast = ?4,
           last_review = ?5, due = ?6",
        params![
            r.id,
            chosen.memory.stability,
            chosen.memory.difficulty,
            chosen.memory.stability_fast,
            r.now,
            due,
            introduced
        ],
    )?;
    conn.execute(
        "INSERT INTO review_log (item_id, revision, at, rating, response_ms, chosen_option, source)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            r.id,
            r.revision,
            r.now,
            r.rating,
            r.ms,
            r.chosen.map(|c| c as i64),
            r.source
        ],
    )?;
    Ok(())
}
