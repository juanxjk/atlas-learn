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
#[path = "../tests/unit/fetch.rs"]
mod tests;
