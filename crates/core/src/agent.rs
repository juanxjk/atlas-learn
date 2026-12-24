//! What an AI agent may read: the topic paths and short snippets of stored text.
//!
//! Stored text may come from anywhere, so everything returned here is cut to a small size, with
//! control, line-ordering and zero-width characters removed (an agent reads these as data).

use std::borrow::Cow;
use std::collections::HashMap;

use unicode_normalization::UnicodeNormalization;

use crate::format::Item;
use crate::study::Topic;
use crate::{Db, Error, Result};

/// Topics returned by [`Db::topic_paths`] at most.
pub const MAX_TOPICS: usize = 500;
/// Characters of a topic name or key returned to an agent.
pub const MAX_LABEL: usize = 200;
/// Characters of a search query.
pub const MAX_QUERY: usize = 200;
/// Search results returned at most.
pub const MAX_RESULTS: usize = 20;
/// Characters of a search snippet.
pub const MAX_SNIPPET: usize = 200;
/// Characters of text before the match that a snippet starts with.
const LEAD: usize = 60;

/// A topic as an agent sees it: its path and how much it holds, with sub-topics included.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TopicPath {
    pub path: Vec<String>,
    pub notes: i64,
    pub cards: i64,
    pub questions: i64,
    /// True when a name in `path` was shortened or had characters removed, so it is no longer the
    /// exact name: an agent must not import into it by that path.
    pub altered: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TopicPaths {
    pub topics: Vec<TopicPath>,
    /// More topics exist than were returned (too many, or deeper than asked).
    pub truncated: bool,
}

/// One line of plain text, at most `max` characters: control characters, line and word
/// ordering marks and zero-width characters are removed, runs of white space become one space.
/// A cut text ends with an ellipsis.
pub fn clean(text: &str, max: usize) -> String {
    let mut out = String::new();
    let mut pending_space = false;
    let mut count = 0usize;
    for ch in text.chars() {
        if ch.is_whitespace() {
            pending_space = !out.is_empty();
            continue;
        }
        if ch.is_control() || hidden(ch) {
            continue;
        }
        if pending_space {
            if count + 1 > max {
                return cut(out);
            }
            out.push(' ');
            count += 1;
            pending_space = false;
        }
        if count + 1 > max {
            return cut(out);
        }
        out.push(ch);
        count += 1;
    }
    out
}

fn cut(mut text: String) -> String {
    text.truncate(text.trim_end().len());
    text.push('…');
    text
}

/// Characters that show nothing or change how the text around them is ordered.
fn hidden(ch: char) -> bool {
    matches!(
        ch,
        '\u{200B}'..='\u{200F}'
            | '\u{202A}'..='\u{202E}'
            | '\u{2060}'..='\u{2064}'
            | '\u{2066}'..='\u{2069}'
            | '\u{FEFF}'
            | '\u{061C}'
            | '\u{180E}'
            | '\u{FE00}'..='\u{FE0F}'
            | '\u{E0000}'..='\u{E007F}'
            | '\u{E0100}'..='\u{E01EF}'
            | '\u{00AD}'
    )
}

fn flatten(
    topics: &[Topic],
    prefix: &mut Vec<String>,
    max_depth: usize,
    out: &mut Vec<TopicPath>,
    truncated: &mut bool,
    altered: bool,
) {
    for topic in topics {
        if out.len() >= MAX_TOPICS {
            *truncated = true;
            return;
        }
        let name = clean(&topic.name, MAX_LABEL);
        let altered = altered || name != topic.name;
        prefix.push(name);
        out.push(TopicPath {
            altered,
            path: prefix.clone(),
            notes: topic.notes,
            cards: topic.cards,
            questions: topic.questions,
        });
        if prefix.len() < max_depth {
            flatten(&topic.children, prefix, max_depth, out, truncated, altered);
        } else if !topic.children.is_empty() {
            *truncated = true;
        }
        prefix.pop();
        if *truncated && out.len() >= MAX_TOPICS {
            return;
        }
    }
}

