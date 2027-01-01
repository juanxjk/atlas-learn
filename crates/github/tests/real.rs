//! Real requests to GitHub. They are ignored: they need the network, and they only read public
//! repositories. Run them by hand: `cargo test -p atlas-github --test real -- --ignored`.

use atlas_github::{DownloadError, Https, Repo, download};

fn fetch(link: &str) -> Result<Vec<u8>, DownloadError> {
    download(&Https::new(), &Repo::parse(link).unwrap())
}

#[test]
#[ignore = "needs the network"]
fn the_default_branch_downloads() {
    let zip = fetch("octocat/Hello-World").unwrap();
    assert!(zip.starts_with(b"PK"));
}

#[test]
#[ignore = "needs the network"]
fn a_branch_and_a_tag_download() {
    assert!(
        fetch("https://github.com/octocat/Hello-World/tree/master")
            .unwrap()
            .starts_with(b"PK")
    );
    assert!(
        fetch("https://github.com/rust-lang/cfg-if/tree/1.0.0")
            .unwrap()
            .starts_with(b"PK")
    );
}

#[test]
#[ignore = "needs the network"]
fn a_missing_branch_is_not_found() {
    assert_eq!(
        fetch("https://github.com/octocat/Hello-World/tree/no-such-branch").unwrap_err(),
        DownloadError::NotFound
    );
}
