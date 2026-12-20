//! Example studies, loaded through the normal import on a first start.

use rusqlite::params;

use crate::format::{self, Item};
use crate::{Db, ImportOptions, Result};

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

    fn has_key(&self, key: Option<&str>) -> Result<bool> {
        Ok(self.conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM items WHERE key = ?1)",
            params![key],
            |r| r.get(0),
        )?)
    }
}
