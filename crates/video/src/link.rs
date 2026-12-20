//! The link a user pastes, turned into a YouTube video id.
//!
//! `https://` or no scheme is accepted; the host must be one of a few fixed YouTube hosts, in
//! plain ASCII, with no user name and no port. The id is the one thing kept: 11 characters of
//! `A-Z a-z 0-9 _ -`, never cut or repaired. Everything else in the link (`t=`, `list=`, `si=`)
//! is ignored. Addresses that are requested are built from the id, never from the pasted text.

/// Longest link read, in bytes.
pub const MAX_LINK_BYTES: usize = 2_000;

/// Hosts that serve watch pages and share links.
const WATCH_HOSTS: [&str; 4] = [
    "youtube.com",
    "www.youtube.com",
    "m.youtube.com",
    "music.youtube.com",
];
const SHORT_HOST: &str = "youtu.be";
const EMBED_HOSTS: [&str; 2] = ["youtube-nocookie.com", "www.youtube-nocookie.com"];

/// Why a link was refused. `code` is a stable name for the interface to translate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkError {
    Empty,
    TooLong,
    /// A scheme other than `https`.
    NotHttps,
    /// Not a YouTube address (including look-alike hosts, user names and ports).
    NotYoutube,
    /// A playlist, not one video (a later version may support it).
    Playlist,
    /// A channel, search, clip or any other page that is not one video.
    NotAVideo,
    /// The video id is not 11 characters of the allowed kind.
    BadId,
    /// More than one video id (a repeated `v=`).
    Ambiguous,
}

impl LinkError {
    pub fn code(self) -> &'static str {
        match self {
            LinkError::Empty => "video_link_empty",
            LinkError::TooLong => "video_link_too_long",
            LinkError::NotHttps => "video_link_not_https",
            LinkError::NotYoutube => "video_link_not_youtube",
            LinkError::Playlist => "video_link_playlist",
            LinkError::NotAVideo => "video_link_not_a_video",
            LinkError::BadId => "video_link_bad_id",
            LinkError::Ambiguous => "video_link_ambiguous",
        }
    }
}

impl std::fmt::Display for LinkError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            LinkError::Empty => "the link is empty",
            LinkError::TooLong => "the link is too long",
            LinkError::NotHttps => "the link must start with https://",
            LinkError::NotYoutube => "only YouTube links are supported",
            LinkError::Playlist => "a playlist is not a video; paste the link of one video",
            LinkError::NotAVideo => "the link does not point at one video",
            LinkError::BadId => "the video id in the link is not valid",
            LinkError::Ambiguous => "the link names more than one video",
        })
    }
}

impl std::error::Error for LinkError {}

fn is_id(id: &str) -> bool {
    id.len() == 11
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// The video a pasted link points at, as its 11-character id.
pub fn parse_link(text: &str) -> Result<String, LinkError> {
    if text.len() > MAX_LINK_BYTES {
        return Err(LinkError::TooLong);
    }
    let text = text.trim();
    if text.is_empty() {
        return Err(LinkError::Empty);
    }
    // A scheme is anything up to `://`; only https is read, in any case.
    let scheme_end = text.find("://").filter(|at| {
        text[..*at]
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'-' | b'.'))
    });
    let rest = match scheme_end {
        Some(at) => {
            if !text[..at].eq_ignore_ascii_case("https") {
                return Err(LinkError::NotHttps);
            }
            &text[at + 3..]
        }
        None if text.starts_with("//") => return Err(LinkError::NotHttps),
        None => text,
    };
    let authority_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let (authority, after) = rest.split_at(authority_end);
    // Plain ASCII host letters, digits, dots and hyphens only: no user name, port, backslash,
    // look-alike letters or invisible characters.
    if authority.is_empty()
        || !authority
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-')
    {
        return Err(LinkError::NotYoutube);
    }
    let host = authority.to_ascii_lowercase();
    // The fragment is never read.
    let after = after.split('#').next().unwrap_or("");
    let (path, query) = after.split_once('?').unwrap_or((after, ""));
    let segments: Vec<&str> = path.split('/').skip(1).collect();
    // One optional trailing slash.
    let segments: &[&str] = match segments.as_slice() {
        [rest @ .., ""] if !rest.is_empty() => rest,
        other => other,
    };

    let id = if host == SHORT_HOST {
        match segments {
            [id] => *id,
            _ => return Err(LinkError::NotAVideo),
        }
    } else if EMBED_HOSTS.contains(&host.as_str()) {
        match segments {
            ["embed", id] => *id,
            _ => return Err(LinkError::NotAVideo),
        }
    } else if WATCH_HOSTS.contains(&host.as_str()) {
        match segments {
            ["watch"] => {
                let mut found = query
                    .split('&')
                    .filter_map(|pair| pair.split_once('='))
                    .filter(|(name, _)| *name == "v")
                    .map(|(_, value)| value);
                let first = found.next().ok_or(LinkError::NotAVideo)?;
                if found.next().is_some() {
                    return Err(LinkError::Ambiguous);
                }
                first
            }
            ["shorts" | "embed" | "live", id] => *id,
            ["playlist"] => return Err(LinkError::Playlist),
            _ => return Err(LinkError::NotAVideo),
        }
    } else {
        return Err(LinkError::NotYoutube);
    };
    if id.is_empty() {
        Err(LinkError::NotAVideo)
    } else if is_id(id) {
        Ok(id.to_string())
    } else {
        Err(LinkError::BadId)
    }
}

