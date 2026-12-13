//! Studies shared through public GitHub repositories: the link, the download and the zip.
//!
//! This crate holds all the network and zip code of the feature. `atlas-core` has none, so the
//! MCP server, which links `core`, still has no network code.

pub mod link;

pub use link::{LinkError, Repo};
