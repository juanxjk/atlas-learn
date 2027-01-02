//! A local socket stands in for GitHub. Nothing leaves this machine.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::thread;

use super::*;

/// Reads one request up to the end of its headers.
fn read_request(stream: &mut TcpStream) -> String {
    let mut seen = Vec::new();
    let mut chunk = [0; 1024];
    loop {
        let n = stream.read(&mut chunk).unwrap_or(0);
        seen.extend_from_slice(&chunk[..n]);
        if n == 0 || seen.windows(4).any(|w| w == b"\r\n\r\n") {
            return String::from_utf8_lossy(&seen).into_owned();
        }
    }
}

/// Serves `reply` to one request and hands back what was received.
fn serve(reply: Vec<u8>) -> (String, thread::JoinHandle<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/o/r/zip/HEAD", listener.local_addr().unwrap());
    let server = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let request = read_request(&mut stream);
        // The client may stop reading early.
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

const SECOND: Duration = Duration::from_secs(5);

#[test]
fn only_the_fixed_host_over_https_is_ever_asked() {
    let real = Https::new();
    for url in [
        "https://example.com/o/r/zip/HEAD",
        "http://codeload.github.com/o/r/zip/HEAD",
        "https://codeload.github.com.evil.com/o/r/zip/HEAD",
        "https://user@codeload.github.com/o/r/zip/HEAD",
    ] {
        assert_eq!(real.get(url).err(), Some(TransportError::Insecure), "{url}");
    }
    // and a plain address is refused by the HTTPS-only setting too
    let strict = Https::with(config().proxy(None), 100, false);
    assert_eq!(
        strict.get("http://127.0.0.1:9/").err(),
        Some(TransportError::Insecure)
    );
}

#[test]
fn sends_only_the_fixed_headers_and_reads_the_answer() {
    let (url, server) = serve(reply(
        "200 OK",
        "Content-Type: application/zip\r\n",
        b"PK-body",
    ));
    let response = local(1000, SECOND).get(&url).unwrap();
    assert_eq!(response.status, 200);
    assert_eq!(response.content_type.as_deref(), Some("application/zip"));
    assert_eq!(response.body, b"PK-body");
    let request = server.join().unwrap().to_lowercase();
    assert!(request.starts_with("get /o/r/zip/head http/1.1"));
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
    assert!(request.contains("accept: application/zip\r\n"));
}

#[test]
fn follows_no_redirect() {
    let target = TcpListener::bind("127.0.0.1:0").unwrap();
    target.set_nonblocking(true).unwrap();
    let there = format!("Location: http://{}/\r\n", target.local_addr().unwrap());
    for status in ["301 Moved", "302 Found", "307 Temporary", "308 Permanent"] {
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
    let (url, _server) = serve(reply(
        "404 Not Found",
        "Content-Type: text/plain\r\n",
        b"secret server text",
    ));
    let response = local(1000, SECOND).get(&url).unwrap();
    assert_eq!(response.status, 404);
    assert!(response.body.is_empty());
}

#[test]
fn a_body_over_the_cap_is_refused_whatever_the_length_says() {
    // declared length over the cap
    let (url, _s) = serve(reply(
        "200 OK",
        "Content-Type: application/zip\r\n",
        &[b'a'; 2000],
    ));
    assert_eq!(
        local(1000, SECOND).get(&url).err(),
        Some(TransportError::TooLarge)
    );
    // no length at all, closed by the server after more than the cap
    let mut raw =
        b"HTTP/1.1 200 OK\r\nContent-Type: application/zip\r\nConnection: close\r\n\r\n".to_vec();
    raw.extend_from_slice(&[b'a'; 5000]);
    let (url, _s) = serve(raw);
    assert_eq!(
        local(1000, SECOND).get(&url).err(),
        Some(TransportError::TooLarge)
    );
    // a length that lies low: more bytes arrive than were promised
    let mut raw = b"HTTP/1.1 200 OK\r\nContent-Length: 10\r\nConnection: close\r\n\r\n".to_vec();
    raw.extend_from_slice(&[b'a'; 5000]);
    let (url, _s) = serve(raw);
    let got = local(1000, SECOND).get(&url);
    assert!(
        got.as_ref().map_or(true, |r| r.body.len() <= 1000),
        "{got:?}"
    );
}

#[test]
fn a_body_that_stops_early_is_an_error_not_a_short_zip() {
    let raw = b"HTTP/1.1 200 OK\r\nContent-Type: application/zip\r\nContent-Length: 100\r\nConnection: close\r\n\r\nshort".to_vec();
    let (url, _s) = serve(raw);
    assert!(local(1000, SECOND).get(&url).is_err());
}

#[test]
fn a_silent_server_times_out() {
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
