//! The app itself: its version and its links.

use std::collections::BTreeMap;

use crate::links::Link;
use crate::{Failure, Reply};

/// The version this build shows: `M.m.p`, plus `+<commit>` for builds that are not a release.
#[tauri::command]
pub fn app_version() -> &'static str {
    env!("ATLAS_BUILD_VERSION")
}

/// Opens one of the app's own links in the system browser, on the user's click.
#[tauri::command(async)]
pub fn open_link(link: Link) -> Reply<()> {
    open::that_detached(link.url()).map_err(|_| Failure {
        message: "Could not open the browser. Copy the address instead.".into(),
        details: Vec::new(),
        code: "browser",
        params: BTreeMap::new(),
    })
}