impl Db {
    /// Every topic as a path with counts, parents before their children, at most [`MAX_TOPICS`]
    /// of them and `max_depth` levels deep.
    pub fn topic_paths(&self, max_depth: usize) -> Result<TopicPaths> {
        let tree = self.topics(0)?;
        let mut topics = Vec::new();
        let mut truncated = false;
        flatten(
            &tree,
            &mut Vec::new(),
            max_depth,
            &mut topics,
            &mut truncated,
            false,
        );
        Ok(TopicPaths { topics, truncated })
    }
}

/// One item found by [`Db::search_items`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hit {
    pub topic: Vec<String>,
    /// `note`, `card`, `multiple_choice` or `challenge`.
    pub kind: &'static str,
    pub key: Option<String>,
    pub snippet: String,
    /// True when the topic path or the key above is not exact (see [`TopicPath::altered`]).
    pub altered: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub hits: Vec<Hit>,
    /// More items matched than were returned.
    pub truncated: bool,
}

fn fold(text: &str) -> String {
    text.nfc().collect::<String>().to_lowercase()
}

/// The fields of an item that a search reads, in the order a snippet prefers them.
/// An item's kind, key and the texts a search reads.
type Fields<'a> = (&'static str, Option<&'a str>, Vec<Cow<'a, str>>);

/// The texts of an item that a search reads. A note's body is read without its highlights, so
/// `==` and the colors and notes of its highlights are never matched nor shown.
fn fields(item: &Item) -> Option<Fields<'_>> {
    match item {
        Item::Note {
            key, title, body, ..
        } => Some((
            "note",
            key.as_deref(),
            vec![title.into(), crate::highlights::plain_text(body).into()],
        )),
        Item::Card {
            key, front, back, ..
        } => Some(("card", key.as_deref(), vec![front.into(), back.into()])),
        Item::MultipleChoice {
            key,
            prompt,
            options,
            ..
        } => {
            let mut all: Vec<Cow<'_, str>> = vec![prompt.into()];
            all.extend(options.iter().map(|o| o.text.as_str().into()));
            Some(("multiple_choice", key.as_deref(), all))
        }
        // Title and prompt only: starter code and tests (hidden ones included) are never read.
        Item::Challenge {
            key, title, prompt, ..
        } => Some((
            "challenge",
            key.as_deref(),
            vec![title.into(), prompt.into()],
        )),
        _ => None,
    }
}

fn snippet(field: &str, term: &str) -> String {
    let nfc: String = field.nfc().collect();
    let at = nfc
        .to_lowercase()
        .find(term)
        .map_or(0, |byte| nfc.to_lowercase()[..byte].chars().count());
    let start = at.saturating_sub(LEAD);
    let window: String = nfc.chars().skip(start).take(MAX_SNIPPET * 2).collect();
    let text = clean(&window, MAX_SNIPPET);
    if start > 0 {
        format!("…{text}")
    } else {
        text
    }
}

