//! Studies shared through public GitHub repositories: the link, the download and the zip.
//!
//! This crate holds all the network and zip code of the feature. `atlas-core` has none, so the
//! MCP server, which links `core`, still has no network code.

// Not for tests: shipped code handles an error or says why it cannot happen, and every `unsafe` says why it is safe.
#![cfg_attr(
    not(test),
    warn(clippy::unwrap_used, clippy::undocumented_unsafe_blocks)
)]

pub mod archive;
pub mod download;
pub mod fetch;
pub mod folder;
mod http;
pub mod link;
pub mod study;

pub use archive::{ArchiveError, Manifest, Study, StudyFile, read_study};
pub use download::{
    DownloadError, MAX_DOWNLOAD_BYTES, Response, Transport, TransportError, download,
};
pub use fetch::{FetchError, Fetched, fetch, new_token};
pub use folder::{ExportError, Written, write_study};
pub use http::Https;
pub use link::{LinkError, Repo};
pub use study::{SOURCE, Summary, check, import};
