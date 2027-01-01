//! Downloading the zip of a repository.
//!
//! One GET to one fixed address, over HTTPS, following no redirect, with a hard cap on the bytes
//! read. Nothing about the user goes with it. Text from the server or from the libraries is never
//! kept: every failure is one of a few fixed kinds.

use crate::Repo;

/// Bytes of the zip. GitHub sends no length for these downloads, so the cap is enforced while reading.
pub const MAX_DOWNLOAD_BYTES: usize = 20_000_000;

/// What the transport got back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Response {
    pub status: u16,
    pub content_type: Option<String>,
    pub body: Vec<u8>,
}

/// Why a request failed, without the text of the library that failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransportError {
    /// No connection, or the host was not found.
    Offline,
    Timeout,
    /// The connection was not secure, or the address was not the fixed one.
    Insecure,
    /// The body went over the cap.
    TooLarge,
    Other,
}

/// Fetches an address. The real one is [`crate::Https`]; tests use fakes.
pub trait Transport {
    fn get(&self, url: &str) -> Result<Response, TransportError>;
}

/// Why a download failed. `code` is a stable name for the interface to translate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DownloadError {
    Offline,
    Timeout,
    Insecure,
    TooLarge,
    NotFound,
    RateLimited,
    Unavailable,
}

impl DownloadError {
    pub fn code(self) -> &'static str {
        match self {
            DownloadError::Offline => "download_offline",
            DownloadError::Timeout => "download_timeout",
            DownloadError::Insecure => "download_insecure",
            DownloadError::TooLarge => "download_too_large",
            DownloadError::NotFound => "download_not_found",
            DownloadError::RateLimited => "download_rate_limited",
            DownloadError::Unavailable => "download_unavailable",
        }
    }
}

impl std::fmt::Display for DownloadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            DownloadError::Offline => "could not reach GitHub",
            DownloadError::Timeout => "GitHub took too long to answer",
            DownloadError::Insecure => "the connection to GitHub was not secure",
            DownloadError::TooLarge => "the repository is too big to download",
            DownloadError::NotFound => "the repository, branch or tag was not found",
            DownloadError::RateLimited => "GitHub is limiting requests; try again later",
            DownloadError::Unavailable => "GitHub could not provide the repository",
        })
    }
}

impl std::error::Error for DownloadError {}

impl From<TransportError> for DownloadError {
    fn from(error: TransportError) -> Self {
        match error {
            TransportError::Offline => DownloadError::Offline,
            TransportError::Timeout => DownloadError::Timeout,
            TransportError::Insecure => DownloadError::Insecure,
            TransportError::TooLarge => DownloadError::TooLarge,
            TransportError::Other => DownloadError::Unavailable,
        }
    }
}

/// Downloads the zip of a repository. Only a 200 with a zip is accepted, and the body of any other
/// answer is dropped unread.
pub fn download(transport: &dyn Transport, repo: &Repo) -> Result<Vec<u8>, DownloadError> {
    let response = transport.get(&repo.archive_url())?;
    match response.status {
        200 => {}
        404 => return Err(DownloadError::NotFound),
        403 | 429 => return Err(DownloadError::RateLimited),
        _ => return Err(DownloadError::Unavailable),
    }
    let is_zip = response
        .content_type
        .as_deref()
        .is_some_and(|t| t.trim().to_ascii_lowercase().starts_with("application/zip"));
    if !is_zip || response.body.len() > MAX_DOWNLOAD_BYTES {
        return Err(DownloadError::Unavailable);
    }
    Ok(response.body)
}
