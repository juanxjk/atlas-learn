//! The title and the picture of a video, to show before it is played.
//!
//! Two requests. The title comes from the public oEmbed address of the site. The picture of a YouTube video is at
//! `https://i.ytimg.com/vi/<id>/mqdefault.jpg`, built from the checked id; for Vimeo, Dailymotion and Rumble the oEmbed
//! answer names the picture, and its address is used only if it is on that site's picture host, written with plain
//! characters and at most a plain query. The picture is kept only if it is a small JPEG, and is handed over as a `data:` URL so
//! that the page loads nothing from the web. A picture that fails is simply left out; a title that fails is the error.

use atlas_core::video_notes::is_video_id;
use serde_json::Value;

use crate::fetch::{FetchError, ok, title_of};
use crate::link::oembed_url;
use crate::transport::Transport;

/// The sites a preview can be had for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Site {
    Youtube,
    Vimeo,
    Dailymotion,
    /// A Rumble video asked for by the id of its page; the answer names the id of its player.
    Rumble,
}

impl Site {
    /// From the name the interface uses.
    pub fn parse(name: &str) -> Option<Site> {
        match name {
            "youtube" => Some(Site::Youtube),
            "vimeo" => Some(Site::Vimeo),
            "dailymotion" => Some(Site::Dailymotion),
            "rumble" => Some(Site::Rumble),
            _ => None,
        }
    }
}

/// The heaviest picture kept, in bytes (a Vimeo or YouTube JPEG is about 10 thousand, a Rumble one up to a few hundred thousand).
const MAX_PICTURE_BYTES: usize = 500_000;

/// What is shown for a video before it plays.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Preview {
    pub title: String,
    /// `data:image/jpeg;base64,…`, or `None` when there is no usable picture.
    pub thumbnail: Option<String>,
    /// For Rumble: the id of the video's player, read from the answer; `None` for the other sites.
    pub embed: Option<String>,
}

/// A Vimeo id: digits. The hash of an unlisted video: letters and digits.
pub fn is_vimeo_id(id: &str) -> bool {
    (1..=12).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_digit())
}

pub fn is_vimeo_hash(hash: &str) -> bool {
    (6..=20).contains(&hash.len()) && hash.bytes().all(|b| b.is_ascii_alphanumeric())
}

/// A Rumble id (of a page or of a player): `v` and letters or digits.
pub fn is_rumble_id(id: &str) -> bool {
    (4..=13).contains(&id.len())
        && id.starts_with('v')
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
}

/// A Dailymotion id: letters and digits, such as `x8abc12`.
pub fn is_dailymotion_id(id: &str) -> bool {
    (5..=12).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
}

/// The address of a video's own page, to open in the person's browser: only for the site whose player cannot be shown here
/// (Dailymotion), and only from a checked id. `None` for anything else.
pub fn watch_url(site: Site, id: &str) -> Option<String> {
    match site {
        Site::Dailymotion if is_dailymotion_id(id) => {
            Some(format!("https://www.dailymotion.com/video/{id}"))
        }
        _ => None,
    }
}

fn picture_url(id: &str) -> String {
    format!("https://i.ytimg.com/vi/{id}/mqdefault.jpg")
}