impl Db {
    /// Finds notes, cards, questions and challenges whose text holds every word of `query`
    /// (ignoring case), optionally only under the topic `within`. Drawings, code and learned state
    /// play no part: only the text a person wrote is read, never the names of stored fields.
    pub fn search_items(
        &self,
        query: &str,
        within: Option<&[String]>,
        limit: usize,
    ) -> Result<Found> {
        let query: String = query.nfc().collect();
        let query = query.trim();
        if query.is_empty()
            || query.chars().count() > MAX_QUERY
            || query.chars().any(char::is_control)
        {
            return Err(Error::Rejected(format!(
                "the search must be 1 to {MAX_QUERY} characters, with no control characters"
            )));
        }
        let limit = limit.clamp(1, MAX_RESULTS);
        let terms: Vec<String> = query.split_whitespace().map(fold).collect();

        let mut names: HashMap<i64, (Option<i64>, String)> = HashMap::new();
        let mut stmt = self
            .conn
            .prepare("SELECT id, parent_id, name FROM live_topics")?;
        for row in stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))? {
            let (id, parent, name): (i64, Option<i64>, String) = row?;
            names.insert(id, (parent, name));
        }
        let path_of = |mut id: i64| {
            // A profile from elsewhere may hold a loop of parents: the walk is bounded by the
            // deepest path the format allows, and a longer chain has no path.
            let mut path = Vec::new();
            while let Some((parent, name)) = names.get(&id) {
                if path.len() > crate::format::MAX_DEPTH {
                    return None;
                }
                path.push(name.clone());
                match parent {
                    Some(p) => id = *p,
                    None => break,
                }
            }
            path.reverse();
            Some(path)
        };
        let wanted: Option<Vec<String>> = within.map(|w| w.iter().map(|n| fold(n)).collect());
        if let Some(wanted) = &wanted {
            let mut exists = false;
            for id in names.keys() {
                let path: Vec<String> = path_of(*id)
                    .unwrap_or_default()
                    .iter()
                    .map(|n| fold(n))
                    .collect();
                exists |= path == *wanted;
            }
            if !exists {
                return Err(Error::Rejected("that topic does not exist".into()));
            }
        }

        let mut stmt = self.conn.prepare(
            "SELECT topic_id, key, content FROM live_items
             WHERE kind IN ('note', 'card', 'multiple_choice', 'challenge') ORDER BY id",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, Option<String>>(1)?,
                r.get::<_, String>(2)?,
            ))
        })?;
        let mut hits = Vec::new();
        let mut truncated = false;
        for row in rows {
            let (topic, _key, content) = row?;
            let Ok(item) = serde_json::from_str::<Item>(&content) else {
                continue;
            };
            let Some((kind, key, texts)) = fields(&item) else {
                continue;
            };
            let Some(path) = path_of(topic) else {
                continue;
            };
            if let Some(wanted) = &wanted {
                let folded: Vec<String> = path.iter().map(|n| fold(n)).collect();
                if !folded.starts_with(wanted) {
                    continue;
                }
            }
            let folded: Vec<String> = texts.iter().map(|t| fold(t)).collect();
            if !terms
                .iter()
                .all(|term| folded.iter().any(|t| t.contains(term)))
            {
                continue;
            }
            if hits.len() == limit {
                truncated = true;
                break;
            }
            let first = &terms[0];
            let field = folded
                .iter()
                .position(|t| t.contains(first))
                .map_or(&texts[0], |i| &texts[i]);
            let topic: Vec<String> = path.iter().map(|n| clean(n, MAX_LABEL)).collect();
            let key_clean = key.map(|k| clean(k, MAX_LABEL));
            let altered = topic.iter().zip(path.iter()).any(|(c, n)| c != n.as_str())
                || key_clean.as_deref() != key;
            hits.push(Hit {
                topic,
                kind,
                key: key_clean,
                snippet: snippet(field, first),
                altered,
            });
        }
        Ok(Found { hits, truncated })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ImportOptions;

    fn create() -> ImportOptions {
        ImportOptions {
            create_topics: true,
            update_existing: false,
        }
    }

    #[test]
    fn clean_removes_hidden_characters_and_cuts_on_characters() {
        assert_eq!(clean("a\u{202E}b\u{200B}c\n\n d\te", 50), "abc d e");
        assert_eq!(clean("  hi  ", 50), "hi");
        assert_eq!(clean("ação", 3), "açã…");
        assert_eq!(clean("abc", 3), "abc");
        assert_eq!(clean("a b", 2), "a…");
    }

    #[test]
    fn a_loop_of_parent_topics_ends_the_walk_instead_of_growing_forever() {
        let mut db = Db::in_memory().unwrap();
        db.import(
            r#"{"version":1,"topic":["A"],"items":[{"type":"card","front":"needle","back":"b"}]}"#,
            "t",
            create(),
            1,
        )
        .unwrap();
        db.import(
            r#"{"version":1,"topic":["A","B"],"items":[{"type":"card","front":"needle two","back":"b"}]}"#,
            "t",
            create(),
            1,
        )
        .unwrap();
        // Crafted file: A's parent is B, and B's parent is A.
        db.conn
            .execute_batch(
                "PRAGMA foreign_keys = OFF; UPDATE topics SET parent_id = 2 WHERE id = 1;",
            )
            .unwrap();
        let found = db.search_items("needle", None, 5).unwrap();
        assert!(
            found.hits.is_empty(),
            "items in a looped topic have no path"
        );
        assert!(
            db.search_items("needle", Some(&["A".to_string()]), 5)
                .is_err()
        );
    }

    #[test]
    fn clean_removes_tag_characters_and_selectors() {
        assert_eq!(clean("a\u{E0041}\u{FE0F}\u{061C}b", 10), "ab");
    }

    #[test]
    fn topic_paths_nest_with_counts_and_respect_depth() {
        let mut db = Db::in_memory().unwrap();
        let json = |topic: &str, front: &str| {
            format!(
                r#"{{"version":1,"topic":{topic},"items":[{{"type":"card","front":"{front}","back":"b"}}]}}"#
            )
        };
        db.import(&json(r#"["Math","Calculus"]"#, "f1"), "t", create(), 1)
            .unwrap();
        db.import(
            &json(r#"["Math","Algebra","Groups"]"#, "f2"),
            "t",
            create(),
            1,
        )
        .unwrap();
        let all = db.topic_paths(16).unwrap();
        assert!(!all.truncated);
        let paths: Vec<_> = all.topics.iter().map(|t| t.path.join("/")).collect();
        assert_eq!(
            paths,
            [
                "Math",
                "Math/Calculus",
                "Math/Algebra",
                "Math/Algebra/Groups"
            ]
        );
        assert_eq!(all.topics[0].cards, 2);
        let shallow = db.topic_paths(1).unwrap();
        assert!(shallow.truncated);
        assert_eq!(shallow.topics.len(), 1);
    }

    #[test]
    fn topic_paths_stop_at_the_cap_and_say_so() {
        let mut db = Db::in_memory().unwrap();
        for n in 0..(MAX_TOPICS + 5) {
            db.create_topic(None, &format!("T{n:04}")).unwrap();
        }
        let found = db.topic_paths(16).unwrap();
        assert_eq!(found.topics.len(), MAX_TOPICS);
        assert!(found.truncated);
    }

    #[test]
    fn search_finds_text_not_field_names_and_says_when_it_cut() {
        let mut db = Db::in_memory().unwrap();
        let cards: Vec<String> = (0..25)
            .map(|n| {
                format!(
                    r#"{{"type":"card","key":"k{n}","front":"Borrow {n}","back":"Rust checker"}}"#
                )
            })
            .collect();
        let json = format!(
            r#"{{"version":1,"topic":["Rust","Ownership"],"items":[{},{{"type":"note","title":"Notes","body":"ordinary"}},{{"type":"multiple_choice","prompt":"Pick","options":[{{"text":"yes","correct":true}},{{"text":"no","correct":false,"explanation":"x"}}]}}]}}"#,
            cards.join(",")
        );
        db.import(&json, "t", create(), 1).unwrap();
        db.import(
            r#"{"version":1,"topic":["Other"],"items":[{"type":"card","front":"borrow elsewhere","back":"b"}]}"#,
            "t",
            create(),
            1,
        )
        .unwrap();
        let found = db.search_items("BORROW", None, 10).unwrap();
        assert_eq!(found.hits.len(), 10);
        assert!(found.truncated);
        assert_eq!(found.hits[0].kind, "card");
        assert_eq!(found.hits[0].key.as_deref(), Some("k0"));
        assert_eq!(found.hits[0].topic, ["Rust", "Ownership"]);
        let scoped = db
            .search_items("borrow", Some(&["rust".to_string()]), 20)
            .unwrap();
        assert_eq!(scoped.hits.len(), 20);
        assert!(scoped.truncated);
        let all = db.search_items("borrow", None, 99).unwrap();
        assert_eq!(all.hits.len(), 20, "the limit is capped");
        // Words of the text only, never the names of fields, and every word must match.
        assert!(db.search_items("correct", None, 5).unwrap().hits.is_empty());
        assert!(db.search_items("front", None, 5).unwrap().hits.is_empty());
        assert_eq!(
            db.search_items("rust checker", None, 5).unwrap().hits.len(),
            5
        );
        assert_eq!(
            db.search_items("yes", None, 5).unwrap().hits[0].kind,
            "multiple_choice"
        );
        assert!(
            db.search_items("x", Some(&["Nope".to_string()]), 5)
                .is_err()
        );
    }

    #[test]
    fn search_treats_wildcards_and_quotes_as_plain_text_and_bounds_the_query() {
        let mut db = Db::in_memory().unwrap();
        db.import(
            r#"{"version":1,"topic":["T"],"items":[{"type":"card","front":"100% of it's; fine_","back":"b"}]}"#,
            "t",
            create(),
            1,
        )
        .unwrap();
        for query in ["100%", "it's;", "fine_", "'; DROP TABLE items; --"] {
            let found = db.search_items(query, None, 5).unwrap();
            assert_eq!(
                found.hits.len(),
                usize::from(query != "'; DROP TABLE items; --"),
                "{query}"
            );
        }
        assert!(db.search_items("a_", None, 5).unwrap().hits.is_empty());
        assert!(db.search_items("", None, 5).is_err());
        assert!(
            db.search_items(&"a".repeat(MAX_QUERY + 1), None, 5)
                .is_err()
        );
        assert!(db.search_items(&"a".repeat(MAX_QUERY), None, 5).is_ok());
        assert!(db.search_items("a\u{0}b", None, 5).is_err());
        assert!(db.search_items("a\u{7}b", None, 5).is_err());
    }

    #[test]
    fn a_snippet_is_short_clean_and_around_the_match() {
        let mut db = Db::in_memory().unwrap();
        let body = format!(
            "{} needle\u{202E} here {}",
            "x".repeat(500),
            "y".repeat(500)
        );
        let json = serde_json::json!({"version":1,"topic":["T"],"items":[{"type":"note","title":"t","body":body}]});
        db.import(&json.to_string(), "t", create(), 1).unwrap();
        let hit = &db.search_items("needle", None, 5).unwrap().hits[0];
        assert!(hit.snippet.contains("needle here"), "{}", hit.snippet);
        assert!(hit.snippet.chars().count() <= MAX_SNIPPET + 2);
        assert!(!hit.snippet.contains('\u{202E}'));
        assert!(hit.snippet.starts_with('…'));
    }

    #[test]
    fn search_reads_a_challenge_by_title_and_prompt_and_never_its_code_or_tests() {
        let mut db = Db::in_memory().unwrap();
        db.import(
            r#"{"version":1,"topic":["T"],"items":[{"type":"challenge","key":"k","title":"Zebra","difficulty":"easy",
              "prompt":"Count stripes.","function":"startername","starter":{"lua":"function startername(n)\n-- startercomment\nend\n"},
              "tests":[{"args":["visiblearg"],"expected":"visibleexpected"},{"args":["hiddenarg"],"expected":"hiddenexpected","hidden":true}]}]}"#,
            "t",
            create(),
            1,
        )
        .unwrap();
        for query in ["zebra", "stripes"] {
            let hit = &db.search_items(query, None, 5).unwrap().hits[0];
            assert_eq!((hit.kind, hit.key.as_deref()), ("challenge", Some("k")));
        }
        for unread in [
            "startername",
            "startercomment",
            "visiblearg",
            "visibleexpected",
            "hiddenarg",
            "hiddenexpected",
        ] {
            assert!(
                db.search_items(unread, None, 5).unwrap().hits.is_empty(),
                "{unread}"
            );
        }
    }

    #[test]
    fn search_reads_a_note_without_its_highlights() {
        let mut db = Db::in_memory().unwrap();
        db.import(
            r#"{"version":1,"topic":["T"],"items":[{"type":"note","title":"Tea","body":"A ==cup=={blue id=m7g2abcd} of tea, x == y."}]}"#,
            "t",
            create(),
            1,
        )
        .unwrap();
        for hidden in ["blue", "m7g2abcd", "id=", "=={"] {
            assert!(
                db.search_items(hidden, None, 5).unwrap().hits.is_empty(),
                "{hidden}"
            );
        }
        let hit = &db.search_items("cup of", None, 5).unwrap().hits[0];
        assert_eq!(hit.snippet, "A cup of tea, x == y.");
        // Equals signs that are not a highlight are still text.
        assert_eq!(db.search_items("x == y", None, 5).unwrap().hits.len(), 1);
    }
}
