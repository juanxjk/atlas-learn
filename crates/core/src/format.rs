//! Import format v1: the contract every upload must follow.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use unicode_normalization::UnicodeNormalization;

// Provisional limits: the design has not fixed these values yet.
pub const MAX_TEXT: usize = 20_000;
pub const MAX_ITEMS: usize = 500;
pub const MAX_DEPTH: usize = 16;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Payload {
    pub version: u32,
    pub topic: Vec<String>,
    pub items: Vec<Item>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Item {
    Note {
        #[serde(skip_serializing_if = "Option::is_none")]
        key: Option<String>,
        #[serde(default)]
        tags: Vec<String>,
        title: String,
        body: String,
    },
    Card {
        #[serde(skip_serializing_if = "Option::is_none")]
        key: Option<String>,
        #[serde(default)]
        tags: Vec<String>,
        front: String,
        back: String,
    },
    MultipleChoice {
        #[serde(skip_serializing_if = "Option::is_none")]
        key: Option<String>,
        #[serde(default)]
        tags: Vec<String>,
        prompt: String,
        options: Vec<Choice>,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Choice {
    pub text: String,
    pub correct: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub explanation: Option<String>,
}

impl Item {
    pub fn kind(&self) -> &'static str {
        match self {
            Item::Note { .. } => "note",
            Item::Card { .. } => "card",
            Item::MultipleChoice { .. } => "multiple_choice",
        }
    }

    pub fn key(&self) -> Option<&str> {
        match self {
            Item::Note { key, .. } | Item::Card { key, .. } | Item::MultipleChoice { key, .. } => {
                key.as_deref()
            }
        }
    }
}

/// Parses and validates a payload, reporting every problem found.
pub fn parse(json: &str) -> crate::Result<Payload> {
    let mut payload: Payload =
        serde_json::from_str(json).map_err(|e| crate::Error::Invalid(vec![e.to_string()]))?;
    let mut check = Check::default();

    if payload.version != 1 {
        check.fail("version", "only version 1 is supported");
    }
    if payload.topic.is_empty() || payload.topic.len() > MAX_DEPTH {
        check.fail("topic", &format!("needs 1 to {MAX_DEPTH} names"));
    }
    for (i, name) in payload.topic.iter_mut().enumerate() {
        check.text(&format!("topic[{i}]"), name);
        *name = name.trim().to_string();
    }
    if payload.items.is_empty() || payload.items.len() > MAX_ITEMS {
        check.fail("items", &format!("needs 1 to {MAX_ITEMS} items"));
    }

    let mut keys = HashSet::new();
    for (i, item) in payload.items.iter_mut().enumerate() {
        let at = format!("items[{i}]");
        let (key, tags) = match item {
            Item::Note {
                key,
                tags,
                title,
                body,
            } => {
                check.text(&format!("{at}.title"), title);
                check.text(&format!("{at}.body"), body);
                (key, tags)
            }
            Item::Card {
                key,
                tags,
                front,
                back,
            } => {
                check.text(&format!("{at}.front"), front);
                check.text(&format!("{at}.back"), back);
                (key, tags)
            }
            Item::MultipleChoice {
                key,
                tags,
                prompt,
                options,
            } => {
                check.text(&format!("{at}.prompt"), prompt);
                if !(2..=6).contains(&options.len()) {
                    check.fail(&format!("{at}.options"), "needs 2 to 6 options");
                }
                if options.iter().filter(|o| o.correct).count() != 1 {
                    check.fail(&format!("{at}.options"), "needs exactly one correct option");
                }
                for (j, option) in options.iter_mut().enumerate() {
                    let at = format!("{at}.options[{j}]");
                    check.text(&format!("{at}.text"), &mut option.text);
                    match &mut option.explanation {
                        Some(text) => check.text(&format!("{at}.explanation"), text),
                        None if !option.correct => {
                            check.fail(&at, "a wrong option needs an explanation")
                        }
                        None => {}
                    }
                }
                (key, tags)
            }
        };
        for (j, tag) in tags.iter_mut().enumerate() {
            check.text(&format!("{at}.tags[{j}]"), tag);
        }
        if let Some(key) = key {
            check.text(&format!("{at}.key"), key);
            if !keys.insert(key.clone()) {
                check.fail(
                    &format!("{at}.key"),
                    "repeats a key used earlier in this file",
                );
            }
        }
    }

    if check.errors.is_empty() {
        Ok(payload)
    } else {
        Err(crate::Error::Invalid(check.errors))
    }
}

/// A topic name under the same rules as in an import.
pub fn topic_name(name: &str) -> crate::Result<String> {
    let mut check = Check::default();
    let mut value = name.to_string();
    check.text("name", &mut value);
    if check.errors.is_empty() {
        Ok(value.trim().to_string())
    } else {
        Err(crate::Error::Invalid(check.errors))
    }
}

#[derive(Default)]
struct Check {
    errors: Vec<String>,
}

impl Check {
    fn fail(&mut self, at: &str, why: &str) {
        self.errors.push(format!("{at}: {why}"));
    }

    /// Normalizes to NFC and rejects empty, oversized or control-character text.
    fn text(&mut self, at: &str, value: &mut String) {
        *value = value.nfc().collect();
        if value.trim().is_empty() {
            self.fail(at, "must not be empty");
        }
        if value.chars().count() > MAX_TEXT {
            self.fail(at, "is too long");
        }
        if value
            .chars()
            .any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t'))
        {
            self.fail(
                at,
                "contains a control character (double each backslash in formulas)",
            );
        }
    }
}
