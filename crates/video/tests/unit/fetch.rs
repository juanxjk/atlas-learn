use std::cell::RefCell;

use super::*;

const ID: &str = "abcDEF_12-x";
const CAPTIONS: &str = "https://www.youtube.com/api/timedtext?v=abcDEF_12-x&lang=";

/// Answers by address and records what was asked.
struct Fake {
    answers: Vec<(String, Result<Response, TransportError>)>,
    asked: RefCell<Vec<(String, String)>>,
}

impl Fake {
    fn new(answers: Vec<(&str, Result<Response, TransportError>)>) -> Self {
        Fake {
            answers: answers
                .into_iter()
                .map(|(u, r)| (u.to_string(), r))
                .collect(),
            asked: RefCell::new(Vec::new()),
        }
    }

    fn answer(&self, method: &str, url: &str, body: &str) -> Result<Response, TransportError> {
        self.asked
            .borrow_mut()
            .push((format!("{method} {url}"), body.to_string()));
        self.answers
            .iter()
            .find(|(prefix, _)| url.starts_with(prefix.as_str()))
            .map(|(_, r)| r.clone())
            .unwrap_or(Err(TransportError::Other))
    }
}

impl Transport for Fake {
    fn get(&self, url: &str) -> Result<Response, TransportError> {
        self.answer("GET", url, "")
    }
    fn post_json(&self, url: &str, body: &str) -> Result<Response, TransportError> {
        self.answer("POST", url, body)
    }
}

fn reply(status: u16, body: &str) -> Result<Response, TransportError> {
    Ok(Response {
        status,
        body: body.as_bytes().to_vec(),
    })
}

