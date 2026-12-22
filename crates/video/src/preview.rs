//! The title and the picture of a video, to show before it is played.
//!
//! Two requests. The title comes from the public oEmbed address of the site. The picture of a YouTube video is at
//! `https://i.ytimg.com/vi/<id>/mqdefault.jpg`, built from the checked id; for Vimeo and Dailymotion the oEmbed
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
}

impl Site {
    /// From the name the interface uses.
    pub fn parse(name: &str) -> Option<Site> {
        match name {
            "youtube" => Some(Site::Youtube),
            "vimeo" => Some(Site::Vimeo),
            "dailymotion" => Some(Site::Dailymotion),
            _ => None,
        }
    }
}

/// The heaviest picture kept, in bytes (a 320 by 180 JPEG is about 10 thousand).
const MAX_PICTURE_BYTES: usize = 200_000;

/// What is shown for a video before it plays.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Preview {
    pub title: String,
    /// `data:image/jpeg;base64,…`, or `None` when there is no usable picture.
    pub thumbnail: Option<String>,
}

/// A Vimeo id: digits. The hash of an unlisted video: letters and digits.
pub fn is_vimeo_id(id: &str) -> bool {
    (1..=12).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_digit())
}

pub fn is_vimeo_hash(hash: &str) -> bool {
    (6..=20).contains(&hash.len()) && hash.bytes().all(|b| b.is_ascii_alphanumeric())
}

