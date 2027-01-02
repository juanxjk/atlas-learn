use super::*;

#[test]
fn error_code_is_stable_and_unique_for_every_variant() {
    let errors = [
        Error::Invalid(vec![]),
        Error::MissingTopic {
            path: "a/b".into(),
            similar: vec![],
        },
        Error::ExistingKeys(vec![]),
        Error::Rejected("x".into()),
        Error::Io(std::io::Error::other("x")),
        Error::Sql(rusqlite::Error::InvalidQuery),
        Error::Json(serde_json::from_str::<u8>("x").unwrap_err()),
        Error::Scheduling("x".into()),
        Error::PromptOption("language"),
        Error::Changed,
        Error::Trashed,
        Error::NewerFormat(2),
        Error::NotJson {
            line: 1,
            column: 1,
            copied_from_chat: false,
        },
        Error::NotJson {
            line: 1,
            column: 1,
            copied_from_chat: true,
        },
    ];
    let codes: Vec<_> = errors.iter().map(Error::code).collect();
    let mut unique = codes.clone();
    unique.sort_unstable();
    unique.dedup();
    assert_eq!(
        unique.len(),
        codes.len(),
        "two errors share a code: {codes:?}"
    );
    assert!(
        codes
            .iter()
            .all(|c| c.chars().all(|ch| ch.is_ascii_lowercase() || ch == '_'))
    );
}

#[test]
fn error_code_params_carry_what_the_message_needs() {
    let missing = Error::MissingTopic {
        path: "math/algebra".into(),
        similar: vec![],
    };
    assert_eq!(missing.params(), vec![("path", "math/algebra".to_string())]);
    assert!(Error::Invalid(vec![]).params().is_empty());
}