fn oembed() -> (&'static str, Result<Response, TransportError>) {
    (
        "https://www.youtube.com/oembed?",
        reply(200, r#"{"title":"A talk"}"#),
    )
}

fn player(tracks: &str) -> (&'static str, Result<Response, TransportError>) {
    (
        "https://www.youtube.com/youtubei/",
        reply(
            200,
            &format!(
                r#"{{"playabilityStatus":{{"status":"OK"}},"captions":{{"playerCaptionsTracklistRenderer":{{"captionTracks":[{tracks}]}}}}}}"#
            ),
        ),
    )
}

fn track(lang: &str, kind: Option<&str>) -> String {
    let kind = kind.map_or(String::new(), |k| format!(r#","kind":"{k}""#));
    format!(
        r#"{{"baseUrl":"{CAPTIONS}{lang}{}","languageCode":"{lang}"{kind}}}"#,
        kind_q(&kind)
    )
}

fn kind_q(kind: &str) -> &'static str {
    if kind.is_empty() { "" } else { "&kind=asr" }
}

fn xml(inner: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="utf-8" ?><timedtext format="3"><body>{inner}</body></timedtext>"#
    )
}

fn run(fake: &Fake) -> Result<VideoInput, FetchError> {
    fetch(fake, ID, Some("en"))
}

fn texts(v: &VideoInput) -> Vec<(Option<u32>, String)> {
    v.transcript.iter().map(|l| (l.t, l.text.clone())).collect()
}

#[test]
fn a_normal_video_is_fetched_with_one_request_of_each_kind() {
    let fake = Fake::new(vec![
        oembed(),
        player(&track("en", None)),
        (
            CAPTIONS,
            reply(
                200,
                &xml(r#"<p t="1200" d="2160">All right,
so &amp; here</p><p t="5318" d="1">and that&#39;s cool</p>"#),
            ),
        ),
    ]);
    let got = run(&fake).unwrap();
    assert_eq!(got.title, "A talk");
    assert_eq!((got.lang.as_str(), got.source.as_str()), ("en", "fetched"));
    assert_eq!(
        texts(&got),
        vec![
            (Some(1), "All right, so & here".to_string()),
            (Some(5), "and that's cool".to_string())
        ]
    );
    let asked = fake.asked.borrow();
    assert_eq!(asked.len(), 3);
    assert!(
        asked[0]
            .0
            .starts_with("GET https://www.youtube.com/oembed?")
    );
    assert_eq!(asked[1].0, format!("POST {PLAYER_URL}"));
    assert!(asked[1].1.contains(ID));
    assert!(asked[2].0.starts_with(&format!("GET {CAPTIONS}")));
    // Nothing but the id goes out, and only to the fixed host.
    for (what, body) in asked.iter() {
        assert!(what.contains("https://www.youtube.com/"), "{what}");
        assert!(!body.contains("cookie"), "{body}");
    }
}

#[test]
fn the_track_order_is_pinned() {
    let all = [
        track("de", Some("asr")),
        track("fr", None),
        track("en", Some("asr")),
        track("en", None),
    ];
    let lang_of = |list: &[String], wanted: Option<&str>| {
        let fake = Fake::new(vec![
            oembed(),
            player(&list.join(",")),
            (CAPTIONS, reply(200, &xml(r#"<p t="0">x</p>"#))),
        ]);
        fetch(&fake, ID, wanted).unwrap().lang
    };
    assert_eq!(lang_of(&all, Some("en")), "en"); // written in the wanted language
    // An automatic track in the wanted language beats a written one in another language.
    assert_eq!(lang_of(&all[..3], Some("en")), "en");
    assert_eq!(lang_of(&[all[0].clone(), all[2].clone()], Some("en")), "en"); // automatic in language
    assert_eq!(lang_of(&all, Some("EN")), "en"); // case does not matter
    assert_eq!(lang_of(&all[..1], None), "de"); // only automatic
    // Nothing in the wanted language: the spoken one (the automatic track's), not any written one.
    assert_eq!(lang_of(&all, Some("pt-BR")), "de");
    assert_eq!(lang_of(&all, None), "de");
    assert_eq!(lang_of(&all[1..], Some("pt-BR")), "en");
    assert_eq!(lang_of(&all[1..2], Some("pt-BR")), "fr"); // no automatic track: first written

    // The language is matched without its region, the very code first.
    let regions = [
        track("fr", None),
        track("pt-PT", None),
        track("pt", None),
        track("pt-BR", None),
        track("es-419", None),
    ];
    assert_eq!(lang_of(&regions, Some("pt-BR")), "pt-BR");
    assert_eq!(lang_of(&regions[..3], Some("pt-BR")), "pt-PT");
    assert_eq!(lang_of(&regions[..1], Some("pt-BR")), "fr");
    assert_eq!(lang_of(&regions, Some("es")), "es-419");
    assert_eq!(lang_of(&regions, Some("PT-br")), "pt-BR");
    // A written track in the spoken language is better than the automatic one.
    let spoken = [
        track("fr", None),
        track("de", Some("asr")),
        track("de-AT", None),
    ];
    assert_eq!(lang_of(&spoken, Some("en")), "de-AT");
}

#[test]
fn no_captions_and_unusable_tracks() {
    let none = Fake::new(vec![
        oembed(),
        (
            "https://www.youtube.com/youtubei/",
            reply(200, r#"{"playabilityStatus":{"status":"OK"}}"#),
        ),
    ]);
    assert_eq!(run(&none), Err(FetchError::NoCaptions));
    let empty = Fake::new(vec![oembed(), player("")]);
    assert_eq!(run(&empty), Err(FetchError::NoCaptions));
    // Only tracks that point away from the fixed address, or with a hostile language.
    let hostile = [
        r#"{"baseUrl":"https://evil.test/api/timedtext?x=1","languageCode":"en"}"#,
        r#"{"baseUrl":"http://www.youtube.com/api/timedtext?x=1","languageCode":"en"}"#,
        r#"{"baseUrl":"https://www.youtube.com.evil.test/api/timedtext?x=1","languageCode":"en"}"#,
        r#"{"baseUrl":"https://www.youtube.com/api/timedtext?x=1","languageCode":"en\"><x"}"#,
        r#"{"baseUrl":"https://www.youtube.com/watch?x=1","languageCode":"en"}"#,
    ]
    .join(",");
    let fake = Fake::new(vec![oembed(), player(&hostile)]);
    assert_eq!(run(&fake), Err(FetchError::Malformed));
    assert_eq!(fake.asked.borrow().len(), 2, "no caption request was made");
}

#[test]
fn walls_and_statuses_have_one_fixed_code_each() {
    for (status, want) in [
        ("LOGIN_REQUIRED", FetchError::Restricted),
        ("AGE_VERIFICATION_REQUIRED", FetchError::Restricted),
        ("UNPLAYABLE", FetchError::Unavailable),
        ("ERROR", FetchError::Unavailable),
    ] {
        let fake = Fake::new(vec![
            oembed(),
            (
                "https://www.youtube.com/youtubei/",
                reply(
                    200,
                    &format!(r#"{{"playabilityStatus":{{"status":"{status}"}}}}"#),
                ),
            ),
        ]);
        assert_eq!(run(&fake), Err(want), "{status}");
    }
    for (code, want) in [
        (401, FetchError::Restricted),
        (403, FetchError::Restricted),
        (404, FetchError::NotFound),
        (410, FetchError::NotFound),
        (429, FetchError::RateLimited),
        (500, FetchError::Unavailable),
        (302, FetchError::Unavailable),
    ] {
        let fake = Fake::new(vec![(
            "https://www.youtube.com/oembed?",
            reply(code, "text"),
        )]);
        assert_eq!(run(&fake), Err(want), "{code}");
        assert_eq!(fake.asked.borrow().len(), 1, "no retry, nothing further");
    }
}

#[test]
fn a_wall_page_or_broken_answer_is_malformed_never_its_text() {
    let wall = "<html><body>Before you continue to YouTube</body></html>";
    for body in ["", wall, "{", r#"{"title":5}"#, &"[".repeat(10_000)] {
        let fake = Fake::new(vec![("https://www.youtube.com/oembed?", reply(200, body))]);
        let error = run(&fake).unwrap_err();
        assert_eq!(error, FetchError::Malformed, "{body:.30}");
        assert!(!error.to_string().contains("continue"));
    }
    let deep = format!("{}1{}", "[".repeat(10_000), "]".repeat(10_000));
    let fake = Fake::new(vec![
        oembed(),
        ("https://www.youtube.com/youtubei/", reply(200, &deep)),
    ]);
    assert_eq!(run(&fake), Err(FetchError::Malformed));
    let fake = Fake::new(vec![
        oembed(),
        player(&track("en", None)),
        (CAPTIONS, reply(200, wall)),
    ]);
    assert_eq!(run(&fake), Err(FetchError::Malformed));
}

#[test]
fn caption_markup_is_stripped_and_entities_are_decoded_once() {
    let fake = Fake::new(vec![
        oembed(),
        player(&track("en", None)),
        (
            CAPTIONS,
            reply(
                200,
                &xml(concat!(
                    r#"<p t="0"><s>one</s><s t="10"> two</s><br/>three</p>"#,
                    r#"<p t="1000">a &amp;#39; b &amp;lt;script&amp;gt;</p>"#,
                    r#"<p t="2000">&#0;nul&#x1b;esc&#8238;rtl</p>"#,
                    r#"<p t="3000"><![CDATA[<b>raw</b>]]></p>"#,
                    r#"<p t="4000">&unknown; &#xZZ; a & b</p>"#,
                )),
            ),
        ),
    ]);
    let got = texts(&run(&fake).unwrap());
    assert_eq!(got[0].1, "one two three");
    assert_eq!(got[1].1, "a &#39; b &lt;script&gt;");
    assert_eq!(got[2].1, "nulescrtl");
    assert_eq!(got[3].1, "<b>raw</b>");
    assert_eq!(got[4].1, "&unknown; a & b");
}

#[test]
fn a_file_of_bare_ampersands_is_read_in_linear_time() {
    let started = std::time::Instant::now();
    let text = "&".repeat(1_900_000);
    let got = decode_entities(&text);
    assert_eq!(got.len(), text.len());
    assert!(started.elapsed() < std::time::Duration::from_secs(20));
    assert_eq!(decode_entities("a &amp; b &#39;c&#39; &lt;"), "a & b 'c' <");
    assert_eq!(decode_entities("&é;&amp;"), "&é;&");
    // A reference followed by multi-byte text is still read (the window is in bytes).
    assert_eq!(decode_entities("&amp;😀😀 &#39;😀😀"), "&😀😀 '😀😀");
}

#[test]
fn a_document_type_with_entities_is_refused() {
    let bomb = r#"<?xml version="1.0"?><!DOCTYPE lolz [<!ENTITY lol "lol"><!ENTITY lol2 "&lol;&lol;">]><timedtext><body><p t="0">&lol2;</p></body></timedtext>"#;
    let fake = Fake::new(vec![
        oembed(),
        player(&track("en", None)),
        (CAPTIONS, reply(200, bomb)),
    ]);
    assert_eq!(run(&fake), Err(FetchError::Malformed));
}

#[test]
fn times_are_clamped_ordered_and_empty_captions_dropped() {
    let fake = Fake::new(vec![
        oembed(),
        player(&track("en", None)),
        (
            CAPTIONS,
            reply(
                200,
                &xml(concat!(
                    r#"<p t="5000">second</p><p t="1000">first</p>"#,
                    r#"<p t="-5">negative</p><p t="NaN">nan</p><p t="1e20">huge</p>"#,
                    r#"<p t="9000">   </p><p t="9500"></p>"#,
                )),
            ),
        ),
    ]);
    let got = texts(&run(&fake).unwrap());
    let times: Vec<Option<u32>> = got.iter().map(|g| g.0).collect();
    assert_eq!(times, vec![None, None, Some(1), Some(5), Some(MAX_SECONDS)]);
    assert_eq!(got[2].1, "first");
    assert!(got.iter().all(|g| !g.1.trim().is_empty()));
}

#[test]
fn captions_over_a_limit_fail_with_a_fixed_error() {
    let many: String = (0..20_001)
        .map(|i| format!(r#"<p t="{i}">x</p>"#))
        .collect();
    let fake = Fake::new(vec![
        oembed(),
        player(&track("en", None)),
        (CAPTIONS, reply(200, &xml(&many))),
    ]);
    assert_eq!(run(&fake), Err(FetchError::TooLong));
    let long = format!(r#"<p t="0">{}</p>"#, "a".repeat(2_001));
    let fake = Fake::new(vec![
        oembed(),
        player(&track("en", None)),
        (CAPTIONS, reply(200, &xml(&long))),
    ]);
    assert_eq!(run(&fake), Err(FetchError::TooLong));
}

#[test]
fn the_title_is_cleaned_and_cut() {
    let title = format!("a\u{202e}b\u{200b}c\u{0}d  \n e {}", "x".repeat(400));
    let json = serde_json::json!({ "title": title }).to_string();
    let fake = Fake::new(vec![
        ("https://www.youtube.com/oembed?", reply(200, &json)),
        player(&track("en", None)),
        (CAPTIONS, reply(200, &xml(r#"<p t="0">x</p>"#))),
    ]);
    let got = run(&fake).unwrap();
    assert!(got.title.starts_with("abcd e x"), "{}", got.title);
    assert_eq!(got.title.chars().count(), MAX_TITLE_CHARS);
}

#[test]
fn a_transport_failure_or_a_half_result_saves_nothing() {
    for (error, want) in [
        (TransportError::Offline, FetchError::Offline),
        (TransportError::Timeout, FetchError::Timeout),
        (TransportError::Insecure, FetchError::Insecure),
        (TransportError::TooLarge, FetchError::TooLarge),
        (TransportError::Other, FetchError::Unavailable),
    ] {
        let fake = Fake::new(vec![("https://www.youtube.com/oembed?", Err(error))]);
        assert_eq!(run(&fake), Err(want));
    }
    // The title works and the captions fail, and the reverse: no partial value comes back.
    let fake = Fake::new(vec![
        oembed(),
        player(&track("en", None)),
        (CAPTIONS, Err(TransportError::Timeout)),
    ]);
    assert_eq!(run(&fake), Err(FetchError::Timeout));
    let fake = Fake::new(vec![
        (
            "https://www.youtube.com/oembed?",
            Err(TransportError::Offline),
        ),
        player(&track("en", None)),
        (CAPTIONS, reply(200, &xml(r#"<p t="0">x</p>"#))),
    ]);
    assert_eq!(run(&fake), Err(FetchError::Offline));
}

#[test]
fn the_title_is_kept_when_only_the_captions_fail() {
    let wall = |status: &str| {
        (
            "https://www.youtube.com/youtubei/",
            reply(
                200,
                &format!(r#"{{"playabilityStatus":{{"status":"{status}"}}}}"#),
            ),
        )
    };
    let page = |status| ("https://www.youtube.com/youtubei/", reply(status, ""));
    let broken = |error| ("https://www.youtube.com/youtubei/", Err(error));
    let long = format!(r#"<p t="0">{}</p>"#, "a".repeat(2_001));
    let cases = vec![
        (vec![wall("OK")], FetchError::NoCaptions),
        (vec![wall("LOGIN_REQUIRED")], FetchError::Restricted),
        (vec![wall("UNPLAYABLE")], FetchError::Unavailable),
        (vec![page(429)], FetchError::RateLimited),
        (vec![page(404)], FetchError::NotFound),
        (vec![broken(TransportError::Offline)], FetchError::Offline),
        (vec![broken(TransportError::Timeout)], FetchError::Timeout),
        (vec![broken(TransportError::Insecure)], FetchError::Insecure),
        (vec![broken(TransportError::TooLarge)], FetchError::TooLarge),
        (
            vec![player(&track("en", None)), (CAPTIONS, reply(200, "<html>"))],
            FetchError::Malformed,
        ),
        (
            vec![
                player(&track("en", None)),
                (CAPTIONS, reply(200, &xml(&long))),
            ],
            FetchError::TooLong,
        ),
    ];
    for (rest, want) in cases {
        let mut answers = vec![oembed()];
        answers.extend(rest);
        let (title, video) = fetch_with_title(&Fake::new(answers), ID, Some("en")).unwrap();
        assert_eq!((title.as_str(), video), ("A talk", Err(want)), "{want:?}");
    }
}

#[test]
fn nothing_is_kept_when_the_title_fails() {
    for answer in [
        Err(TransportError::Offline),
        Err(TransportError::Timeout),
        reply(404, ""),
        reply(401, ""),
        reply(200, "{"),
    ] {
        let fake = Fake::new(vec![("https://www.youtube.com/oembed?", answer)]);
        assert!(fetch_with_title(&fake, ID, None).is_err());
        assert_eq!(fake.asked.borrow().len(), 1);
    }
}

#[test]
fn a_bad_id_asks_nothing() {
    let fake = Fake::new(vec![]);
    for id in ["", "abc", "abc?list=PL", "abcDEF_12-xy"] {
        assert_eq!(fetch(&fake, id, None), Err(FetchError::Malformed));
    }
    assert!(fake.asked.borrow().is_empty());
}

#[test]
fn a_fetched_video_passes_the_storing_checks() {
    let fake = Fake::new(vec![
        oembed(),
        player(&track("en", None)),
        (CAPTIONS, reply(200, &xml(r#"<p t="1200">hello</p>"#))),
    ]);
    let input = run(&fake).unwrap();
    let mut db = atlas_core::Db::in_memory().unwrap();
    let topic = db.create_topic(None, "T").unwrap();
    let note = db.create_note(topic, "N", "b", Vec::new(), 1).unwrap();
    db.set_video(note, &input).unwrap();
    assert_eq!(
        db.video_of(note, "abcDEF_12-x")
            .unwrap()
            .unwrap()
            .transcript
            .len(),
        1
    );
}

/// Asks the real YouTube, so it never runs in CI: `cargo test -p atlas-video -- --ignored`.
/// When it fails, the unofficial captions endpoint changed and the paste fallback is all there is.
#[test]
#[ignore = "uses the network"]
fn the_real_youtube_still_answers() {
    let got = fetch(&crate::Https::new(), "jNQXAC9IVRw", Some("en")).unwrap();
    assert_eq!(got.title, "Me at the zoo");
    assert!(got.transcript.len() >= 3, "{:?}", got.transcript);
    assert_eq!(got.lang, "en");
}
