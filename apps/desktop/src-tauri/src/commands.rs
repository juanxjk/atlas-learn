//! The commands the interface can call, by area. Each opens the session and hands the work to `core` or a helper.
//! `backup.rs`, beside `main.rs`, holds its own.

pub mod agents;
pub mod app;
pub mod challenges;
pub mod code;
pub mod drawings;
pub mod github;
pub mod highlights;
pub mod import;
pub mod items;
pub mod profiles;
pub mod study;
pub mod topics;
pub mod trash;
pub mod video;
