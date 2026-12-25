//! Whether a database that did not come from this program's own hands holds only the tables and
//! indexes this app writes. "No trigger or view" is not enough: a `CHECK`, a foreign-key action or
//! a conflict clause changes what a write does or what a check costs, and a virtual table runs
//! extension code. So the schema is read before anything else looks at the data.
//!
//! **A change to the schema in `db.rs` must be accepted here too.**

use std::collections::{BTreeMap, HashMap, HashSet};

use rusqlite::Connection;

use crate::db::SCHEMA;
use crate::{Error, Result};

const MAX_OBJECTS: i64 = 64;
const MAX_SQL: i64 = 8 * 1024;

/// The table of one video per note that an earlier development build made; opening drops it.
const NOTE_VIDEOS: &str = "CREATE TABLE note_videos (
  item_id INTEGER PRIMARY KEY REFERENCES items(id) ON DELETE CASCADE,
  video_id TEXT NOT NULL CHECK (length(video_id) = 11),
  title TEXT NOT NULL DEFAULT '',
  lang TEXT NOT NULL DEFAULT '',
  source TEXT NOT NULL CHECK (source IN ('fetched', 'pasted')),
  transcript TEXT NOT NULL DEFAULT '[]'
);";

/// The tables of highlights that two earlier development builds made. Opening leaves them.
const OLD_HIGHLIGHTS: &str = "CREATE TABLE note_phrases (
  item_id INTEGER NOT NULL REFERENCES items(id) ON DELETE CASCADE,
  norm TEXT NOT NULL,
  shown TEXT NOT NULL,
  at INTEGER NOT NULL,
  meaning TEXT NOT NULL DEFAULT '',
  color TEXT NOT NULL DEFAULT '' CHECK (color IN ('', 'yellow', 'green', 'blue', 'pink', 'orange', 'purple')),
  PRIMARY KEY (item_id, norm)
);
CREATE TABLE note_phrase_places (
  item_id INTEGER NOT NULL,
  norm TEXT NOT NULL,
  nth INTEGER NOT NULL CHECK (nth >= 0),
  before TEXT NOT NULL,
  after TEXT NOT NULL,
  PRIMARY KEY (item_id, norm, nth, before, after),
  FOREIGN KEY (item_id, norm) REFERENCES note_phrases(item_id, norm) ON DELETE CASCADE ON UPDATE CASCADE
);
CREATE TABLE note_highlights (
  item_id INTEGER PRIMARY KEY REFERENCES items(id) ON DELETE CASCADE,
  lang TEXT NOT NULL
);";

/// Indexes as builds before the trash wrote them, which opening replaces.
const OLD_INDEXES: [&str; 2] = [
    "CREATE UNIQUE INDEX topics_sibling ON topics (ifnull(parent_id, 0), name_fold)",
    "CREATE UNIQUE INDEX items_key ON items (topic_id, key) WHERE key IS NOT NULL",
];

/// Columns an older shape lacks, which opening adds.
const ADDED_LATER: [(&str, &str); 8] = [
    ("topics", "position"),
    ("topics", "trash_id"),
    ("items", "trash_id"),
    ("highlight_notes", "status"),
    ("highlight_notes", "card_key"),
    ("exams", "requested"),
    ("exams", "include_learned"),
    ("exams", "total"),
];

/// Tables a database of the given version may lack, because opening it makes them.
fn may_lack(table: &str, version: i64) -> bool {
    match table {
        "learned" => version < 2,
        "highlight_notes" | "video_transcripts" | "item_ids" | "trash" => true,
        "note_videos" | "sqlite_sequence" => true,
        "exam_topics" => true,
        "note_phrases" | "note_phrase_places" | "note_highlights" => true,
        _ => false,
    }
}

pub(crate) fn unexpected() -> Error {
    Error::Rejected(
        "the database of that profile is not laid out as Atlas Learn writes it, so it was not opened"
            .into(),
    )
}

#[derive(Debug, PartialEq, Eq, Hash)]
enum Token {
    Word(String),
    Name(String),
    Text(String),
    Sign(char),
}

