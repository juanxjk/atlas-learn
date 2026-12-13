use atlas_github::{LinkError, Repo};

fn repo(text: &str) -> Repo {
    Repo::parse(text).unwrap_or_else(|e| panic!("{text:?}: {e}"))
}

fn refused(text: &str) -> LinkError {
    Repo::parse(text).expect_err(text)
}

#[test]
fn the_usual_forms_are_accepted() {
    for text in [
        "owner/repo",
        "github.com/owner/repo",
        "https://github.com/owner/repo",
        "https://github.com/owner/repo/",
        "https://github.com/owner/repo.git",
        "HTTPS://GitHub.com/owner/repo",
        "  https://github.com/owner/repo\n",
    ] {
        let found = repo(text);
        assert_eq!(
            (found.owner.as_str(), found.name.as_str()),
            ("owner", "repo"),
            "{text}"
        );
        assert_eq!(found.git_ref, None);
        assert_eq!(
            found.archive_url(),
            "https://codeload.github.com/owner/repo/zip/HEAD"
        );
    }
}

#[test]
fn a_branch_or_tag_comes_from_tree() {
    let found = repo("https://github.com/o/r/tree/v1.2");
    assert_eq!(found.git_ref.as_deref(), Some("v1.2"));
    assert_eq!(
        found.archive_url(),
        "https://codeload.github.com/o/r/zip/v1.2"
    );
    assert_eq!(
        repo("o/r/tree/feature/x").git_ref.as_deref(),
        Some("feature/x")
    );
    assert_eq!(repo("o/r/tree/main/").git_ref.as_deref(), Some("main"));
}

#[test]
fn names_with_dots_dashes_and_underscores_are_accepted() {
    let found = repo("a-b/my_repo.v2-x");
    assert_eq!(found.display(), "a-b/my_repo.v2-x");
}

#[test]
fn other_hosts_schemes_and_tricks_are_refused() {
    for text in [
        "http://github.com/o/r",
        "ftp://github.com/o/r",
        "file:///etc/passwd",
        "https://gitlab.com/o/r",
        "https://evil.com/github.com/o/r",
        "https://github.com.evil.com/o/r",
        "https://user@github.com/o/r",
        "https://user:pw@github.com/o/r",
        "https://github.com:443/o/r",
        "https://127.0.0.1/o/r",
        "https://[::1]/o/r",
        "https://codeload.github.com/o/r",
        "evil.com/o/r",
        "https://owner/repo",
    ] {
        assert_eq!(refused(text), LinkError::NotGithub, "{text}");
    }
}

#[test]
fn bad_owners_are_refused() {
    assert_eq!(refused(&format!("{}/r", "a".repeat(40))), LinkError::Owner);
    assert_eq!(refused("o_o/r"), LinkError::Owner);
    assert_eq!(refused("-o/r"), LinkError::Owner);
    assert_eq!(refused("o-/r"), LinkError::Owner);
    assert_eq!(refused("o.o/r"), LinkError::NotGithub);
    assert_eq!(refused("o o/r"), LinkError::Owner);
}

#[test]
fn bad_repositories_are_refused() {
    for text in [
        "o/.", "o/..", "o/.git", "o/r%2f..", "o/r?x=1", "o/r#frag", "o/r s", "o/", "o",
    ] {
        assert_eq!(refused(text), LinkError::Repo, "{text}");
    }
    assert_eq!(refused(&format!("o/{}", "r".repeat(101))), LinkError::Repo);
}

#[test]
fn bad_refs_are_refused() {
    for text in [
        "o/r/tree/..",
        "o/r/tree/a/../b",
        "o/r/tree/a//b",
        "o/r/tree//a",
        "o/r/tree/./a",
        "o/r/tree/a%2fb",
        "o/r/tree/a b",
        "o/r/tree/a\\b",
        "o/r/tree/a..b",
    ] {
        assert_eq!(refused(text), LinkError::Ref, "{text}");
    }
    assert_eq!(
        refused(&format!("o/r/tree/{}", "a".repeat(201))),
        LinkError::Ref
    );
}

#[test]
fn anything_else_after_the_repository_is_refused() {
    for text in [
        "o/r/blob/main/README.md",
        "o/r/issues",
        "o/r/tree",
        "https://github.com/o/r/pulls/1",
        "o/r/x/y",
    ] {
        assert_eq!(refused(text), LinkError::Extra, "{text}");
    }
}

#[test]
fn an_empty_link_is_refused() {
    assert_eq!(refused(""), LinkError::Empty);
    assert_eq!(refused("   \n"), LinkError::Empty);
}

#[test]
fn the_download_address_is_always_the_fixed_host() {
    for text in ["o/r", "o/r/tree/main", "https://github.com/o/r.git"] {
        let url = repo(text).archive_url();
        assert!(
            url.starts_with("https://codeload.github.com/o/r/zip/"),
            "{url}"
        );
        assert!(!url.contains("//o") && !url.contains(".."));
    }
}

#[test]
fn every_error_has_a_code_and_a_message() {
    for error in [
        LinkError::Empty,
        LinkError::NotGithub,
        LinkError::Owner,
        LinkError::Repo,
        LinkError::Ref,
        LinkError::Extra,
    ] {
        assert!(error.code().starts_with("link_"));
        assert!(!error.to_string().is_empty());
    }
}
