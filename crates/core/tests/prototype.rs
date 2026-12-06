use atlas_core::{Error, format};

fn question(answer: &str) -> String {
    format!(
        r#"{{"version":1,"topic":["Math"],"items":[{{"type":"multiple_choice","key":"k","prompt":"{answer}?",
        "options":[{{"text":"a","correct":true}},{{"text":"b","correct":false,"explanation":"no"}}]}}]}}"#
    )
}

fn errors(json: &str) -> String {
    match format::parse(json) {
        Err(Error::Invalid(list)) => list.join("; "),
        other => panic!("expected invalid, got {other:?}"),
    }
}

#[test]
fn rejects_each_broken_rule() {
    let ok = question("q");
    assert!(format::parse(&ok).is_ok());
    for (from, to, expected) in [
        (r#""version":1"#, r#""version":2"#, "version"),
        (r#"["Math"]"#, "[]", "topic"),
        (r#"["Math"]"#, r#"[" "]"#, "must not be empty"),
        (r#""key":"k""#, r#""key":"k","extra":1"#, "unknown field"),
        (
            r#""correct":true"#,
            r#""correct":false"#,
            "exactly one correct",
        ),
        (r#","explanation":"no""#, "", "needs an explanation"),
        (
            r#""type":"multiple_choice""#,
            r#""type":"essay""#,
            "unknown variant",
        ),
        ("q?", r"\frac", "control character"),
    ] {
        let found = errors(&ok.replace(from, to));
        assert!(found.contains(expected), "{to}: {found}");
    }
}
