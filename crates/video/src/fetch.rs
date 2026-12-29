//! Fetching the title and the captions of one video, once, when the person asks.
//!
//! Three requests, all to `www.youtube.com`, each built from the checked video id or from an address
//! YouTube returned that starts with the fixed captions address: the public oEmbed address (title),
//! the player endpoint (the list of caption tracks) and the caption file. The captions endpoint is
//! not an official, documented API: it can change without notice, and every failure is one of a few
//! fixed kinds so the interface can offer to paste the transcript instead. Nothing from the answers
//! is run, and no text of the server or of a library is kept in an error.

use atlas_core::format::invisible;
use atlas_core::video_notes::{
    Line, MAX_SECONDS, MAX_TITLE_CHARS, VideoInput, bidi_control, clean_lines, is_lang, is_video_id,
};
use serde_json::Value;
use unicode_normalization::UnicodeNormalization;

use crate::link::oembed_url;
use crate::transport::{Response, Transport, TransportError};

const PLAYER_URL: &str = "https://www.youtube.com/youtubei/v1/player?prettyPrint=false";
const CAPTIONS_PREFIX: &str = "https://www.youtube.com/api/timedtext?";
/// The client the player endpoint is asked as. YouTube may stop answering it; the paste fallback
/// then takes over.
const CLIENT_NAME: &str = "ANDROID";
const CLIENT_VERSION: &str = "20.10.38";

/// Why a fetch failed. `code` is a stable name for the interface to translate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FetchError {
    Offline,
    Timeout,
    Insecure,
    TooLarge,
    /// The video does not exist or is private.
    NotFound,
    RateLimited,
    /// YouTube would not play or describe it (removed, region, an answer this version cannot use).
    Unavailable,
    /// A sign-in, age or consent wall.
    Restricted,
    NoCaptions,
    /// The answer was not in the shape this version understands.
    Malformed,
    /// The captions are longer than a transcript can be.
    TooLong,
}

impl FetchError {
    pub fn code(self) -> &'static str {
        match self {
            FetchError::Offline => "video_offline",
            FetchError::Timeout => "video_timeout",
            FetchError::Insecure => "video_insecure",
            FetchError::TooLarge => "video_too_large",
            FetchError::NotFound => "video_not_found",
            FetchError::RateLimited => "video_rate_limited",
            FetchError::Unavailable => "video_unavailable",
            FetchError::Restricted => "video_restricted",
            FetchError::NoCaptions => "video_no_captions",
            FetchError::Malformed => "video_malformed",
            FetchError::TooLong => "video_too_long",
        }
    }
}

impl std::fmt::Display for FetchError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            FetchError::Offline => "could not reach YouTube",
            FetchError::Timeout => "YouTube took too long to answer",
            FetchError::Insecure => "the connection to YouTube was not secure",
            FetchError::TooLarge => "YouTube sent too much data",
            FetchError::NotFound => "the video was not found or is private",
            FetchError::RateLimited => "YouTube is limiting requests; try again later",
            FetchError::Unavailable => "YouTube could not provide this video's captions",
            FetchError::Restricted => "this video needs a sign-in or is restricted",
            FetchError::NoCaptions => "this video has no captions",
            FetchError::Malformed => "YouTube's answer could not be read",
            FetchError::TooLong => "the captions are too long to keep",
        })
    }
}

impl std::error::Error for FetchError {}

impl From<TransportError> for FetchError {
    fn from(e: TransportError) -> Self {
        match e {
            TransportError::Offline => FetchError::Offline,
            TransportError::Timeout => FetchError::Timeout,
            TransportError::Insecure => FetchError::Insecure,
            TransportError::TooLarge => FetchError::TooLarge,
            TransportError::Other => FetchError::Unavailable,
        }
    }
}

pub(crate) fn ok(response: Response) -> Result<Vec<u8>, FetchError> {
    match response.status {
        200 => Ok(response.body),
        401 | 403 => Err(FetchError::Restricted),
        404 | 410 => Err(FetchError::NotFound),
        429 => Err(FetchError::RateLimited),
        _ => Err(FetchError::Unavailable),
    }
}

