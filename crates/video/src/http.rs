//! The real transport: HTTPS to `www.youtube.com`, and to the few addresses of the previews (see [`allowed`]).

use std::io;
use std::time::Duration;

use ureq::config::{Config, ConfigBuilder};
use ureq::typestate::AgentScope;
use ureq::{Agent, Timeout};

use crate::transport::{MAX_BODY_BYTES, Response, Transport, TransportError};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);
const TOTAL_TIMEOUT: Duration = Duration::from_secs(60);
/// A preview is only decoration: it gives up sooner.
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

    /// The same transport with short time limits, for a preview.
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
mod tests {
    //! A local socket stands in for YouTube. Nothing leaves this machine.

    use std::io::{Read, Write};
    use std::net::{TcpListener, TcpStream};
    use std::thread;

    use super::*;

    /// Reads one whole request, the body included: closing with bytes still unread resets the
    /// connection, and the client can then lose the reply.
    fn read_request(stream: &mut TcpStream) -> String {
        let mut seen = Vec::new();
        let mut chunk = [0; 1024];
        loop {
            let n = stream.read(&mut chunk).unwrap_or(0);
            seen.extend_from_slice(&chunk[..n]);
            if n == 0 || is_whole(&seen) {
                return String::from_utf8_lossy(&seen).into_owned();
            }
        }
    }

    fn is_whole(seen: &[u8]) -> bool {
        let Some(head) = seen.windows(4).position(|w| w == b"\r\n\r\n") else {
            return false;
        };
        let length = String::from_utf8_lossy(&seen[..head])
            .to_ascii_lowercase()
            .lines()
            .find_map(|line| line.strip_prefix("content-length:")?.trim().parse().ok())
            .unwrap_or(0);
        seen.len() - (head + 4) >= length
    }

