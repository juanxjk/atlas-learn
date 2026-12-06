//! Example studies, loaded through the normal import on a first start.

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
}