/// The words of a statement, without comments and spacing.
fn tokens(sql: &str) -> Vec<Token> {
    let mut chars = sql.chars().peekable();
    let mut out = Vec::new();
    while let Some(c) = chars.next() {
        match c {
            c if c.is_whitespace() => {}
            '-' if chars.peek() == Some(&'-') => {
                for c in chars.by_ref() {
                    if c == '\n' {
                        break;
                    }
                }
            }
            '/' if chars.peek() == Some(&'*') => {
                chars.next();
                let mut last = ' ';
                for c in chars.by_ref() {
                    if last == '*' && c == '/' {
                        break;
                    }
                    last = c;
                }
            }
            '\'' | '"' | '`' | '[' => {
                let end = if c == '[' { ']' } else { c };
                let mut text = String::new();
                while let Some(c) = chars.next() {
                    if c == end {
                        if end != ']' && chars.peek() == Some(&end) {
                            chars.next();
                        } else {
                            break;
                        }
                    }
                    text.push(c);
                }
                out.push(if c == '\'' {
                    Token::Text(text)
                } else {
                    Token::Name(text.to_ascii_lowercase())
                });
            }
            c if c.is_alphanumeric() || c == '_' => {
                let mut word = c.to_string();
                while let Some(c) = chars.next_if(|c| c.is_alphanumeric() || *c == '_') {
                    word.push(c);
                }
                out.push(Token::Word(word.to_ascii_lowercase()));
            }
            other => out.push(Token::Sign(other)),
        }
    }
    out
}

/// Whether `sql` creates an ordinary table of that name. A virtual table can claim a page of its
/// own in a crafted file, and asking about its columns would run its module.
fn plain_table(sql: &str, name: &str) -> bool {
    let words = tokens(sql);
    let name = name.to_ascii_lowercase();
    matches!(
        words.as_slice(),
        [Token::Word(create), Token::Word(table), Token::Word(n) | Token::Name(n), Token::Sign('('), ..]
            if create == "create" && table == "table" && *n == name
    )
}

/// Whether a table says something that changes it and that no table of the app says.
fn foreign_words(sql: &str) -> bool {
    tokens(sql).iter().any(|t| {
        matches!(t, Token::Word(w) if matches!(w.as_str(), "collate" | "strict" | "without" | "unique"))
    })
}

/// The text of each `CHECK (...)`, and whether there is a conflict clause.
fn rules(sql: &str) -> (Vec<String>, bool) {
    let words = tokens(sql);
    let word = |t: &Token, w: &str| matches!(t, Token::Word(x) if x == w);
    let conflict = words
        .windows(2)
        .any(|p| word(&p[0], "on") && word(&p[1], "conflict"));
    let mut checks = Vec::new();
    for (at, token) in words.iter().enumerate() {
        if !word(token, "check") {
            continue;
        }
        let mut depth = 0;
        let mut body = Vec::new();
        for token in &words[at + 1..] {
            match token {
                Token::Sign('(') => depth += 1,
                Token::Sign(')') => depth -= 1,
                _ => {}
            }
            body.push(token);
            if depth <= 0 {
                break;
            }
        }
        checks.push(format!("{body:?}"));
    }
    (checks, conflict)
}

type Column = (String, i64, Option<String>, i64, i64);

