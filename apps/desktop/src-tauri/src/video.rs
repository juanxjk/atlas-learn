//! Video notes that reach YouTube: giving a note the video of a link, fetching its title and captions again, and
//! pasting a transcript. The network is used only by the two commands that fetch, only when the person
//! pressed a button for it, and never while the database or the session is locked: the fetch comes
//! first, the write after. One fetch runs at a time.

use std::collections::BTreeMap;
use std::sync::Mutex;

use atlas_core::video_notes::{VideoInput, is_lang, transcript_from_paste};
use atlas_core::{Db, Error};
use atlas_video::{FetchError, Https, LinkError, fetch_with_title, parse_link};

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

/// Gives a note that has no video the one of `link`, with no title and no transcript. Nothing is
/// asked of anyone: the captions are a second step, [`refetch`]. The note itself is not changed.
pub fn attach(app: &App, profile: &str, item_id: i64, link: &str) -> Reply<()> {
    let video_id = parse_link(link)?;
    app.with(profile, |db| {
        db.attach_video(
            item_id,
            &VideoInput {
                video_id,
                title: String::new(),
                lang: String::new(),
                source: "pasted".into(),
                transcript: Vec::new(),
            },
        )
    })
}

/// Writes what a fetch brought for `video_id`, if the note still has that very video and no
/// transcript yet: a video removed while the request ran is not put back, and nothing is replaced.
/// When only the captions failed, the title is kept. The failure to report is returned.
fn store_fetched(
    db: &mut Db,
    item_id: i64,
    video_id: &str,
    fetched: Result<(String, Result<VideoInput, FetchError>), FetchError>,
) -> atlas_core::Result<Option<FetchError>> {
    let (title, captions) = match fetched {
        Ok(found) => found,
        Err(e) => return Ok(Some(e)),
    };
    let Some(current) = db
        .video_of(item_id)?
        .filter(|current| current.video_id == video_id)
    else {
        return Err(Error::Rejected("this note has no video".into()));
    };
    if !current.transcript.is_empty() {
        return Ok(None);
    }
    match captions {
        Ok(video) => {
            db.set_video(item_id, &video)?;
            Ok(None)
        }
        Err(e) => {
            if !title.is_empty() {
                db.set_video(
                    item_id,
                    &VideoInput {
                        video_id: current.video_id,
                        title,
                        lang: String::new(),
                        source: "pasted".into(),
                        transcript: Vec::new(),
                    },
                )?;
            }
            Ok(Some(e))
        }
    }
}

/// Asks YouTube for the title and captions of a note's video, and keeps them when the note has no
/// transcript. One that has a transcript is left alone and nothing is asked.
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
    if !current.transcript.is_empty() {
        return Ok(());
    }
    let fetched = {
        let _running = flight.start()?;
        let lang = lang.filter(|l| !l.is_empty() && is_lang(l));
        fetch_with_title(&Https::new(), &current.video_id, lang)
    };
    match app.with(profile, |db| {
        store_fetched(db, item_id, &current.video_id, fetched)
    })? {
        Some(e) => Err(e.into()),
        None => Ok(()),
    }
}

/// The most bytes of pasted text that are read at all. A caption file is longer than the transcript
/// it becomes, so this is well over the transcript's own limit.
const MAX_PASTE_BYTES: usize = 4_000_000;

/// Refuses a paste too big to be worth reading, before any lock is taken.
fn paste_fits(text: &str) -> Reply<()> {
    if text.len() > MAX_PASTE_BYTES {
        return Err(Error::Rejected("a transcript has at most 1000000 characters".into()).into());
    }
    Ok(())
}

/// Gives a video that has no transcript one from pasted text (WebVTT, SRT, "Show transcript" copy or
/// `m:ss text` lines). The video and its title stay.
pub fn paste(app: &App, profile: &str, item_id: i64, text: &str) -> Reply<()> {
    paste_fits(text)?;
    app.with(profile, |db| {
        let Some(current) = db.video_of(item_id)? else {
            return Err(Error::Rejected("this note has no video".into()));
        };
        if !current.transcript.is_empty() {
            return Err(Error::Rejected(
                "this video already has a transcript".into(),
            ));
        }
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

    fn video(title: &str, texts: &[&str]) -> VideoInput {
        VideoInput {
            video_id: "abcDEF_12-x".into(),
            title: title.into(),
            lang: "en".into(),
            source: "fetched".into(),
            transcript: texts
                .iter()
                .map(|text| atlas_core::video_notes::Line {
                    t: Some(1),
                    text: (*text).into(),
                })
                .collect(),
        }
    }

    /// A database with a note that was just given a video.
    fn attached() -> (Db, i64) {
        let mut db = Db::in_memory().unwrap();
        let topic = db.create_topic(None, "T").unwrap();
        let note = db.create_note(topic, "N", "b", Vec::new(), 1).unwrap();
        let mut empty = video("", &[]);
        empty.lang = String::new();
        empty.source = "pasted".into();
        db.attach_video(note, &empty).unwrap();
        (db, note)
    }

    #[test]
    fn the_fetched_title_is_kept_when_only_the_captions_fail() {
        let (mut db, note) = attached();
        let failed = Ok(("A talk".into(), Err(FetchError::NoCaptions)));
        let why = store_fetched(&mut db, note, "abcDEF_12-x", failed).unwrap();
        assert_eq!(why, Some(FetchError::NoCaptions));
        let kept = db.video_of(note).unwrap().unwrap();
        assert_eq!(kept.title, "A talk");
        assert!(kept.transcript.is_empty());
        // The title failing writes nothing.
        let why = store_fetched(&mut db, note, "abcDEF_12-x", Err(FetchError::Offline)).unwrap();
        assert_eq!(why, Some(FetchError::Offline));
        assert_eq!(db.video_of(note).unwrap().unwrap().title, "A talk");
    }

    #[test]
    fn a_fetch_never_replaces_a_transcript_or_puts_back_a_removed_video() {
        let (mut db, note) = attached();
        let first = Ok(("A talk".into(), Ok(video("A talk", &["first"]))));
        assert_eq!(
            store_fetched(&mut db, note, "abcDEF_12-x", first).unwrap(),
            None
        );
        let second = Ok(("Other".into(), Ok(video("Other", &["second"]))));
        store_fetched(&mut db, note, "abcDEF_12-x", second).unwrap();
        assert_eq!(
            db.video_of(note).unwrap().unwrap().transcript[0].text,
            "first"
        );
        db.remove_video(note).unwrap();
        let late = Ok(("A talk".into(), Ok(video("A talk", &["late"]))));
        assert!(store_fetched(&mut db, note, "abcDEF_12-x", late).is_err());
        assert!(db.video_of(note).unwrap().is_none());
    }

    #[test]
    fn a_paste_over_the_byte_cap_is_refused_before_it_is_read() {
        assert!(paste_fits(&"a".repeat(MAX_PASTE_BYTES)).is_ok());
        let refused = paste_fits(&"a".repeat(MAX_PASTE_BYTES + 1)).err();
        assert_eq!(refused.map(|f| f.code), Some("rejected"));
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