    fn serve(reply: Vec<u8>) -> (String, thread::JoinHandle<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/oembed", listener.local_addr().unwrap());
        let server = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let request = read_request(&mut stream);
            let _ = stream.write_all(&reply);
            request
        });
        (url, server)
    }

    fn local(max_bytes: usize, timeout: Duration) -> Https {
        Https::with(
            config()
                .https_only(false)
                .proxy(None)
                .timeout_global(Some(timeout)),
            max_bytes,
            false,
        )
    }

    fn reply(head: &str, extra: &str, body: &[u8]) -> Vec<u8> {
        let mut bytes = format!(
            "HTTP/1.1 {head}\r\n{extra}Content-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        )
        .into_bytes();
        bytes.extend_from_slice(body);
        bytes
    }

    #[test]
    fn the_few_preview_addresses_are_allowed() {
        for url in [
            "https://www.youtube.com/oembed?x",
            "https://i.ytimg.com/vi/abcDEF_12-x/mqdefault.jpg",
            "https://vimeo.com/api/oembed.json?url=x",
            "https://i.vimeocdn.com/video/123_295x166.jpg",
            "https://www.dailymotion.com/services/oembed?url=x",
            "https://s1.dmcdn.net/v/abc/x240",
            "https://rumble.com/api/Media/oembed.json?url=x",
            "https://hugh.cdn.rumble.cloud/video/a/b..jpg",
        ] {
            assert!(allowed(url), "{url}");
        }
    }

    const SECOND: Duration = Duration::from_secs(5);

    #[test]
    fn only_the_fixed_host_over_https_is_ever_asked() {
        let real = Https::new();
        for url in [
            "https://example.com/oembed",
            "http://www.youtube.com/oembed",
            "https://www.youtube.com.evil.com/oembed",
            "https://user@www.youtube.com/oembed",
            "https://www.youtube.com@evil.test/oembed",
            "https://youtu.be/abcDEF_12-x",
            "https://www.youtube.com:8443/oembed",
            "https://i.ytimg.com/other/x.jpg",
            "https://i.ytimg.com.evil.com/vi/x.jpg",
            "https://i.ytimg.com@evil.test/vi/x.jpg",
            "http://i.ytimg.com/vi/x.jpg",
            "https://vimeo.com/other",
            "https://vimeo.com.evil.com/api/oembed.json?x",
            "https://www.dailymotion.com/video/x1",
            "https://evildmcdn.net/x.jpg",
            "https://.dmcdn.net/x.jpg",
            "https://s1.dmcdn.net.evil.com/x.jpg",
            "https://s1.dmcdn.net:444/x.jpg",
            "https://I.VIMEOCDN.COM/x.jpg",
            "https://rumble.com/embed/v1abc/",
            "https://rumble.com.evil.com/api/Media/oembed.json?x",
            "https://evilrumble.cloud/x.jpg",
            "https://.rumble.cloud/x.jpg",
            "https://hugh.cdn.rumble.cloud.evil.com/x.jpg",
        ] {
            assert_eq!(real.get(url).err(), Some(TransportError::Insecure), "{url}");
        }
        let strict = Https::with(config().proxy(None), 100, false);
        assert_eq!(
            strict.get("http://127.0.0.1:9/").err(),
            Some(TransportError::Insecure)
        );
    }

    #[test]
    fn the_local_server_reads_the_body_before_it_answers() {
        // Closing a socket with unread bytes resets the connection, which on Windows can lose the reply.
        let (url, server) = serve(reply("200 OK", "", b"{}"));
        let address = url
            .trim_start_matches("http://")
            .trim_end_matches("/oembed");
        let mut client = TcpStream::connect(address).unwrap();
        client
            .write_all(b"POST /oembed HTTP/1.1\r\ncontent-length: 4\r\n\r\n")
            .unwrap();
        thread::sleep(Duration::from_millis(100));
        client.write_all(b"body").unwrap();
        assert!(server.join().unwrap().ends_with("\r\n\r\nbody"));
    }

    #[test]
    fn sends_only_the_fixed_headers_and_reads_the_answer() {
        let (url, server) = serve(reply("200 OK", "", b"{}"));
        let response = local(1000, SECOND).get(&url).unwrap();
        assert_eq!(
            (response.status, response.body.as_slice()),
            (200, &b"{}"[..])
        );
        let request = server.join().unwrap().to_lowercase();
        assert!(request.starts_with("get /oembed http/1.1"));
        let names: Vec<&str> = request
            .lines()
            .skip(1)
            .filter_map(|line| line.split_once(':').map(|(name, _)| name))
            .collect();
        for name in &names {
            assert!(
                ["host", "user-agent", "accept"].contains(name),
                "extra header {name}"
            );
        }
        assert!(request.contains("user-agent: atlas-learn\r\n"));
    }

    #[test]
    fn a_post_sends_the_body_and_only_the_fixed_headers() {
        let (url, server) = serve(reply("200 OK", "", b"{}"));
        let response = local(1000, SECOND)
            .post_json(&url, r#"{"videoId":"abcDEF_12-x"}"#)
            .unwrap();
        assert_eq!(response.status, 200);
        let request = server.join().unwrap().to_lowercase();
        assert!(request.starts_with("post /oembed http/1.1"));
        assert!(request.contains("content-type: application/json\r\n"));
        assert!(request.ends_with(r#"{"videoid":"abcdef_12-x"}"#));
        let names: Vec<&str> = request
            .lines()
            .skip(1)
            .take_while(|line| !line.is_empty())
            .filter_map(|line| line.split_once(':').map(|(name, _)| name))
            .collect();
        for name in &names {
            assert!(
                [
                    "host",
                    "user-agent",
                    "accept",
                    "content-type",
                    "content-length"
                ]
                .contains(name),
                "extra header {name}"
            );
        }
        assert_eq!(
            Https::new().post_json("https://example.com/", "{}").err(),
            Some(TransportError::Insecure)
        );
    }

    #[test]
    fn follows_no_redirect() {
        let target = TcpListener::bind("127.0.0.1:0").unwrap();
        target.set_nonblocking(true).unwrap();
        let there = format!("Location: http://{}/\r\n", target.local_addr().unwrap());
        for status in [
            "301 Moved",
            "302 Found",
            "303 See Other",
            "307 Temporary",
            "308 Permanent",
        ] {
            let (url, server) = serve(reply(status, &there, b""));
            let response = local(1000, SECOND).get(&url).unwrap();
            assert_eq!(response.status, status[..3].parse::<u16>().unwrap());
            assert!(response.body.is_empty());
            server.join().unwrap();
            assert!(target.accept().is_err(), "{status} was followed");
        }
    }

    #[test]
    fn a_status_that_is_not_200_is_returned_and_its_body_is_dropped() {
        for status in [
            "403 Forbidden",
            "404 Not Found",
            "429 Too Many",
            "500 Error",
        ] {
            let (url, _server) = serve(reply(status, "", b"secret server text"));
            let response = local(1000, SECOND).get(&url).unwrap();
            assert_eq!(response.status, status[..3].parse::<u16>().unwrap());
            assert!(response.body.is_empty());
        }
    }

    #[test]
    fn a_body_at_the_cap_is_read_and_one_over_is_refused_whatever_the_length_says() {
        let (url, _s) = serve(reply("200 OK", "", &[b'a'; 1000]));
        assert_eq!(local(1000, SECOND).get(&url).unwrap().body.len(), 1000);
        let (url, _s) = serve(reply("200 OK", "", &[b'a'; 1001]));
        assert_eq!(
            local(1000, SECOND).get(&url).err(),
            Some(TransportError::TooLarge)
        );
        // no length at all, closed by the server after more than the cap
        let mut raw = b"HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n".to_vec();
        raw.extend_from_slice(&[b'a'; 5000]);
        let (url, _s) = serve(raw);
        assert_eq!(
            local(1000, SECOND).get(&url).err(),
            Some(TransportError::TooLarge)
        );
        // a length that lies low: more bytes arrive than were promised
        let mut raw =
            b"HTTP/1.1 200 OK\r\nContent-Length: 10\r\nConnection: close\r\n\r\n".to_vec();
        raw.extend_from_slice(&[b'a'; 5000]);
        let (url, _s) = serve(raw);
        let got = local(1000, SECOND).get(&url);
        assert!(
            got.as_ref().map_or(true, |r| r.body.len() <= 1000),
            "{got:?}"
        );
    }

    #[test]
    fn a_body_that_stops_early_is_an_error() {
        let raw =
            b"HTTP/1.1 200 OK\r\nContent-Length: 100\r\nConnection: close\r\n\r\nshort".to_vec();
        let (url, _s) = serve(raw);
        assert!(local(1000, SECOND).get(&url).is_err());
    }

    #[test]
    fn a_silent_server_and_a_slow_body_time_out() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/", listener.local_addr().unwrap());
        let _hold = thread::spawn(move || {
            let (_stream, _) = listener.accept().unwrap();
            thread::sleep(Duration::from_secs(10));
        });
        let started = std::time::Instant::now();
        assert_eq!(
            local(1000, Duration::from_millis(300)).get(&url).err(),
            Some(TransportError::Timeout)
        );
        assert!(started.elapsed() < Duration::from_secs(5));
        // headers at once, then the body a byte at a time, slower than the total timeout allows
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/", listener.local_addr().unwrap());
        let _slow = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            read_request(&mut stream);
            let _ = stream
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 50\r\nConnection: close\r\n\r\n");
            for _ in 0..50 {
                if stream.write_all(b"a").is_err() {
                    return;
                }
                thread::sleep(Duration::from_millis(100));
            }
        });
        assert_eq!(
            local(1000, Duration::from_millis(400)).get(&url).err(),
            Some(TransportError::Timeout)
        );
    }

    #[test]
    fn nothing_listening_is_offline() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/", listener.local_addr().unwrap());
        drop(listener);
        // Windows takes about two seconds to give up on a port that refuses.
        assert_eq!(
            local(1000, 10 * SECOND).get(&url).err(),
            Some(TransportError::Offline)
        );
    }
}
