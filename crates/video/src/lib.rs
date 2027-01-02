//! Video notes: the rules for a YouTube link, the one-time fetch of a video's title and captions, and the
//! previews shown before a video plays.
//!
//! This crate holds all the network code of the feature. `atlas-core` has none, so the MCP server,
//! which links `core`, still has none. Captions are fetched for YouTube only; previews also cover
//! Vimeo, Dailymotion and Rumble. Every address that is requested is built from a checked video id or taken from an
//! answer, and passes the allow-list in `http.rs`; the text of an error is never kept, so every failure is one of a few
//! fixed kinds.

// Not for tests: shipped code handles an error or says why it cannot happen, and every `unsafe` says why it is safe.
#![cfg_attr(
    not(test),
    warn(clippy::unwrap_used, clippy::undocumented_unsafe_blocks)
)]

pub mod fetch;
mod http;
pub mod link;
pub mod preview;
pub mod transport;

pub use fetch::{FetchError, fetch_with_title};
pub use http::Https;
pub use link::{LinkError, parse_link};
pub use preview::{Preview, Site, fetch_preview, watch_url};
pub use transport::{MAX_BODY_BYTES, Response, Transport, TransportError};