/// Text from the server made safe to keep: NFC, controls and direction overrides dropped,
/// line breaks and runs of spaces made one space, trimmed.
fn tidy(text: &str) -> String {
    let nfc: String = text.nfc().collect();
    let spaced: String = nfc
        .chars()
        .map(|c| if c.is_whitespace() { ' ' } else { c })
        .filter(|c| !c.is_control() && !bidi_control(*c) && !matches!(c, '\u{2028}' | '\u{2029}'))
        .collect();
    spaced.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub(crate) fn title_of(body: &[u8]) -> Result<String, FetchError> {
    let value: Value = serde_json::from_slice(body).map_err(|_| FetchError::Malformed)?;
    let title = value
        .get("title")
        .and_then(Value::as_str)
        .ok_or(FetchError::Malformed)?;
    let cleaned: String = tidy(title).chars().filter(|c| !invisible(*c)).collect();
    Ok(cleaned.chars().take(MAX_TITLE_CHARS).collect())
}

/// A caption track the player lists.
struct Track {
    lang: String,
    auto: bool,
    url: String,
}

fn tracks_of(body: &[u8]) -> Result<Vec<Track>, FetchError> {
    let value: Value = serde_json::from_slice(body).map_err(|_| FetchError::Malformed)?;
    let status = value
        .pointer("/playabilityStatus/status")
        .and_then(Value::as_str)
        .ok_or(FetchError::Malformed)?;
    match status {
        "OK" => {}
        "LOGIN_REQUIRED" | "AGE_VERIFICATION_REQUIRED" | "CONTENT_CHECK_REQUIRED" => {
            return Err(FetchError::Restricted);
        }
        _ => return Err(FetchError::Unavailable),
    }
    let listed = value
        .pointer("/captions/playerCaptionsTracklistRenderer/captionTracks")
        .and_then(Value::as_array)
        .filter(|t| !t.is_empty())
        .ok_or(FetchError::NoCaptions)?;
    let tracks: Vec<Track> = listed
        .iter()
        .filter_map(|t| {
            let url = t.get("baseUrl")?.as_str()?;
            let lang = t.get("languageCode")?.as_str()?;
            // Only an address on the captions path of the fixed host is ever asked.
            if !url.starts_with(CAPTIONS_PREFIX) || !is_lang(lang) || lang.is_empty() {
                return None;
            }
            Some(Track {
                lang: lang.to_string(),
                auto: t.get("kind").and_then(Value::as_str) == Some("asr"),
                url: url.to_string(),
            })
        })
        .collect();
    if tracks.is_empty() {
        return Err(FetchError::Malformed);
    }
    Ok(tracks)
}

/// The language without its region or script: `pt` for `pt-BR`, `es` for `es-419`.
fn base(lang: &str) -> String {
    lang.split(['-', '_'])
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase()
}

/// The track of one kind in a language: the very code first, then any region of the language.
fn in_lang<'a>(tracks: &'a [Track], auto: bool, lang: &str) -> Option<&'a Track> {
    let kind = || tracks.iter().filter(move |t| t.auto == auto);
    kind()
        .find(|t| t.lang.eq_ignore_ascii_case(lang))
        .or_else(|| kind().find(|t| base(&t.lang) == base(lang)))
}

/// The order of preference: a written track in the wanted language, an automatic one in it, then
/// the language the video is spoken in (the one YouTube transcribes by itself), written before
/// automatic, then the first written track and the first one listed.
fn choose<'a>(tracks: &'a [Track], wanted: Option<&str>) -> &'a Track {
    let spoken = tracks.iter().find(|t| t.auto);
    wanted
        .and_then(|w| in_lang(tracks, false, w).or_else(|| in_lang(tracks, true, w)))
        .or_else(|| spoken.map(|s| in_lang(tracks, false, &s.lang).unwrap_or(s)))
        .or_else(|| tracks.iter().find(|t| !t.auto))
        .unwrap_or(&tracks[0])
}

/// Reads the five entities XML needs and numeric references, once. A reference to a character that
/// cannot be one becomes nothing, and an unknown name is kept as it was written.
fn decode_entities(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        let tail = &rest[at..];
        // Only the next few bytes can hold a reference, so a file of bare `&` stays linear. Bytes, not
        // characters: a `;` is one byte whatever surrounds it.
        let end = tail
            .as_bytes()
            .iter()
            .take(12)
            .position(|b| *b == b';')
            .filter(|e| *e <= 10);
        let Some(end) = end else {
            out.push('&');
            rest = &tail[1..];
            continue;
        };
        let name = &tail[1..end];
        let decoded = match name {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            _ => name
                .strip_prefix('#')
                .and_then(|n| match n.strip_prefix(['x', 'X']) {
                    Some(hex) => u32::from_str_radix(hex, 16).ok(),
                    None => n.parse().ok(),
                })
                .and_then(char::from_u32),
        };
        match decoded {
            Some(c) => out.push(c),
            None if name.starts_with('#') => {}
            None => out.push_str(&tail[..=end]),
        }
        rest = &tail[end + 1..];
    }
    out.push_str(rest);
    out
}

