//! Videos in notes. The work is in `video.rs` beside `main.rs`.

use std::collections::BTreeMap;

use atlas_core::video_notes::VideoNote;
use tauri::{AppHandle, Manager};

use crate::{App, Failure, Reply, fail, video};

/// The transcript of a video in a note: the one kept, or else the one YouTube has, which is then kept. Only the video
/// id is sent, and only when none is kept.
#[tauri::command]
pub async fn video_transcript(
    app: AppHandle,
    profile: String,
    item_id: i64,
    video_id: String,
    lang: Option<String>,
) -> Reply<VideoNote> {
    // The network waits for up to a minute a time: it never holds a worker of the async runtime.
    tauri::async_runtime::spawn_blocking(move || {
        video::transcript(
            &app.state::<App>(),
            &app.state::<video::Fetching>(),
            &profile,
            item_id,
            &video_id,
            lang.as_deref(),
        )
    })
    .await
    .unwrap_or_else(|_| Err(fail("rejected", "the transcript did not finish")))
}

/// The title and picture of a video, to show before it plays. Only the video id (and an unlisted Vimeo
/// video's hash) is sent.
#[tauri::command]
pub async fn video_preview(
    site: String,
    video_id: String,
    hash: Option<String>,
) -> Reply<video::VideoPreview> {
    tauri::async_runtime::spawn_blocking(move || video::preview(&site, &video_id, hash.as_deref()))
        .await
        .unwrap_or_else(|_| Err(fail("rejected", "the preview did not finish")))
}

/// Opens the page of a video whose player cannot be shown in a note (Dailymotion) in the system browser, on the user's
/// click. The window sends a site and an id; the address is built here from the checked id.
#[tauri::command(async)]
pub fn open_video(site: String, video_id: String) -> Reply<()> {
    let url = atlas_video::Site::parse(&site)
        .and_then(|site| atlas_video::watch_url(site, &video_id))
        .ok_or_else(|| fail("rejected", "that video cannot be opened"))?;
    open::that_detached(url).map_err(|_| Failure {
        message: "Could not open the browser. Copy the address instead.".into(),
        details: Vec::new(),
        code: "browser",
        params: BTreeMap::new(),
    })
}
