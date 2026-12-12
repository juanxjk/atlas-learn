//! What an AI agent may read: the topic paths and short snippets of stored text.
//!
//! Stored text may come from anywhere, so everything returned here is cut to a small size, with
//! control, line-ordering and zero-width characters removed (an agent reads these as data).

use crate::Db;
use crate::Result;
use crate::study::Topic;

/// Topics returned by [`Db::topic_paths`] at most.
pub const MAX_TOPICS: usize = 500;
/// Characters of a topic name or key returned to an agent.
pub const MAX_LABEL: usize = 200;

/// A topic as an agent sees it: its path and how much it holds, with sub-topics included.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TopicPath {
    pub path: Vec<String>,
    pub notes: i64,
    pub cards: i64,
    pub questions: i64,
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
            | '\u{00AD}'
    )
}

fn flatten(
    topics: &[Topic],
    prefix: &mut Vec<String>,
    max_depth: usize,
    out: &mut Vec<TopicPath>,
    truncated: &mut bool,
) {
    for topic in topics {
        if out.len() >= MAX_TOPICS {
            *truncated = true;
            return;
        }
        prefix.push(clean(&topic.name, MAX_LABEL));
        out.push(TopicPath {
            path: prefix.clone(),
            notes: topic.notes,
            cards: topic.cards,
            questions: topic.questions,
        });
        if prefix.len() < max_depth {
            flatten(&topic.children, prefix, max_depth, out, truncated);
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
        );
        Ok(TopicPaths { topics, truncated })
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
                "Math/Algebra",
                "Math/Algebra/Groups",
                "Math/Calculus"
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
}