/// Standard base64, written here so that no crate is added for ten lines.
fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = (u32::from(chunk[0]) << 16)
            | (u32::from(*chunk.get(1).unwrap_or(&0)) << 8)
            | u32::from(*chunk.get(2).unwrap_or(&0));
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(ALPHABET[((n >> (18 - 6 * i)) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

fn is_jpeg(bytes: &[u8]) -> bool {
    bytes.len() > 4 && bytes[..3] == [0xFF, 0xD8, 0xFF] && bytes.ends_with(&[0xFF, 0xD9])
}

/// Whether the picture address an oEmbed answer gave is one that may be asked: the site's own picture host, plain
/// characters, at most a plain query, no fragment. (The transport checks the host again.)
fn picture_address_ok(site: Site, url: &str) -> bool {
    let host = url
        .strip_prefix("https://")
        .and_then(|r| r.split('/').next())
        .unwrap_or("");
    let host_ok = match site {
        Site::Vimeo => host == "i.vimeocdn.com",
        Site::Dailymotion => host.ends_with(".dmcdn.net"),
        Site::Rumble => host.ends_with(".rumble.cloud"),
        Site::Youtube => false,
    };
    // The path in plain characters; after one `?`, a plain query (Vimeo's pictures can end in `?region=us`). No
    // fragment. A name may hold dots (Rumble's do), but no segment is `.` or `..`.
    let (path, query) = url.split_once('?').unwrap_or((url, ""));
    let plain = |text: &str, extra: &[u8]| {
        text.bytes().all(|b| {
            b.is_ascii_alphanumeric()
                || matches!(b, b':' | b'/' | b'.' | b'-' | b'_' | b'~' | b'%')
                || extra.contains(&b)
        })
    };
    host_ok
        && url.len() <= 300
        && !path
            .split('/')
            .any(|segment| segment == ".." || segment == ".")
        && plain(path, b"")
        && plain(query, b"=&")
}

/// The id of the player named by the `html` of a Rumble answer: `<iframe src="https://rumble.com/embed/<id>/" …>`.
fn rumble_embed(body: &[u8]) -> Option<String> {
    let value: Value = serde_json::from_slice(body).ok()?;
    let html = value.get("html")?.as_str()?;
    let rest = html.split("https://rumble.com/embed/").nth(1)?;
    let id = rest.split('/').next()?;
    is_rumble_id(id).then(|| id.to_string())
}

fn oembed_picture(body: &[u8]) -> Option<String> {
    let value: Value = serde_json::from_slice(body).ok()?;
    value.get("thumbnail_url")?.as_str().map(str::to_string)
}

fn encode(url: &str) -> String {
    url.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

fn jpeg_data_url(transport: &dyn Transport, url: &str) -> Option<String> {
    transport
        .get(url)
        .ok()
        .and_then(|r| ok(r).ok())
        .filter(|b| b.len() <= MAX_PICTURE_BYTES && is_jpeg(b))
        .map(|b| format!("data:image/jpeg;base64,{}", base64(&b)))
}

/// The title and picture of a video. Only the id (and the hash of an unlisted Vimeo video) is sent.
pub fn fetch_preview(
    transport: &dyn Transport,
    site: Site,
    video_id: &str,
    hash: Option<&str>,
) -> Result<Preview, FetchError> {
    match site {
        Site::Youtube => {
            if !is_video_id(video_id) {
                return Err(FetchError::Malformed);
            }
            let oembed = oembed_url(video_id).ok_or(FetchError::Malformed)?;
            let title = title_of(&ok(transport.get(&oembed)?)?)?;
            let thumbnail = jpeg_data_url(transport, &picture_url(video_id));
            Ok(Preview {
                title,
                thumbnail,
                embed: None,
            })
        }
        Site::Rumble => {
            if !is_rumble_id(video_id) {
                return Err(FetchError::Malformed);
            }
            // The address of the page without its name and without `.html`, which is the form the lookup answers.
            let page = format!(
                "https://rumble.com/api/Media/oembed.json?url={}",
                encode(&format!("https://rumble.com/{video_id}"))
            );
            let body = ok(transport.get(&page)?)?;
            let title = title_of(&body)?;
            let embed = rumble_embed(&body).ok_or(FetchError::Malformed)?;
            let thumbnail = oembed_picture(&body)
                .filter(|u| picture_address_ok(site, u))
                .and_then(|u| jpeg_data_url(transport, &u));
            Ok(Preview {
                title,
                thumbnail,
                embed: Some(embed),
            })
        }
        Site::Vimeo | Site::Dailymotion => {
            let page = match site {
                Site::Vimeo => {
                    if !is_vimeo_id(video_id) || hash.is_some_and(|h| !is_vimeo_hash(h)) {
                        return Err(FetchError::Malformed);
                    }
                    let tail = hash.map_or(String::new(), |h| format!("/{h}"));
                    format!(
                        "https://vimeo.com/api/oembed.json?url={}",
                        encode(&format!("https://vimeo.com/{video_id}{tail}"))
                    )
                }
                Site::Dailymotion => {
                    if !is_dailymotion_id(video_id) {
                        return Err(FetchError::Malformed);
                    }
                    format!(
                        "https://www.dailymotion.com/services/oembed?format=json&url={}",
                        encode(&format!("https://www.dailymotion.com/video/{video_id}"))
                    )
                }
                Site::Youtube | Site::Rumble => return Err(FetchError::Malformed),
            };
            let body = ok(transport.get(&page)?)?;
            let title = title_of(&body)?;
            let thumbnail = oembed_picture(&body)
                .filter(|u| picture_address_ok(site, u))
                .and_then(|u| jpeg_data_url(transport, &u));
            Ok(Preview {
                title,
                thumbnail,
                embed: None,
            })
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/preview.rs"]
mod tests;
