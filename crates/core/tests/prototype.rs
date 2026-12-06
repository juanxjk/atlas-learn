use atlas_core::{Db, Error, ImportOptions, format};

const NOW: i64 = 1_800_000_000;
const CREATE: ImportOptions = ImportOptions {
    create_topics: true,
    update_existing: false,
};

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

#[test]
fn import_is_all_or_nothing_and_guards_topics_and_keys() {
    let mut db = Db::in_memory().unwrap();
    let missing = db.import(&question("one"), "t", ImportOptions::default(), NOW);
    assert!(matches!(missing, Err(Error::MissingTopic { .. })));
    assert!(db.is_empty().unwrap());

    assert_eq!(
        db.import(&question("one"), "t", CREATE, NOW).unwrap().added,
        1
    );
    assert_eq!(
        db.import(&question("one"), "t", CREATE, NOW)
            .unwrap()
            .unchanged,
        1
    );
    let blocked = db.import(&question("two"), "t", CREATE, NOW);
    assert!(matches!(blocked, Err(Error::ExistingKeys(_))));

    let update = ImportOptions {
        update_existing: true,
        ..CREATE
    };
    let lower = question("two").replace("Math", " math ");
    assert_eq!(db.import(&lower, "t", update, NOW).unwrap().updated, 1);
}
