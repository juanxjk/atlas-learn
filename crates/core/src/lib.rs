//! Atlas Learn core: import contract, storage, scheduling and exams.

// Not for tests: shipped code handles an error or says why it cannot happen, and every `unsafe` says why it is safe.
#![cfg_attr(
    not(test),
    warn(clippy::unwrap_used, clippy::undocumented_unsafe_blocks)
)]

pub mod agent;
pub mod app_db;
pub mod backup;
pub mod challenges;
pub mod db;
pub mod drawing;
pub mod exam;
pub mod export;
pub mod folders;
pub mod format;
pub mod highlight_cards;
pub mod highlight_notes;
pub mod highlights;
pub mod import_check;
pub mod learned;
pub mod location;
pub mod notes;
pub mod profile_folder;
pub mod profiles;
pub mod prompt;
pub mod restore;
mod schema_check;
pub mod seed;
pub mod study;
pub mod topics;
pub mod trash;
pub mod undo;
pub mod video_notes;

pub use db::{Db, ImportOptions, ImportReport};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("the content does not follow the import format")]
    Invalid(Vec<String>),
    #[error("topic does not exist: {path}")]
    MissingTopic { path: String, similar: Vec<String> },
    #[error("these keys already exist with different content")]
    ExistingKeys(Vec<String>),
    #[error("{0}")]
    Rejected(String),
    #[error("file error: {0}")]
    Io(#[from] std::io::Error),
    #[error("database error: {0}")]
    Sql(#[from] rusqlite::Error),
    #[error("stored data is unreadable: {0}")]
    Json(#[from] serde_json::Error),
    #[error("scheduling error: {0}")]
    Scheduling(String),
    #[error("the text is not valid JSON (line {line}, column {column})")]
    NotJson {
        line: usize,
        column: usize,
        copied_from_chat: bool,
    },
    #[error("the prompt option \"{0}\" is not valid")]
    PromptOption(&'static str),
    #[error("the data changed since it was checked, so nothing was imported")]
    Changed,
    #[error("this item is in the Trash")]
    Trashed,
    /// An import written for a later format version, or a mistake of whoever wrote it.
    #[error(
        "this content uses format version {0}, which needs a newer version of the app; update the app, or ask your AI for version 1"
    )]
    NewerFormat(u64),
}

impl Error {
    /// A stable name for the kind of error, so the interface can show it in its own language.
    /// The English message stays as a fallback for any code the interface does not know.
    pub fn code(&self) -> &'static str {
        match self {
            Error::Invalid(_) => "invalid_format",
            Error::MissingTopic { .. } => "missing_topic",
            Error::ExistingKeys(_) => "existing_keys",
            Error::Rejected(_) => "rejected",
            Error::Io(_) => "file",
            Error::Sql(_) => "database",
            Error::Json(_) => "unreadable_data",
            Error::Scheduling(_) => "scheduling",
            Error::PromptOption(_) => "prompt_option",
            Error::Changed => "changed_since_check",
            Error::Trashed => "in_trash",
            Error::NewerFormat(_) => "newer_format",
            Error::NotJson {
                copied_from_chat: true,
                ..
            } => "not_json_chat",
            Error::NotJson { .. } => "not_json",
        }
    }

    /// The values a translated message puts into its text. Technical details stay as the core wrote them.
    pub fn params(&self) -> Vec<(&'static str, String)> {
        match self {
            Error::MissingTopic { path, .. } => vec![("path", path.clone())],
            Error::Io(e) => vec![("detail", e.to_string())],
            Error::Sql(e) => vec![("detail", e.to_string())],
            Error::Json(e) => vec![("detail", e.to_string())],
            Error::Scheduling(detail) => vec![("detail", detail.clone())],
            Error::PromptOption(field) => vec![("field", (*field).to_string())],
            Error::NewerFormat(version) => vec![("version", version.to_string())],
            Error::NotJson { line, column, .. } => {
                vec![("line", line.to_string()), ("column", column.to_string())]
            }
            Error::Invalid(_)
            | Error::ExistingKeys(_)
            | Error::Rejected(_)
            | Error::Changed
            | Error::Trashed => Vec::new(),
        }
    }

    /// Lines that explain the error, for display under the message.
    pub fn details(&self) -> Vec<String> {
        match self {
            Error::Invalid(list) | Error::ExistingKeys(list) => list.clone(),
            Error::MissingTopic { similar, .. } => similar.clone(),
            _ => Vec::new(),
        }
    }
}

pub type Result<T> = std::result::Result<T, Error>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn error_code_is_stable_and_unique_for_every_variant() {
        let errors = [
            Error::Invalid(vec![]),
            Error::MissingTopic {
                path: "a/b".into(),
                similar: vec![],
            },
            Error::ExistingKeys(vec![]),
            Error::Rejected("x".into()),
            Error::Io(std::io::Error::other("x")),
            Error::Sql(rusqlite::Error::InvalidQuery),
            Error::Json(serde_json::from_str::<u8>("x").unwrap_err()),
            Error::Scheduling("x".into()),
            Error::PromptOption("language"),
            Error::Changed,
            Error::Trashed,
            Error::NewerFormat(2),
            Error::NotJson {
                line: 1,
                column: 1,
                copied_from_chat: false,
            },
            Error::NotJson {
                line: 1,
                column: 1,
                copied_from_chat: true,
            },
        ];
        let codes: Vec<_> = errors.iter().map(Error::code).collect();
        let mut unique = codes.clone();
        unique.sort_unstable();
        unique.dedup();
        assert_eq!(
            unique.len(),
            codes.len(),
            "two errors share a code: {codes:?}"
        );
        assert!(
            codes
                .iter()
                .all(|c| c.chars().all(|ch| ch.is_ascii_lowercase() || ch == '_'))
        );
    }

    #[test]
    fn error_code_params_carry_what_the_message_needs() {
        let missing = Error::MissingTopic {
            path: "math/algebra".into(),
            similar: vec![],
        };
        assert_eq!(missing.params(), vec![("path", "math/algebra".to_string())]);
        assert!(Error::Invalid(vec![]).params().is_empty());
    }
}
