//! Example studies, loaded through the normal import on a first start.

use std::collections::HashSet;

use rusqlite::params;
use serde::Serialize;

use crate::format::{self, Difficulty, Item, Payload};
use crate::{Db, Error, ImportOptions, Result};

pub const SEEDS: &[&str] = &[
    include_str!("../seeds/arithmetic.json"),
    include_str!("../seeds/algebra.json"),
    include_str!("../seeds/geometry.json"),
    include_str!("../seeds/derivatives.json"),
    include_str!("../seeds/python.json"),
    include_str!("../seeds/javascript.json"),
    include_str!("../seeds/rust.json"),
    include_str!("../seeds/lua.json"),
    include_str!("../seeds/challenges-arrays.json"),
    include_str!("../seeds/challenges-strings.json"),
    include_str!("../seeds/challenges-math.json"),
    include_str!("../seeds/challenges-hash-maps.json"),
    include_str!("../seeds/challenges-stacks.json"),
    include_str!("../seeds/challenges-searching.json"),
    include_str!("../seeds/challenges-sorting.json"),
    include_str!("../seeds/challenges-recursion-dp.json"),
    include_str!("../seeds/reading-english.json"),
    include_str!("../seeds/reading-spanish.json"),
    include_str!("../seeds/welcome.json"),
];

/// One of the challenges that ship with the app, as the reader chooses among them. Its statement,
/// starter code and tests stay in the core.
#[derive(Debug, Serialize)]
pub struct ExampleChallenge {
    pub key: String,
    pub title: String,
    pub difficulty: Difficulty,
    pub tags: Vec<String>,
    /// The topic it is added to, as "A > B".
    pub topic: String,
    /// Some item already has its key.
    pub added: bool,
}

/// The seed files that hold challenges, each with only those.
fn challenge_payloads() -> Result<Vec<Payload>> {
    let mut payloads = Vec::new();
    for json in SEEDS {
        let mut payload = format::parse(json)?;
        payload
            .items
            .retain(|item| matches!(item, Item::Challenge { .. }));
        if !payload.items.is_empty() {
            payloads.push(payload);
        }
    }
    Ok(payloads)
}

impl Db {
    /// Loads the examples into an empty database. Returns whether it did.
    pub fn seed_if_empty(&mut self, now: i64) -> Result<bool> {
        if !self.is_empty()? {
            return Ok(false);
        }
        let options = ImportOptions {
            create_topics: true,
            update_existing: false,
        };
        for json in SEEDS {
            self.import(json, "seed", options, now)?;
        }
        Ok(true)
    }

    /// Adds the example challenges whose key no item has yet, wherever it is now.
    /// Existing content is never changed, so asking twice adds nothing the second
    /// time. Returns how many were added.
    pub fn add_example_challenges(&mut self, now: i64) -> Result<usize> {
        let options = ImportOptions {
            create_topics: true,
            update_existing: false,
        };
        let mut added = 0;
        for json in SEEDS {
            let mut payload = format::parse(json)?;
            let mut missing = Vec::new();
            for item in payload.items {
                if matches!(item, Item::Challenge { .. }) && !self.has_key(item.key())? {
                    missing.push(item);
                }
            }
            if missing.is_empty() {
                continue;
            }
            payload.items = missing;
            let json = serde_json::to_string(&payload)?;
            added += self.import(&json, "seed", options, now)?.added;
        }
        Ok(added)
    }

    /// The challenges that ship with the app, in the order of the seed files.
    pub fn example_challenges(&self) -> Result<Vec<ExampleChallenge>> {
        let mut list = Vec::new();
        for payload in challenge_payloads()? {
            let topic = payload.topic.join(" > ");
            for item in payload.items {
                if let Item::Challenge {
                    key: Some(key),
                    title,
                    difficulty,
                    tags,
                    ..
                } = item
                {
                    let added = self.has_key(Some(&key))?;
                    list.push(ExampleChallenge {
                        key,
                        title,
                        difficulty,
                        tags,
                        topic: topic.clone(),
                        added,
                    });
                }
            }
        }
        Ok(list)
    }

    /// Adds the shipped challenges with these keys, skipping any key an item already has. Only the
    /// keys come from the caller: the content is the app's own, which is why it counts as shipped.
    /// Every key is checked before anything is written. Returns how many were added.
    pub fn add_chosen_examples(&mut self, keys: &[String], now: i64) -> Result<usize> {
        let payloads = challenge_payloads()?;
        let shipped: HashSet<&str> = payloads
            .iter()
            .flat_map(|payload| payload.items.iter().filter_map(Item::key))
            .collect();
        // Before repeats are dropped, so the list itself stays short.
        if keys.len() > shipped.len() {
            return Err(Error::Rejected(
                "more keys were sent than there are example challenges".into(),
            ));
        }
        let chosen: HashSet<&str> = keys.iter().map(String::as_str).collect();
        if !chosen.is_subset(&shipped) {
            return Err(Error::Rejected(
                "one of the chosen challenges is not an example of this app".into(),
            ));
        }
        let options = ImportOptions {
            create_topics: true,
            update_existing: false,
        };
        let mut added = 0;
        for mut payload in payloads {
            let mut missing = Vec::new();
            for item in payload.items {
                if item.key().is_some_and(|key| chosen.contains(key))
                    && !self.has_key(item.key())?
                {
                    missing.push(item);
                }
            }
            if missing.is_empty() {
                continue;
            }
            payload.items = missing;
            let json = serde_json::to_string(&payload)?;
            added += self.import(&json, "seed", options, now)?.added;
        }
        Ok(added)
    }

    fn has_key(&self, key: Option<&str>) -> Result<bool> {
        Ok(self.conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM items WHERE key = ?1)",
            params![key],
            |r| r.get(0),
        )?)
    }
}
