//! Atlas Learn core: import contract, storage, scheduling and exams.

pub mod challenges;
pub mod db;
pub mod drawing;
pub mod exam;
pub mod format;
pub mod notes;
pub mod profiles;
pub mod seed;
pub mod study;
pub mod topics;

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
}

impl Error {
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
