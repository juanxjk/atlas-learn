//! Video notes that reach YouTube: adding one from a link, fetching its title and captions again, and
//! pasting a transcript. The network is used only by the two commands that fetch, only when the person
//! pressed a button for it, and never while the database or the session is locked: the fetch comes
//! first, the write after. One fetch runs at a time.

use std::collections::BTreeMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use atlas_core::Error;
use atlas_core::video_notes::{VideoInput, is_lang, transcript_from_paste};
use atlas_video::{FetchError, Https, LinkError, fetch, fetch_with_title, parse_link};
use serde::Serialize;

use crate::{App, Failure, Reply, fail, now};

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

/// Whether a fetch is running, and whether the person gave up on adding the note it is for. Separate
/// from the database lock, which is never held during a fetch.
#[derive(Default)]
pub struct Fetching {
    running: Mutex<bool>,
    cancelled: AtomicBool,
}

/// Held while a fetch runs; dropping it lets the next one start.
struct Flight<'a>(&'a Fetching);

impl Fetching {
    fn start(&self) -> Reply<Flight<'_>> {
        let mut running = self.running.lock().unwrap_or_else(|e| e.into_inner());
        if *running {
            return Err(fail(
                "video_busy",
                "another video is being fetched; wait for it to finish",
            ));
        }
        *running = true;
        self.cancelled.store(false, Ordering::SeqCst);
        Ok(Flight(self))
    }

    /// The person cancelled adding a note: what the fetch that is running brings is not written.
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
    }

    fn cancelled(&self) -> bool {
        self.cancelled.load(Ordering::SeqCst)
    }
}

impl Drop for Flight<'_> {
    fn drop(&mut self) {
        *self.0.running.lock().unwrap_or_else(|e| e.into_inner()) = false;
    }
}

/// Fetches under the single-flight guard, with no lock of the data held.
fn fetch_one(flight: &Fetching, video_id: &str, lang: Option<&str>) -> Reply<VideoInput> {
    let _running = flight.start()?;
    let lang = lang.filter(|l| !l.is_empty() && is_lang(l));
    Ok(fetch(&Https::new(), video_id, lang)?)
}

/// A video given to an existing note. `captions_error` is as for [`Added`].
#[derive(Debug, Serialize)]
pub struct Attached {
    pub captions_error: Option<&'static str>,
}

/// Gives a note that has no video the one of `link`, with the rules of [`add`]: everything is
/// checked before any request, the fetch holds no lock, nothing is written if the title cannot be
/// had, and only the captions failing still attaches the video. The note itself is not changed.
pub fn attach(
    app: &App,
    flight: &Fetching,
    profile: &str,
    item_id: i64,
    link: &str,
    fetch: bool,
    lang: Option<&str>,
) -> Reply<Attached> {
    let video_id = parse_link(link)?;
    app.with(profile, |db| db.can_attach_video(item_id))?;
    let (video, captions_error) = if fetch {
        let _running = flight.start()?;
        let lang = lang.filter(|l| !l.is_empty() && is_lang(l));
        let fetched = fetch_with_title(&Https::new(), &video_id, lang);
        new_video(video_id, fetched)?
    } else {
        (without_captions(video_id, String::new()), None)
    };
    // The note may have gone, or got a video, while the request ran: then nothing changes.
    app.with(profile, |db| db.attach_video(item_id, &video))?;
    Ok(Attached { captions_error })
}

/// What a new note's text starts with: the core refuses an empty one, and a time is in no language.
const FIRST_BODY: &str = "[0:00]";

/// A video note that was just added. `captions_error` is the code of why it has no transcript, when
/// the title was fetched and the captions were not.
#[derive(Debug, Serialize)]
pub struct Added {
    pub id: i64,
    pub captions_error: Option<&'static str>,
}

/// A video with no transcript, to paste one later.
fn without_captions(video_id: String, title: String) -> VideoInput {
    VideoInput {
        video_id,
        title,
        lang: String::new(),
        source: "pasted".into(),
        transcript: Vec::new(),
    }
}

/// What to store for a new note from what a fetch gave: an error about the title is passed on (and
/// nothing is written), one about the captions only keeps the title.
fn new_video(
    video_id: String,
    fetched: Result<(String, Result<VideoInput, FetchError>), FetchError>,
) -> Reply<(VideoInput, Option<&'static str>)> {
    Ok(match fetched? {
        (_, Ok(video)) => (video, None),
        (title, Err(e)) => (without_captions(video_id, title), Some(e.code())),
    })
}

