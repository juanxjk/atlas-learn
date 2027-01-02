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
fn a_video_id_that_is_not_one_is_refused_before_anything_is_asked() {
    let app = App(Err("none".into()));
    let flight = Fetching::default();
    for bad in ["", "short", "abc?list=PL", "has space!"] {
        let refused = transcript(&app, &flight, "p", 1, bad, None).err();
        assert_eq!(refused.map(|f| f.code), Some("rejected"), "{bad:?}");
    }
}

#[test]
fn link_and_fetch_failures_carry_their_stable_codes() {
    let link: Failure = LinkError::NotYoutube.into();
    assert_eq!(link.code, "video_link_not_youtube");
    let fetch: Failure = FetchError::NoCaptions.into();
    assert_eq!(fetch.code, "video_no_captions");
    assert!(!fetch.message.is_empty());
}