/// The text between two tags, with the tags taken out: `<br>` and a closing `</s>` keep words
/// apart, CDATA is read as text.
fn strip_tags(inner: &str) -> String {
    let mut out = String::new();
    let mut rest = inner;
    while let Some(at) = rest.find('<') {
        out.push_str(&decode_entities(&rest[..at]));
        let tail = &rest[at..];
        if let Some(cdata) = tail.strip_prefix("<![CDATA[") {
            let end = cdata.find("]]>").unwrap_or(cdata.len());
            out.push_str(&cdata[..end]);
            rest = cdata.get(end + 3..).unwrap_or("");
            continue;
        }
        let end = tail.find('>').map_or(tail.len(), |e| e + 1);
        if tail.starts_with("<br") {
            out.push(' ');
        }
        rest = &tail[end..];
    }
    out.push_str(&decode_entities(rest));
    out
}

/// Reads YouTube's `srv3` caption file: `<p t="ms" d="ms">text</p>`. A file with a document type
/// declaration (where entities could be defined) is refused.
fn parse_captions(body: &[u8]) -> Result<Vec<Line>, FetchError> {
    let text = std::str::from_utf8(body).map_err(|_| FetchError::Malformed)?;
    if text.contains("<!DOCTYPE") || text.contains("<!ENTITY") {
        return Err(FetchError::Malformed);
    }
    if !text.contains("<timedtext") {
        return Err(FetchError::Malformed);
    }
    let mut lines = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.find("<p ") {
        let tail = &rest[at + 3..];
        let Some(head_end) = tail.find('>') else {
            break;
        };
        let head = &tail[..head_end];
        let after = &tail[head_end + 1..];
        let Some(close) = after.find("</p>") else {
            break;
        };
        let inner = &after[..close];
        rest = &after[close + 4..];
        let start = head
            .split_whitespace()
            .find_map(|a| a.strip_prefix("t=\""))
            .and_then(|v| v.strip_suffix('"'))
            .and_then(|v| v.parse::<f64>().ok());
        let t = start
            .filter(|ms| ms.is_finite() && *ms >= 0.0)
            .map(|ms| ((ms / 1000.0).floor().min(MAX_SECONDS as f64)) as u32);
        let text = tidy(&strip_tags(inner));
        if !text.is_empty() {
            lines.push(Line { t, text });
        }
    }
    if lines.is_empty() {
        return Err(FetchError::NoCaptions);
    }
    // Captions are read in time order, so a file that lists them out of order is put right.
    lines.sort_by_key(|l| l.t);
    Ok(lines)
}

/// The tests' shorthand for a fetch that must give both the title and the captions.
#[cfg(test)]
fn fetch(
    transport: &dyn Transport,
    video_id: &str,
    wanted: Option<&str>,
) -> Result<VideoInput, FetchError> {
    fetch_with_title(transport, video_id, wanted)?.1
}

/// Fetches the title and captions of a video, ready to store with `Db::set_video`. `wanted` is a
/// language code to prefer (such as the interface language); nothing about it is sent. The outer
/// error means nothing was learned about the video, the inner one that only the captions could not
/// be had, so the title can still be kept.
pub fn fetch_with_title(
    transport: &dyn Transport,
    video_id: &str,
    wanted: Option<&str>,
) -> Result<(String, Result<VideoInput, FetchError>), FetchError> {
    if !is_video_id(video_id) {
        return Err(FetchError::Malformed);
    }
    let oembed = oembed_url(video_id).ok_or(FetchError::Malformed)?;
    let title = title_of(&ok(transport.get(&oembed)?)?)?;
    let video = captions(transport, video_id, &title, wanted);
    Ok((title, video))
}

fn captions(
    transport: &dyn Transport,
    video_id: &str,
    title: &str,
    wanted: Option<&str>,
) -> Result<VideoInput, FetchError> {
    let request = serde_json::json!({
        "context": { "client": { "clientName": CLIENT_NAME, "clientVersion": CLIENT_VERSION } },
        "videoId": video_id,
    })
    .to_string();
    let tracks = tracks_of(&ok(transport.post_json(PLAYER_URL, &request)?)?)?;
    let track = choose(&tracks, wanted);
    let lines = parse_captions(&ok(transport.get(&track.url)?)?)?;
    // The same checks as a stored transcript, so a file over a limit fails here, not on saving.
    let transcript = clean_lines(&lines).map_err(|_| FetchError::TooLong)?;
    if transcript.is_empty() {
        return Err(FetchError::NoCaptions);
    }
    Ok(VideoInput {
        video_id: video_id.to_string(),
        title: title.to_string(),
        lang: track.lang.clone(),
        source: "fetched".into(),
        transcript,
    })
}

#[cfg(test)]
mod tests {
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
}