fn columns(conn: &Connection, table: &str) -> Result<HashMap<String, Column>> {
    // `table` is one of the names of the reference.
    let mut statement = conn.prepare(&format!("PRAGMA main.table_xinfo(\"{table}\")"))?;
    let rows = statement.query_map([], |r| {
        Ok((
            r.get::<_, String>("name")?.to_ascii_lowercase(),
            (
                r.get::<_, String>("type")?.to_ascii_uppercase(),
                r.get("notnull")?,
                r.get("dflt_value")?,
                r.get("pk")?,
                r.get("hidden")?,
            ),
        ))
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// The foreign keys of a table, each whole: a key over two columns is not two keys over one.
fn foreign_keys(conn: &Connection, table: &str) -> Result<HashSet<Vec<String>>> {
    let mut statement = conn.prepare(&format!("PRAGMA main.foreign_key_list(\"{table}\")"))?;
    let rows = statement.query_map([], |r| {
        Ok((
            r.get::<_, i64>("id")?,
            r.get::<_, i64>("seq")?,
            format!(
                "{} {} {:?} {} {}",
                r.get::<_, String>("table")?,
                r.get::<_, String>("from")?,
                r.get::<_, Option<String>>("to")?,
                r.get::<_, String>("on_update")?,
                r.get::<_, String>("on_delete")?,
            )
            .to_ascii_lowercase(),
        ))
    })?;
    let mut keys: BTreeMap<i64, BTreeMap<i64, String>> = BTreeMap::new();
    for row in rows {
        let (id, seq, part) = row?;
        keys.entry(id).or_default().insert(seq, part);
    }
    // Kept as a list: joined text could be imitated by a table's name.
    Ok(keys
        .into_values()
        .map(|parts| parts.into_values().collect())
        .collect())
}

struct Object {
    kind: String,
    name: String,
    table: String,
    root: i64,
    sql: Option<String>,
}

fn objects(conn: &Connection) -> Result<Vec<Object>> {
    let mut statement = conn
        .prepare("SELECT type, name, tbl_name, ifnull(rootpage, 0), sql FROM main.sqlite_schema")?;
    let rows = statement.query_map([], |r| {
        Ok(Object {
            kind: r.get(0)?,
            // SQLite ignores the letter case of these names, so the checks do too.
            name: r.get::<_, String>(1)?.to_ascii_lowercase(),
            table: r.get::<_, String>(2)?.to_ascii_lowercase(),
            root: r.get(3)?,
            sql: r.get(4)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// Refuses a database of schema `version` that holds anything this app did not write there.
pub(crate) fn check(conn: &Connection, version: i64) -> Result<()> {
    let (count, longest): (i64, i64) = conn.query_row(
        "SELECT count(*), ifnull(max(length(sql)), 0) FROM main.sqlite_schema",
        [],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    if count > MAX_OBJECTS || longest > MAX_SQL {
        return Err(unexpected());
    }
    let reference = Connection::open_in_memory()?;
    reference.execute_batch(&format!("{SCHEMA} {NOTE_VIDEOS} {OLD_HIGHLIGHTS}"))?;
    let known = objects(&reference)?;
    let tables: HashMap<&str, &Object> = known
        .iter()
        .filter(|o| o.kind == "table")
        .map(|o| (o.name.as_str(), o))
        .collect();
    let indexes: Vec<(&str, Vec<Token>)> = known
        .iter()
        .filter(|o| o.kind == "index")
        .filter_map(|o| Some((o.name.as_str(), tokens(o.sql.as_deref()?))))
        .chain(OLD_INDEXES.iter().map(|sql| {
            let name = if sql.contains("topics_sibling") {
                "topics_sibling"
            } else {
                "items_key"
            };
            (name, tokens(sql))
        }))
        .collect();

    // Every object is judged by its own row before any statement touches a table.
    let found = objects(conn)?;
    // Two names that differ only in letter case are one name to SQLite, and only a crafted file
    // holds both.
    let mut names = HashSet::new();
    if !found.iter().all(|o| names.insert(o.name.as_str())) {
        return Err(unexpected());
    }
    for object in &found {
        let fine = match object.kind.as_str() {
            // A virtual table has no page of its own.
            "table" => {
                object.root > 0
                    && tables.contains_key(object.name.as_str())
                    && object
                        .sql
                        .as_deref()
                        .is_some_and(|sql| plain_table(sql, &object.name) && !foreign_words(sql))
            }
            "index" => {
                tables.contains_key(object.table.as_str())
                    && match &object.sql {
                        // Made by SQLite for a key: only the ones the app's own keys make.
                        None => known.iter().any(|k| k.name == object.name),
                        Some(sql) => {
                            let words = tokens(sql);
                            indexes
                                .iter()
                                .any(|(name, known)| *name == object.name && *known == words)
                        }
                    }
            }
            _ => false,
        };
        if !fine {
            return Err(unexpected());
        }
    }
    for object in found.iter().filter(|o| o.kind == "table") {
        let name = object.name.as_str();
        // SQLite's own, made for `AUTOINCREMENT`: a crafted one could still carry a rule.
        if name == "sqlite_sequence" {
            let words = |o: &Object| o.sql.as_deref().map(tokens);
            if words(object) != words(tables[name]) {
                return Err(unexpected());
            }
            continue;
        }
        let known_sql = tables[name].sql.as_deref().unwrap_or_default();
        let (checks, conflict) = rules(object.sql.as_deref().ok_or_else(unexpected)?);
        let (allowed, _) = rules(known_sql);
        if conflict || checks.iter().any(|c| !allowed.contains(c)) {
            return Err(unexpected());
        }
        let has = columns(conn, name)?;
        let wanted = columns(&reference, name)?;
        for (column, shape) in &has {
            let Some(known) = wanted.get(column) else {
                return Err(unexpected());
            };
            // An earlier build made the highlight note with no default.
            let old_note = name == "highlight_notes" && column == "note" && shape.2.is_none();
            if shape != known && !old_note {
                return Err(unexpected());
            }
        }
        let lacking = wanted
            .keys()
            .filter(|column| !has.contains_key(*column))
            .any(|column| !ADDED_LATER.contains(&(name, column.as_str())));
        let keys = foreign_keys(conn, name)?;
        let known_keys = foreign_keys(&reference, name)?;
        // Merging and purging topics rely on the cascades of `exam_topics`, and no build made it
        // without them.
        let dropped = name == "exam_topics" && keys != known_keys;
        if lacking || dropped || !keys.is_subset(&known_keys) {
            return Err(unexpected());
        }
    }
    let present: HashSet<&str> = found
        .iter()
        .filter(|o| o.kind == "table")
        .map(|o| o.name.as_str())
        .collect();
    if tables
        .keys()
        .any(|table| !present.contains(table) && !may_lack(table, version))
    {
        return Err(unexpected());
    }
    Ok(())
}

#[cfg(test)]
#[path = "schema_check_tests.rs"]
mod tests;