/// A new video note in `topic`. With `fetch`, its title and captions are fetched first: nothing is
/// written if the title cannot be had, and a note with no transcript if only the captions cannot.
/// Without it, nothing is asked. `title` is used when there is no fetched one. `None` when the person
/// cancelled during the fetch: nothing is written.
#[allow(clippy::too_many_arguments)]
pub fn add(
    app: &App,
    flight: &Fetching,
    profile: &str,
    topic: i64,
    link: &str,
    fetch: bool,
    lang: Option<&str>,
    title: &str,
) -> Reply<Option<Added>> {
    let video_id = parse_link(link)?;
    // Refused before any request if this is not the profile that is open.
    app.with(profile, |_| Ok(()))?;
    let (video, captions_error) = if fetch {
        let _running = flight.start()?;
        let lang = lang.filter(|l| !l.is_empty() && is_lang(l));
        let fetched = fetch_with_title(&Https::new(), &video_id, lang);
        if flight.cancelled() {
            return Ok(None);
        }
        new_video(video_id, fetched)?
    } else {
        (without_captions(video_id, String::new()), None)
    };
    let name = if video.title.trim().is_empty() {
        title
    } else {
        &video.title
    };
    let id = app.with(profile, |db| {
        db.create_video_note(topic, name, FIRST_BODY, &video, now())
    })?;
    Ok(Some(Added { id, captions_error }))
}

/// Fetches the captions again for an existing video note and replaces its transcript and title.
pub fn refetch(
    app: &App,
    flight: &Fetching,
    profile: &str,
    item_id: i64,
    lang: Option<&str>,
) -> Reply<()> {
    let Some(current) = app.with(profile, |db| db.video_of(item_id))? else {
        return Err(Error::Rejected("this note has no video".into()).into());
    };
    let fresh = fetch_one(flight, &current.video_id, lang)?;
    // The note may have gone while the request ran: the write then says so and changes nothing.
    app.with(profile, |db| db.set_video(item_id, &fresh))
}

/// Replaces the transcript of a video note with pasted text (WebVTT, SRT, "Show transcript" copy or
/// `m:ss text` lines). The video and its title stay.
pub fn paste(app: &App, profile: &str, item_id: i64, text: &str) -> Reply<()> {
    app.with(profile, |db| {
        let Some(current) = db.video_of(item_id)? else {
            return Err(Error::Rejected("this note has no video".into()));
        };
        let transcript = transcript_from_paste(text)?;
        db.set_video(
            item_id,
            &VideoInput {
                video_id: current.video_id,
                title: current.title,
                lang: String::new(),
                source: "pasted".into(),
                transcript,
            },
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_one_fetch_runs_at_a_time_and_a_finished_one_makes_room() {
        let fetching = Fetching::default();
        let first = fetching.start().unwrap();
        assert_eq!(fetching.start().err().map(|f| f.code), Some("video_busy"));
        drop(first);
        let again = fetching.start();
        assert!(again.is_ok());
        assert_eq!(fetching.start().err().map(|f| f.code), Some("video_busy"));
    }

    #[test]
    fn a_failed_fetch_attempt_never_leaves_the_guard_held() {
        let fetching = Fetching::default();
        // A bad id fails before any request; the guard is dropped on the way out.
        let result = fetch_one(&fetching, "not an id", None);
        assert_eq!(result.err().map(|f| f.code), Some("video_malformed"));
        assert!(fetching.start().is_ok());
    }

    #[test]
    fn a_cancel_lasts_until_the_next_fetch_starts() {
        let fetching = Fetching::default();
        let running = fetching.start().unwrap();
        assert!(!fetching.cancelled());
        fetching.cancel();
        assert!(fetching.cancelled());
        drop(running);
        let _next = fetching.start().unwrap();
        assert!(!fetching.cancelled());
    }

    #[test]
    fn a_new_note_keeps_the_fetched_title_when_only_the_captions_fail() {
        let id = "abcDEF_12-x".to_string();
        let (video, code) = new_video(
            id.clone(),
            Ok(("A talk".into(), Err(FetchError::NoCaptions))),
        )
        .unwrap();
        assert_eq!(code, Some("video_no_captions"));
        assert_eq!(
            (video.title.as_str(), video.source.as_str()),
            ("A talk", "pasted")
        );
        assert!(video.transcript.is_empty() && video.lang.is_empty());
        // The title itself failing writes nothing.
        let failed = new_video(id, Err(FetchError::Offline));
        assert_eq!(failed.err().map(|f| f.code), Some("video_offline"));
        // What is stored passes the core's checks, with the body the note starts with.
        let mut db = atlas_core::Db::in_memory().unwrap();
        let topic = db.create_topic(None, "T").unwrap();
        db.create_video_note(topic, "A talk", FIRST_BODY, &video, 1)
            .unwrap();
    }

    #[test]
    fn link_and_fetch_failures_carry_their_stable_codes() {
        let link: Failure = LinkError::NotYoutube.into();
        assert_eq!(link.code, "video_link_not_youtube");
        let fetch: Failure = FetchError::NoCaptions.into();
        assert_eq!(fetch.code, "video_no_captions");
        assert!(!fetch.message.is_empty());
    }
}
