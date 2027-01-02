//! A link to a YouTube video, turned into its id. The app does not call [`parse_link`]: the interface reads
//! the links of a note (`videoOf` in `videoSites.ts`) and follows the rules here.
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
    /// A playlist, not one video.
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

/// The video a link points at, as its 11-character id.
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
#[path = "../tests/unit/link.rs"]
mod tests;
