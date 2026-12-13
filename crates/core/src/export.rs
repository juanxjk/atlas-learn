//! Reading a profile's content back out as import payloads, so it can be shared.
//!
//! Only content leaves: topics and items, as the import format has them. Nothing about studying
//! does (answers, schedules, exams, learned marks), and nothing that came with the app.

use std::collections::{BTreeMap, HashMap};

use rusqlite::params;

use crate::format::{Item, Payload};
use crate::{Db, Result};

/// The batch source only the app's own examples have; they are not exported.
const SHIPPED: &str = "seed";
/// Bytes a payload takes besides its items: the version, the topic path and the punctuation.
const OVERHEAD: usize = 500;

/// How big one exported file may be.
#[derive(Debug, Clone, Copy)]
pub struct Limits {
    pub max_items: usize,
    pub max_bytes: usize,
}

impl Db {
    /// The content of the profile as import payloads: one or more for every topic that holds items,
    /// in topic path order, each within `limits`. Topics with no items are not included.
    ///
    /// Items keep their key and tags. Items that came with the app are left out. Every payload is
    /// the same JSON that was stored, so it passes the import validation again.
    pub fn export_payloads(&self, limits: Limits) -> Result<Vec<Payload>> {
        let mut topics = HashMap::new();
        {
            let mut stmt = self
                .conn
                .prepare("SELECT id, parent_id, name FROM topics")?;
            let rows = stmt.query_map([], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, Option<i64>>(1)?,
                    r.get::<_, String>(2)?,
                ))
            })?;
            for row in rows {
                let (id, parent, name) = row?;
                topics.insert(id, (parent, name));
            }
        }
        let path_of = |mut id: i64| -> Vec<String> {
            let mut path = Vec::new();
            // The tree is at most 16 deep; the bound also stops a damaged loop.
            while let Some((parent, name)) = topics.get(&id) {
                path.push(name.clone());
                match parent {
                    Some(parent) if path.len() < 64 => id = *parent,
                    _ => break,
                }
            }
            path.reverse();
            path
        };

        let mut by_path: BTreeMap<Vec<String>, Vec<Item>> = BTreeMap::new();
        {
            let mut stmt = self.conn.prepare(
                "SELECT i.topic_id, i.content
                 FROM items i
                 JOIN item_revisions r ON r.item_id = i.id AND r.revision = i.revision
                 JOIN import_batches b ON b.id = r.batch_id
                 WHERE b.source <> ?1
                 ORDER BY i.id",
            )?;
            let rows = stmt.query_map(params![SHIPPED], |r| {
                Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))
            })?;
            for row in rows {
                let (topic, content) = row?;
                by_path
                    .entry(path_of(topic))
                    .or_default()
                    .push(serde_json::from_str(&content)?);
            }
        }

        let mut out = Vec::new();
        for (topic, items) in by_path {
            let mut chunk: Vec<Item> = Vec::new();
            let mut bytes = OVERHEAD + topic.iter().map(String::len).sum::<usize>();
            for item in items {
                let size = serde_json::to_string(&item)?.len() + 1;
                if !chunk.is_empty()
                    && (chunk.len() >= limits.max_items || bytes + size > limits.max_bytes)
                {
                    out.push(payload(&topic, std::mem::take(&mut chunk)));
                    bytes = OVERHEAD + topic.iter().map(String::len).sum::<usize>();
                }
                bytes += size;
                chunk.push(item);
            }
            if !chunk.is_empty() {
                out.push(payload(&topic, chunk));
            }
        }
        Ok(out)
    }
}

fn payload(topic: &[String], items: Vec<Item>) -> Payload {
    Payload {
        version: 1,
        topic: topic.to_vec(),
        items,
    }
}
