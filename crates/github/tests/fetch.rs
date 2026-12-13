use std::io::Write;

use atlas_github::{
    ArchiveError, DownloadError, FetchError, LinkError, Response, Transport, TransportError, fetch,
    new_token,
};
use zip::CompressionMethod;
use zip::write::{SimpleFileOptions, ZipWriter};

struct Fake(Result<Response, TransportError>);

impl Transport for Fake {
    fn get(&self, _url: &str) -> Result<Response, TransportError> {
        self.0.clone()
    }
}

fn zip() -> Vec<u8> {
    let mut zip = ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    for (name, body) in [
        (
            "hello-main/atlas-learn.json",
            r#"{ "version": 1, "name": "Hello" }"#,
        ),
        (
            "hello-main/content/a.json",
            r#"{ "version": 1, "topic": ["A"], "items": [] }"#,
        ),
    ] {
        zip.start_file(name, options).unwrap();
        zip.write_all(body.as_bytes()).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

fn ok(body: Vec<u8>) -> Fake {
    Fake(Ok(Response {
        status: 200,
        content_type: Some("application/zip".into()),
        body,
    }))
}

#[test]
fn a_link_becomes_a_study_and_names_the_repository() {
    let got = fetch(&ok(zip()), " https://github.com/Octo/Hello.git ").unwrap();
    assert_eq!(got.repo, "Octo/Hello");
    assert_eq!(got.study.manifest.name, "Hello");
    assert_eq!(got.study.files.len(), 1);
}

#[test]
fn each_stage_fails_with_its_own_kind() {
    assert_eq!(
        fetch(&ok(zip()), "https://evil.com/x/y").unwrap_err(),
        FetchError::Link(LinkError::NotGithub)
    );
    assert_eq!(
        fetch(&Fake(Err(TransportError::Offline)), "o/r").unwrap_err(),
        FetchError::Download(DownloadError::Offline)
    );
    assert_eq!(
        fetch(&ok(b"<html>".to_vec()), "o/r").unwrap_err(),
        FetchError::Archive(ArchiveError::NotZip)
    );
}

#[test]
fn errors_carry_a_code_and_params_and_a_fixed_message() {
    let err = FetchError::Archive(ArchiveError::NotText("content/a.json".into()));
    assert_eq!(err.code(), "archive_not_text");
    assert_eq!(err.params(), [("path", "content/a.json".to_string())]);
    assert_eq!(FetchError::Link(LinkError::Empty).code(), "link_empty");
    assert_eq!(
        FetchError::Download(DownloadError::NotFound).code(),
        "download_not_found"
    );
    assert!(!err.to_string().is_empty());
}

#[test]
fn tokens_are_long_and_different() {
    let (a, b) = (new_token(), new_token());
    assert_eq!(a.len(), 32);
    assert!(a.bytes().all(|b| b.is_ascii_hexdigit()));
    assert_ne!(a, b);
}
