//! The real transport: HTTPS to `codeload.github.com`.

use std::io;
use std::time::Duration;

use ureq::config::{Config, ConfigBuilder};
use ureq::typestate::AgentScope;
use ureq::{Agent, Timeout};

use crate::download::{MAX_DOWNLOAD_BYTES, Response, Transport, TransportError};
use crate::link::ARCHIVE_HOST;

const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);
const TOTAL_TIMEOUT: Duration = Duration::from_secs(60);
/// The only things sent besides the address. No cookie, no credential, no identifier.
const USER_AGENT: &str = "atlas-learn";
const ACCEPT: &str = "application/zip";

/// Gets from GitHub over HTTPS. Redirects are never followed and a status is never an error, so the
/// caller sees exactly what came back.
pub struct Https {
    agent: Agent,
    max_bytes: usize,
    /// The real transport refuses any address but the fixed one; tests talk to a local socket.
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
        Self::with(config(), MAX_DOWNLOAD_BYTES, true)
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

impl Transport for Https {
    fn get(&self, url: &str) -> Result<Response, TransportError> {
        if self.fixed_host && !url.starts_with(&format!("https://{ARCHIVE_HOST}/")) {
            return Err(TransportError::Insecure);
        }
        let mut response = self
            .agent
            .get(url)
            .header("User-Agent", USER_AGENT)
            .header("Accept", ACCEPT)
            .call()
            .map_err(classify)?;
        let status = response.status().as_u16();
        let content_type = response
            .headers()
            .get("content-type")
            .and_then(|v| v.to_str().ok())
            .map(str::to_string);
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
        Ok(Response {
            status,
            content_type,
            body,
        })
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
