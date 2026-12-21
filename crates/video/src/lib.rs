//! Video notes: the link a person pastes and the one-time fetch of a video's title and captions.
//!
//! This crate holds all the network code of the feature. `atlas-core` has none, so the MCP server,
//! which links `core`, still has none. Only YouTube is understood. Every address that is requested
//! is built from a checked 11-character video id and always names a fixed host; text from the
//! server or from the libraries is never kept, so every failure is one of a few fixed kinds.

pub mod fetch;
pub mod find;
mod http;
pub mod link;
pub mod transport;

pub use fetch::{FetchError, fetch, fetch_with_title};
pub use find::find_links;
pub use http::Https;
pub use link::{LinkError, parse_link};
pub use transport::{MAX_BODY_BYTES, Response, Transport, TransportError};