/// A Dailymotion id: letters and digits, such as `x8abc12`.
pub fn is_dailymotion_id(id: &str) -> bool {
    (5..=12).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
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
    let host_ok = match site {
        Site::Vimeo => url.starts_with("https://i.vimeocdn.com/"),
        Site::Dailymotion => url
            .strip_prefix("https://")
            .and_then(|r| r.split('/').next())
            .is_some_and(|h| h.ends_with(".dmcdn.net")),
        Site::Youtube => false,
    };
    // The path in plain characters; after one `?`, a plain query (Vimeo's pictures can end in `?region=us`). No fragment.
    let (path, query) = url.split_once('?').unwrap_or((url, ""));
    let plain = |text: &str, extra: &[u8]| {
        text.bytes().all(|b| {
            b.is_ascii_alphanumeric()
                || matches!(b, b':' | b'/' | b'.' | b'-' | b'_' | b'~' | b'%')
                || extra.contains(&b)
        })
    };
    host_ok && url.len() <= 300 && !url.contains("..") && plain(path, b"") && plain(query, b"=&")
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
            Ok(Preview { title, thumbnail })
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
                _ => {
                    if !is_dailymotion_id(video_id) {
                        return Err(FetchError::Malformed);
                    }
                    format!(
                        "https://www.dailymotion.com/services/oembed?format=json&url={}",
                        encode(&format!("https://www.dailymotion.com/video/{video_id}"))
                    )
                }
            };
            let body = ok(transport.get(&page)?)?;
            let title = title_of(&body)?;
            let thumbnail = oembed_picture(&body)
                .filter(|u| picture_address_ok(site, u))
                .and_then(|u| jpeg_data_url(transport, &u));
            Ok(Preview { title, thumbnail })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transport::{Response, TransportError};

    const ID: &str = "abcDEF_12-x";

    struct Fake(Vec<(&'static str, Result<Response, TransportError>)>);

    impl Transport for Fake {
        fn get(&self, url: &str) -> Result<Response, TransportError> {
            self.0
                .iter()
                .find(|(prefix, _)| url.starts_with(prefix))
                .map_or(Err(TransportError::Other), |(_, r)| r.clone())
        }
        fn post_json(&self, _: &str, _: &str) -> Result<Response, TransportError> {
            Err(TransportError::Other)
        }
    }

    fn body(bytes: &[u8]) -> Result<Response, TransportError> {
        Ok(Response {
            status: 200,
            body: bytes.to_vec(),
        })
    }

    const JPEG: [u8; 6] = [0xFF, 0xD8, 0xFF, 0xE0, 0xFF, 0xD9];

    #[test]
    fn base64_matches_the_standard_examples() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
    }

    #[test]
    fn the_title_and_a_small_jpeg_make_a_preview() {
        let fake = Fake(vec![
            (
                "https://www.youtube.com/oembed?",
                body(br#"{"title":"A talk"}"#),
            ),
            (
                "https://i.ytimg.com/vi/abcDEF_12-x/mqdefault.jpg",
                body(&JPEG),
            ),
        ]);
        let preview = fetch_preview(&fake, Site::Youtube, ID, None).unwrap();
        assert_eq!(preview.title, "A talk");
        assert_eq!(
            preview.thumbnail.as_deref(),
            Some("data:image/jpeg;base64,/9j/4P/Z")
        );
    }

    #[test]
    fn a_bad_picture_is_left_out_but_a_bad_title_is_an_error() {
        let title = ("https://www.youtube.com/oembed?", body(br#"{"title":"T"}"#));
        for picture in [
            body(b"<html>not a picture</html>"),
            body(&[0xFF, 0xD8, 0xFF, 0x00]),
            body(
                &[
                    vec![0xFF, 0xD8, 0xFF],
                    vec![0; MAX_PICTURE_BYTES],
                    vec![0xFF, 0xD9],
                ]
                .concat(),
            ),
            Ok(Response {
                status: 404,
                body: Vec::new(),
            }),
            Err(TransportError::Offline),
        ] {
            let fake = Fake(vec![title.clone(), ("https://i.ytimg.com/", picture)]);
            assert_eq!(
                fetch_preview(&fake, Site::Youtube, ID, None)
                    .unwrap()
                    .thumbnail,
                None
            );
        }
        let fake = Fake(vec![(
            "https://www.youtube.com/oembed?",
            Err(TransportError::Offline),
        )]);
        assert_eq!(
            fetch_preview(&fake, Site::Youtube, ID, None),
            Err(FetchError::Offline)
        );
    }

    #[test]
    fn an_id_that_is_not_one_asks_nothing() {
        let fake = Fake(vec![]);
        for bad in ["", "short", "abc?list=PL", "../../etc/pw"] {
            assert_eq!(
                fetch_preview(&fake, Site::Youtube, bad, None),
                Err(FetchError::Malformed),
                "{bad:?}"
            );
        }
    }

    #[test]
    fn vimeo_and_dailymotion_take_the_picture_from_their_own_host_only() {
        let vimeo = |thumb: &str| {
            Fake(vec![
                (
                    "https://vimeo.com/api/oembed.json?url=https%3A%2F%2Fvimeo.com%2F76979871",
                    body(format!(r#"{{"title":"V","thumbnail_url":"{thumb}"}}"#).as_bytes()),
                ),
                ("https://i.vimeocdn.com/", body(&JPEG)),
                ("https://evil.test/", body(&JPEG)),
            ])
        };
        // A plain query is fine.
        let queried = fetch_preview(
            &vimeo("https://i.vimeocdn.com/video/1_295x166.jpg?region=us"),
            Site::Vimeo,
            "76979871",
            None,
        )
        .unwrap();
        assert!(queried.thumbnail.is_some());
        let good = fetch_preview(
            &vimeo("https://i.vimeocdn.com/video/1_295x166.jpg"),
            Site::Vimeo,
            "76979871",
            None,
        )
        .unwrap();
        assert_eq!(good.title, "V");
        assert!(good.thumbnail.is_some());
        for bad in [
            "https://evil.test/x.jpg",
            "https://i.vimeocdn.com.evil.test/x.jpg",
            "https://i.vimeocdn.com/video/../x.jpg",
            "https://i.vimeocdn.com/x.jpg?a=b#frag",
            "https://i.vimeocdn.com/x.jpg?a=<b>",
            "https://i.vimeocdn.com/x.jpg?a=b?c=d",
            "http://i.vimeocdn.com/x.jpg",
        ] {
            assert_eq!(
                fetch_preview(&vimeo(bad), Site::Vimeo, "76979871", None)
                    .unwrap()
                    .thumbnail,
                None,
                "{bad}"
            );
        }
        let daily = Fake(vec![
            (
                "https://www.dailymotion.com/services/oembed?",
                body(br#"{"title":"D","thumbnail_url":"https://s1.dmcdn.net/v/a/x240"}"#),
            ),
            ("https://s1.dmcdn.net/", body(&JPEG)),
        ]);
        let found = fetch_preview(&daily, Site::Dailymotion, "x8abc12", None).unwrap();
        assert_eq!(
            (found.title.as_str(), found.thumbnail.is_some()),
            ("D", true)
        );
    }

    #[test]
    fn an_unlisted_vimeo_hash_is_asked_with_the_video_and_bad_ids_ask_nothing() {
        let fake = Fake(vec![(
            "https://vimeo.com/api/oembed.json?url=https%3A%2F%2Fvimeo.com%2F76979871%2Fabcdef1234",
            body(br#"{"title":"U"}"#),
        )]);
        assert_eq!(
            fetch_preview(&fake, Site::Vimeo, "76979871", Some("abcdef1234"))
                .unwrap()
                .title,
            "U"
        );
        let none = Fake(vec![]);
        for (site, id, hash) in [
            (Site::Vimeo, "abc", None),
            (Site::Vimeo, "", None),
            (Site::Vimeo, "12345", Some("short")),
            (Site::Vimeo, "12345", Some("bad/hash!")),
            (Site::Dailymotion, "X8ABC12", None),
            (Site::Dailymotion, "a/b", None),
        ] {
            assert_eq!(
                fetch_preview(&none, site, id, hash),
                Err(FetchError::Malformed),
                "{id:?} {hash:?}"
            );
        }
    }
}
