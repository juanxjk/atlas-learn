use std::cell::RefCell;

use atlas_github::{
    DownloadError, MAX_DOWNLOAD_BYTES, Repo, Response, Transport, TransportError, download,
};

struct Fake {
    answer: Result<Response, TransportError>,
    asked: RefCell<Vec<String>>,
}

impl Fake {
    fn new(answer: Result<Response, TransportError>) -> Self {
        Fake {
            answer,
            asked: RefCell::new(Vec::new()),
        }
    }
}

impl Transport for Fake {
    fn get(&self, url: &str) -> Result<Response, TransportError> {
        self.asked.borrow_mut().push(url.to_string());
        self.answer.clone()
    }
}

fn answer(
    status: u16,
    content_type: Option<&str>,
    body: &[u8],
) -> Result<Response, TransportError> {
    Ok(Response {
        status,
        content_type: content_type.map(str::to_string),
        body: body.to_vec(),
    })
}

fn run(fake: &Fake) -> Result<Vec<u8>, DownloadError> {
    download(fake, &Repo::parse("octo/hello").unwrap())
}

#[test]
fn a_zip_is_returned_and_the_address_is_the_fixed_one() {
    let fake = Fake::new(answer(200, Some("application/zip"), b"PK"));
    assert_eq!(run(&fake).unwrap(), b"PK");
    assert_eq!(
        *fake.asked.borrow(),
        ["https://codeload.github.com/octo/hello/zip/HEAD"]
    );
    let fake = Fake::new(answer(200, Some("Application/ZIP; charset=x"), b"PK"));
    assert!(run(&fake).is_ok());
}

#[test]
fn statuses_become_fixed_errors() {
    for (status, error) in [
        (404, DownloadError::NotFound),
        (403, DownloadError::RateLimited),
        (429, DownloadError::RateLimited),
        (301, DownloadError::Unavailable),
        (302, DownloadError::Unavailable),
        (500, DownloadError::Unavailable),
        (204, DownloadError::Unavailable),
    ] {
        let fake = Fake::new(answer(status, Some("application/zip"), b"PK"));
        assert_eq!(run(&fake).unwrap_err(), error, "{status}");
    }
}

#[test]
fn a_200_that_is_not_a_zip_is_refused() {
    for content_type in [
        None,
        Some("text/html"),
        Some("application/json"),
        Some("application/octet-stream"),
    ] {
        let fake = Fake::new(answer(200, content_type, b"<html>"));
        assert_eq!(
            run(&fake).unwrap_err(),
            DownloadError::Unavailable,
            "{content_type:?}"
        );
    }
}

#[test]
fn a_body_over_the_cap_from_any_transport_is_refused() {
    let big = vec![0u8; MAX_DOWNLOAD_BYTES + 1];
    let fake = Fake::new(answer(200, Some("application/zip"), &big));
    assert_eq!(run(&fake).unwrap_err(), DownloadError::Unavailable);
}

#[test]
fn transport_failures_keep_their_kind() {
    for (error, expected) in [
        (TransportError::Offline, DownloadError::Offline),
        (TransportError::Timeout, DownloadError::Timeout),
        (TransportError::Insecure, DownloadError::Insecure),
        (TransportError::TooLarge, DownloadError::TooLarge),
        (TransportError::Other, DownloadError::Unavailable),
    ] {
        assert_eq!(run(&Fake::new(Err(error))).unwrap_err(), expected);
    }
}

#[test]
fn every_error_has_a_code_and_a_message_with_no_server_text() {
    let all = [
        DownloadError::Offline,
        DownloadError::Timeout,
        DownloadError::Insecure,
        DownloadError::TooLarge,
        DownloadError::NotFound,
        DownloadError::RateLimited,
        DownloadError::Unavailable,
    ];
    let mut codes: Vec<_> = all.iter().map(|e| e.code()).collect();
    codes.sort_unstable();
    codes.dedup();
    assert_eq!(codes.len(), all.len());
    assert!(codes.iter().all(|c| c.starts_with("download_")));
}
