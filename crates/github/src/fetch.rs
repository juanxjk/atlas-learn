//! From a pasted link to a study: parse the link, download the zip, read the study.

use crate::archive::{ArchiveError, Study, read_study};
use crate::download::{DownloadError, Transport, download};
use crate::link::{LinkError, Repo};

/// Why a link did not become a study. `code` and `params` are for the interface to translate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FetchError {
    Link(LinkError),
    Download(DownloadError),
    Archive(ArchiveError),
}

impl FetchError {
    pub fn code(&self) -> &'static str {
        match self {
            FetchError::Link(e) => e.code(),
            FetchError::Download(e) => e.code(),
            FetchError::Archive(e) => e.code(),
        }
    }

    pub fn params(&self) -> Vec<(&'static str, String)> {
        match self {
            FetchError::Archive(e) => e.params(),
            _ => Vec::new(),
        }
    }
}

impl std::fmt::Display for FetchError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FetchError::Link(e) => e.fmt(f),
            FetchError::Download(e) => e.fmt(f),
            FetchError::Archive(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for FetchError {}

impl From<LinkError> for FetchError {
    fn from(e: LinkError) -> Self {
        FetchError::Link(e)
    }
}

impl From<DownloadError> for FetchError {
    fn from(e: DownloadError) -> Self {
        FetchError::Download(e)
    }
}

impl From<ArchiveError> for FetchError {
    fn from(e: ArchiveError) -> Self {
        FetchError::Archive(e)
    }
}

/// A study, and the repository it came from (as `owner/repo`, rebuilt from the checked link).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fetched {
    pub repo: String,
    pub study: Study,
}

/// The whole path from a link to a study. Nothing is saved.
pub fn fetch(transport: &dyn Transport, link: &str) -> Result<Fetched, FetchError> {
    let repo = Repo::parse(link)?;
    let zip = download(transport, &repo)?;
    Ok(Fetched {
        repo: repo.display(),
        study: read_study(&zip)?,
    })
}

/// A random name for a preview, so the import names the study the user saw and nothing else.
pub fn new_token() -> String {
    format!("{:032x}", rand::random::<u128>())
}
