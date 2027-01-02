//! The real transport: HTTPS to `www.youtube.com`, and to the few addresses of the previews (see [`allowed`]).

use std::io;
use std::time::Duration;

use ureq::config::{Config, ConfigBuilder};
use ureq::typestate::AgentScope;
use ureq::{Agent, Timeout};

use crate::transport::{MAX_BODY_BYTES, Response, Transport, TransportError};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);
const TOTAL_TIMEOUT: Duration = Duration::from_secs(60);
/// The limits of [`Https::quick`], meant for a preview, which is only decoration.
const QUICK_CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
const QUICK_TOTAL_TIMEOUT: Duration = Duration::from_secs(10);
/// The only things sent besides the address. No cookie, no credential, no identifier.
const USER_AGENT: &str = "atlas-learn";
const ACCEPT: &str = "application/json";
/// YouTube's own host. The other hosts a request may go to are listed in [`allowed`].
pub const HOST: &str = "www.youtube.com";

/// Whether an address may be asked at all: `www.youtube.com`, and for a preview the picture of a YouTube video, the
/// oEmbed address of Vimeo, of Dailymotion and of Rumble, and the picture hosts of those three. Plain ASCII host (no
/// user name, port or look-alike), `https` only, and nothing else.
pub fn allowed(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://") else {
        return false;
    };
    let (host, path) = rest.split_once('/').map_or((rest, ""), |(h, p)| (h, p));
    if host.is_empty()
        || !host
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'.' || b == b'-')
    {
        return false;
    }
    match host {
        HOST => true,
        "i.ytimg.com" => path.starts_with("vi/"),
        "vimeo.com" => path.starts_with("api/oembed.json?"),
        "i.vimeocdn.com" => true,
        "www.dailymotion.com" => path.starts_with("services/oembed?"),
        "rumble.com" => path.starts_with("api/Media/oembed.json?"),
        _ if host.len() > ".rumble.cloud".len() && host.ends_with(".rumble.cloud") => true,
        _ => host.len() > ".dmcdn.net".len() && host.ends_with(".dmcdn.net"),
    }
}

/// Gets from the addresses of [`allowed`] over HTTPS. Redirects are never followed and a status is never an error, so
/// the caller sees exactly what came back.
pub struct Https {
    agent: Agent,
    max_bytes: usize,
    /// The real transport refuses any address that is not [`allowed`]; tests talk to a local socket.
    fixed_host: bool,
}

fn config() -> ConfigBuilder<AgentScope> {
    Config::builder()
        .https_only(true)
        .max_redirects(0)
        .http_status_as_error(false)
        .timeout_connect(Some(CONNECT_TIMEOUT))
        .timeout_global(Some(TOTAL_TIMEOUT))
}

impl Https {
    pub fn new() -> Self {
        Self::with(config(), MAX_BODY_BYTES, true)
    }

    /// The same transport with short time limits, meant for a preview. The app does not call it: its previews
    /// use [`Https::new`].
    pub fn quick() -> Self {
        Self::with(
            config()
                .timeout_connect(Some(QUICK_CONNECT_TIMEOUT))
                .timeout_global(Some(QUICK_TOTAL_TIMEOUT)),
            MAX_BODY_BYTES,
            true,
        )
    }

    fn with(config: ConfigBuilder<AgentScope>, max_bytes: usize, fixed_host: bool) -> Self {
        Https {
            agent: config.build().into(),
            max_bytes,
            fixed_host,
        }
    }
}

impl Default for Https {
    fn default() -> Self {
        Self::new()
    }
}

impl Https {
    fn check(&self, url: &str) -> Result<(), TransportError> {
        if self.fixed_host && !allowed(url) {
            return Err(TransportError::Insecure);
        }
        Ok(())
    }

    fn read(
        &self,
        mut response: ureq::http::Response<ureq::Body>,
    ) -> Result<Response, TransportError> {
        let status = response.status().as_u16();
        // Only a 200 has a body worth reading; the rest is dropped unread.
        let body = if status == 200 {
            response
                .body_mut()
                .with_config()
                .limit(self.max_bytes as u64)
                .read_to_vec()
                .map_err(classify)?
        } else {
            Vec::new()
        };
        Ok(Response { status, body })
    }
}

impl Transport for Https {
    fn get(&self, url: &str) -> Result<Response, TransportError> {
        self.check(url)?;
        let response = self
            .agent
            .get(url)
            .header("User-Agent", USER_AGENT)
            .header("Accept", ACCEPT)
            .call()
            .map_err(classify)?;
        self.read(response)
    }

    fn post_json(&self, url: &str, body: &str) -> Result<Response, TransportError> {
        self.check(url)?;
        let response = self
            .agent
            .post(url)
            .header("User-Agent", USER_AGENT)
            .header("Accept", ACCEPT)
            .header("Content-Type", "application/json")
            .send(body)
            .map_err(classify)?;
        self.read(response)
    }
}

/// Reduces a library error to its kind, dropping its text.
fn classify(error: ureq::Error) -> TransportError {
    use ureq::Error as E;
    match error {
        E::Timeout(Timeout::Resolve | Timeout::Connect) => TransportError::Offline,
        E::Timeout(_) => TransportError::Timeout,
        E::HostNotFound | E::ConnectionFailed | E::ConnectProxyFailed(_) => TransportError::Offline,
        E::Tls(_) | E::Rustls(_) | E::Pem(_) | E::TlsRequired | E::RequireHttpsOnly(_) => {
            TransportError::Insecure
        }
        E::BodyExceedsLimit(_) => TransportError::TooLarge,
        E::Io(e) => match e.kind() {
            io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock => TransportError::Timeout,
            // Rustls reports a bad certificate or handshake this way.
            io::ErrorKind::InvalidData => TransportError::Insecure,
            _ => TransportError::Offline,
        },
        _ => TransportError::Other,
    }
}

#[cfg(test)]
#[path = "../tests/unit/http.rs"]
mod tests;
