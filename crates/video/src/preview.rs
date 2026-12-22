//! The title and the picture of a video, to show before it is played.
//!
//! Two requests: the public oEmbed address (the title, as for a transcript) and the picture at
//! `https://i.ytimg.com/vi/<id>/mqdefault.jpg`, built from the checked id only. The picture is kept
//! only if it is a small JPEG, and is handed over as a `data:` URL so that the page loads nothing from
//! the web. A picture that fails is simply left out; a title that fails is the error.

use atlas_core::video_notes::is_video_id;

use crate::fetch::{FetchError, ok, title_of};
use crate::link::oembed_url;
use crate::transport::Transport;

/// The heaviest picture kept, in bytes (a 320 by 180 JPEG is about 10 thousand).
const MAX_PICTURE_BYTES: usize = 200_000;

/// What is shown for a video before it plays.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Preview {
    pub title: String,
    /// `data:image/jpeg;base64,…`, or `None` when there is no usable picture.
    pub thumbnail: Option<String>,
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

/// The title and picture of a video. Only the id is sent.
pub fn fetch_preview(transport: &dyn Transport, video_id: &str) -> Result<Preview, FetchError> {
    if !is_video_id(video_id) {
        return Err(FetchError::Malformed);
    }
    let oembed = oembed_url(video_id).ok_or(FetchError::Malformed)?;
    let title = title_of(&ok(transport.get(&oembed)?)?)?;
    let thumbnail = transport
        .get(&picture_url(video_id))
        .ok()
        .and_then(|r| ok(r).ok())
        .filter(|b| b.len() <= MAX_PICTURE_BYTES && is_jpeg(b))
        .map(|b| format!("data:image/jpeg;base64,{}", base64(&b)));
    Ok(Preview { title, thumbnail })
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
        let preview = fetch_preview(&fake, ID).unwrap();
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
            assert_eq!(fetch_preview(&fake, ID).unwrap().thumbnail, None);
        }
        let fake = Fake(vec![(
            "https://www.youtube.com/oembed?",
            Err(TransportError::Offline),
        )]);
        assert_eq!(fetch_preview(&fake, ID), Err(FetchError::Offline));
    }

    #[test]
    fn an_id_that_is_not_one_asks_nothing() {
        let fake = Fake(vec![]);
        for bad in ["", "short", "abc?list=PL", "../../etc/pw"] {
            assert_eq!(
                fetch_preview(&fake, bad),
                Err(FetchError::Malformed),
                "{bad:?}"
            );
        }
    }
}