/// The page of the video's title, asked of YouTube's public oEmbed address. Built from the id only.
pub fn oembed_url(id: &str) -> Option<String> {
    is_id(id).then(|| {
        format!("https://www.youtube.com/oembed?format=json&url=https%3A%2F%2Fwww.youtube.com%2Fwatch%3Fv%3D{id}")
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "abcDEF_12-x";

    fn ok(link: &str) {
        assert_eq!(parse_link(link).as_deref(), Ok(ID), "{link:?}");
    }

    fn refused(link: &str, error: LinkError) {
        assert_eq!(parse_link(link), Err(error), "{link:?}");
    }

    #[test]
    fn every_form_of_a_video_link_gives_the_same_id() {
        for path in [
            "www.youtube.com/watch?v=abcDEF_12-x",
            "youtube.com/watch?v=abcDEF_12-x",
            "m.youtube.com/watch?v=abcDEF_12-x",
            "music.youtube.com/watch?v=abcDEF_12-x",
            "youtu.be/abcDEF_12-x",
            "www.youtube.com/shorts/abcDEF_12-x",
            "www.youtube.com/embed/abcDEF_12-x",
            "www.youtube.com/live/abcDEF_12-x",
            "www.youtube-nocookie.com/embed/abcDEF_12-x",
            "youtube-nocookie.com/embed/abcDEF_12-x",
            "www.youtube.com/watch?v=abcDEF_12-x&feature=share&si=xyz",
            "www.youtube.com/watch?feature=x&v=abcDEF_12-x&list=PLabc&index=3",
            "youtu.be/abcDEF_12-x?t=42",
            "youtu.be/abcDEF_12-x?t=1h2m3s",
            "youtu.be/abcDEF_12-x?t=99999999999999999999",
            "www.youtube.com/watch?v=abcDEF_12-x#t=1m",
            "www.youtube.com/shorts/abcDEF_12-x/",
            "WWW.YOUTUBE.COM/watch?v=abcDEF_12-x",
            "YOUTU.BE/abcDEF_12-x",
        ] {
            ok(path);
            ok(&format!("https://{path}"));
            ok(&format!("HTTPS://{path}"));
            ok(&format!("  https://{path}\n"));
        }
    }

    #[test]
    fn the_case_of_the_id_is_kept() {
        assert_eq!(
            parse_link("youtu.be/AbCdEfGhIjK").as_deref(),
            Ok("AbCdEfGhIjK")
        );
        assert_eq!(
            parse_link("youtu.be/abcdefghijk").as_deref(),
            Ok("abcdefghijk")
        );
    }

    #[test]
    fn look_alike_hosts_and_address_tricks_are_refused() {
        for link in [
            "youtube.com.evil.test/watch?v=abcDEF_12-x",
            "www.youtube.com.evil.test/watch?v=abcDEF_12-x",
            "evilyoutube.com/watch?v=abcDEF_12-x",
            "notyoutube.com/watch?v=abcDEF_12-x",
            "youtube.co/watch?v=abcDEF_12-x",
            "youtu.be.evil.test/abcDEF_12-x",
            "notyoutu.be/abcDEF_12-x",
            "youtube.com./watch?v=abcDEF_12-x",
            "yоutube.com/watch?v=abcDEF_12-x",
            "ｙｏｕｔｕｂｅ.com/watch?v=abcDEF_12-x",
            "xn--youtube-9n3a.com/watch?v=abcDEF_12-x",
            "you\u{200b}tube.com/watch?v=abcDEF_12-x",
            "youtube.com@evil.test/watch?v=abcDEF_12-x",
            "evil.test@youtube.com/watch?v=abcDEF_12-x",
            "youtube.com\\@evil.test/watch?v=abcDEF_12-x",
            "evil.test#@youtube.com/watch?v=abcDEF_12-x",
            "evil.test/?u=https://youtube.com/watch?v=abcDEF_12-x",
            "evil.test/youtube.com/watch?v=abcDEF_12-x",
            "youtube.com:8080/watch?v=abcDEF_12-x",
            "youtube.com:443/watch?v=abcDEF_12-x",
            "abcDEF_12-x",
            "/watch?v=abcDEF_12-x",
        ] {
            refused(link, LinkError::NotYoutube);
        }
    }

    #[test]
    fn other_schemes_are_refused() {
        for link in [
            "http://www.youtube.com/watch?v=abcDEF_12-x",
            "//youtube.com/watch?v=abcDEF_12-x",
            "javascript://youtube.com/watch?v=abcDEF_12-x",
            "data://youtube.com/watch?v=abcDEF_12-x",
            "file://youtube.com/watch?v=abcDEF_12-x",
            "youtube://abcDEF_12-x",
            "ftp://youtu.be/abcDEF_12-x",
        ] {
            refused(link, LinkError::NotHttps);
        }
        // No `://` at all: the text before the first slash is read as a host and fails.
        for link in [
            "javascript:alert(1)//youtube.com/watch?v=abcDEF_12-x",
            "data:text/html,x",
            "vnd.youtube:abcDEF_12-x",
        ] {
            assert!(parse_link(link).is_err(), "{link}");
        }
    }

    #[test]
    fn an_id_is_never_cut_or_repaired() {
        for link in [
            "youtu.be/abcDEF_12-",
            "youtu.be/abcDEF_12-xy",
            "youtu.be/abcDEF_12-%2F",
            "youtu.be/abcDEF%2F2-x",
            "youtu.be/abcDEF.12-x",
            "youtu.be/abcDEF+12-x",
            "youtu.be/abcDEF=12-x",
            "youtu.be/abcDÉF_12-x",
            "www.youtube.com/watch?v=abc",
            "www.youtube.com/watch?v=abcDEF_12-x%00",
            "www.youtube.com/watch?v=abcDEF_12-xy",
        ] {
            refused(link, LinkError::BadId);
        }
        refused(
            "www.youtube.com/watch?v=abcDEF_12-x&v=zzzzzzzzzzz",
            LinkError::Ambiguous,
        );
        refused(
            "www.youtube.com/watch?v=abcDEF_12-x&v=abcDEF_12-x",
            LinkError::Ambiguous,
        );
        // An uppercase parameter name is another parameter.
        refused("www.youtube.com/watch?V=abcDEF_12-x", LinkError::NotAVideo);
    }

    #[test]
    fn pages_that_are_not_one_video_are_refused() {
        refused("www.youtube.com/playlist?list=PL123", LinkError::Playlist);
        for link in [
            "www.youtube.com/channel/UCabc",
            "www.youtube.com/@handle",
            "www.youtube.com/clip/abcDEF_12-x",
            "www.youtube.com/results?search_query=x",
            "www.youtube.com/watch",
            "www.youtube.com/watch?v=",
            "www.youtube.com/watch?list=PL123",
            "www.youtube.com/",
            "www.youtube.com",
            "youtu.be/",
            "youtu.be",
            "www.youtube.com/shorts/abcDEF_12-x/extra",
            "www.youtube-nocookie.com/watch?v=abcDEF_12-x",
        ] {
            refused(link, LinkError::NotAVideo);
        }
    }

    #[test]
    fn empty_and_oversized_links() {
        refused("", LinkError::Empty);
        refused(" \n\t ", LinkError::Empty);
        let pad = |n: usize| format!("youtu.be/abcDEF_12-x?{}", "a".repeat(n));
        let at = MAX_LINK_BYTES - "youtu.be/abcDEF_12-x?".len();
        ok(&pad(at));
        refused(&pad(at + 1), LinkError::TooLong);
        refused(&"a".repeat(10_000_000), LinkError::TooLong);
    }

    #[test]
    fn any_accepted_text_gives_a_valid_id_and_a_fixed_host() {
        // A small deterministic generator, so the test needs no extra crate.
        let mut state = 0x9e37_79b9_7f4a_7c15_u64;
        let mut next = move || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state
        };
        let pieces = [
            "https://",
            "http://",
            "www.",
            "youtube.com",
            "youtu.be",
            "/",
            "watch",
            "?v=",
            "&",
            "abcDEF_12-x",
            "@",
            ":",
            "%2F",
            "..",
            "#",
            "embed",
            "shorts",
            "evil.test",
            "\\",
            "é",
            "\u{200b}",
            " ",
            "v=",
        ];
        let mut accepted = 0;
        for _ in 0..200_000 {
            let n = (next() % 9) as usize + 1;
            let text: String = (0..n)
                .map(|_| pieces[(next() % pieces.len() as u64) as usize])
                .collect();
            if let Ok(id) = parse_link(&text) {
                accepted += 1;
                assert!(is_id(&id), "{text:?}");
                assert!(
                    oembed_url(&id)
                        .unwrap()
                        .starts_with("https://www.youtube.com/oembed?"),
                    "{text:?}"
                );
            }
        }
        assert!(accepted > 0, "the generator never made a link");
    }

    #[test]
    fn no_address_is_built_from_a_bad_id() {
        assert!(oembed_url("abc?list=PL").is_none());
        assert!(oembed_url("").is_none());
        assert!(oembed_url("abcDEF_12-xy").is_none());
        assert!(oembed_url(ID).unwrap().contains(ID));
    }
}
