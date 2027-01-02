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
fn a_body_that_stops_early_is_an_error() {
    let raw = b"HTTP/1.1 200 OK\r\nContent-Length: 100\r\nConnection: close\r\n\r\nshort".to_vec();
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
        let _ =
            stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 50\r\nConnection: close\r\n\r\n");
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
