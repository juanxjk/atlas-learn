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
fn only_a_checked_dailymotion_id_gives_a_page_to_open() {
    assert_eq!(
        watch_url(Site::Dailymotion, "x8abc12").as_deref(),
        Some("https://www.dailymotion.com/video/x8abc12")
    );
    for id in ["", "X8ABC12", "x8a/../b", "x8abc12?a=b", "x8"] {
        assert_eq!(watch_url(Site::Dailymotion, id), None, "{id:?}");
    }
    assert_eq!(watch_url(Site::Youtube, "abcDEF_12-x"), None);
}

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

#[test]
fn a_rumble_page_gives_its_title_the_id_of_its_player_and_a_picture_from_its_own_host() {
    let answer = br#"{"title":"T","html":"<iframe src=\"https://rumble.com/embed/v7hxl9q/\" width=\"3840\"></iframe>","thumbnail_url":"https://hugh.cdn.rumble.cloud/video/a/b/K_Dp.qR4e-small-A..jpg"}"#;
    let fake = Fake(vec![
        (
            "https://rumble.com/api/Media/oembed.json?url=https%3A%2F%2Frumble.com%2Fv7k3y78",
            body(answer),
        ),
        ("https://hugh.cdn.rumble.cloud/", body(&JPEG)),
    ]);
    let found = fetch_preview(&fake, Site::Rumble, "v7k3y78", None).unwrap();
    assert_eq!(found.embed.as_deref(), Some("v7hxl9q"));
    assert_eq!(found.title, "T");
    assert!(found.thumbnail.is_some(), "a name with dots is fine");
    // Other kinds of picture address, and an answer with no player or a made-up one, are not trusted.
    let other = |html: &str, thumb: &str| {
        let text = format!(r#"{{"title":"T","html":"{html}","thumbnail_url":"{thumb}"}}"#);
        Fake(vec![
            (
                "https://rumble.com/api/Media/oembed.json?",
                body(text.as_bytes()),
            ),
            ("https://", body(&JPEG)),
        ])
    };
    let ok_html = "<iframe src=\\\"https://rumble.com/embed/v7hxl9q/\\\"></iframe>";
    for bad in [
        "https://evil.test/x.jpg",
        "https://hugh.cdn.rumble.cloud/a/../x.jpg",
        "https://rumble.cloud/x.jpg",
    ] {
        assert_eq!(
            fetch_preview(&other(ok_html, bad), Site::Rumble, "v7k3y78", None)
                .unwrap()
                .thumbnail,
            None,
            "{bad}"
        );
    }
    for html in [
        "<p>no player</p>",
        "<iframe src=\\\"https://evil.test/embed/v7hxl9q/\\\">",
        "<iframe src=\\\"https://rumble.com/embed/../x/\\\">",
    ] {
        assert_eq!(
            fetch_preview(
                &other(html, "https://hugh.cdn.rumble.cloud/x.jpg"),
                Site::Rumble,
                "v7k3y78",
                None
            ),
            Err(FetchError::Malformed),
            "{html}"
        );
    }
    for id in ["", "7k3y78", "v7K3", "v/../x", "v7k3y78abcdefg"] {
        assert_eq!(
            fetch_preview(&Fake(vec![]), Site::Rumble, id, None),
            Err(FetchError::Malformed),
            "{id:?}"
        );
    }
}
