//! What a video in a note asks of its site: the transcript, when the person presses Transcript, and the preview
//! (title and picture), which the interface asks for by itself unless previews are off. Neither request is made
//! while the database or the session is locked: a transcript is fetched first and written after, one at a time.

use std::collections::BTreeMap;
use std::sync::Mutex;

use atlas_core::Error;
use atlas_core::video_notes::{VideoNote, is_lang, is_video_id};
use atlas_video::{FetchError, Https, LinkError, Site, fetch_preview, fetch_with_title};
use serde::Serialize;

use crate::{App, Failure, Reply, fail};

fn coded(code: &'static str, message: String) -> Failure {
    Failure {
        message,
        details: Vec::new(),
        code,
        params: BTreeMap::new(),
    }
}

impl From<LinkError> for Failure {
    fn from(e: LinkError) -> Self {
        coded(e.code(), e.to_string())
    }
}

impl From<FetchError> for Failure {
    fn from(e: FetchError) -> Self {
        coded(e.code(), e.to_string())
    }
}

/// Whether a fetch is running. Separate from the database lock, which is never held during one.
#[derive(Default)]
pub struct Fetching(Mutex<bool>);

/// Held while a fetch runs; dropping it lets the next one start.
struct Flight<'a>(&'a Fetching);

impl Fetching {
    fn start(&self) -> Reply<Flight<'_>> {
        let mut running = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if *running {
            return Err(fail(
                "video_busy",
                "another video is being fetched; wait for it to finish",
            ));
        }
        *running = true;
        Ok(Flight(self))
    }
}

impl Drop for Flight<'_> {
    fn drop(&mut self) {
        *self.0.0.lock().unwrap_or_else(|e| e.into_inner()) = false;
    }
}

/// The transcript of `video_id` in a note: the one kept, or else the one YouTube has, which is then kept. Only the video id
/// is sent, and only when none is kept. A video with no captions says so and keeps nothing.
pub fn transcript(
    app: &App,
    flight: &Fetching,
    profile: &str,
    item_id: i64,
    video_id: &str,
    lang: Option<&str>,
) -> Reply<VideoNote> {
    if !is_video_id(video_id) {
        return Err(Error::Rejected("that is not a YouTube video id".into()).into());
    }
    if let Some(kept) = app.with(profile, |db| db.video_of(item_id, video_id))? {
        return Ok(kept);
    }
    let fetched = {
        let _running = flight.start()?;
        let lang = lang.filter(|l| !l.is_empty() && is_lang(l));
        fetch_with_title(&Https::new(), video_id, lang)
    };
    let video = fetched?.1?;
    app.with(profile, |db| {
        db.set_video(item_id, &video)?;
        db.video_of(item_id, video_id)?
            .ok_or_else(|| Error::Rejected("this note has no video".into()))
    })
}

/// What a video shows before it plays.
#[derive(Serialize)]
pub struct VideoPreview {
    title: String,
    /// `data:image/jpeg;base64,…`, or nothing when there is no usable picture.
    thumbnail: Option<String>,
    /// For Rumble: the id of the video's player.
    embed: Option<String>,
}

/// The title and picture of a video, from its site (`site` is a name that `Site::parse` reads); nothing is
/// stored. Only the video id (and an unlisted Vimeo video's hash) is sent. The interface asks for this by itself when
/// the person has not turned previews off in Settings.
pub fn preview(site: &str, video_id: &str, hash: Option<&str>) -> Reply<VideoPreview> {
    let Some(site) = Site::parse(site) else {
        return Err(Error::Rejected("that site is not supported".into()).into());
    };
    let found = fetch_preview(
        &Https::new(),
        site,
        video_id,
        hash.filter(|h| !h.is_empty()),
    )?;
    Ok(VideoPreview {
        title: found.title,
        thumbnail: found.thumbnail,
        embed: found.embed,
    })
}

#[cfg(test)]
#[path = "../tests/unit/video.rs"]
mod tests;
