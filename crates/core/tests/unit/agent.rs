use super::*;
use crate::ImportOptions;

fn create() -> ImportOptions {
    ImportOptions {
        create_topics: true,
        update_existing: false,
    }
}

#[test]
fn clean_removes_hidden_characters_and_cuts_on_characters() {
    assert_eq!(clean("a\u{202E}b\u{200B}c\n\n d\te", 50), "abc d e");
    assert_eq!(clean("  hi  ", 50), "hi");
    assert_eq!(clean("ação", 3), "açã…");
    assert_eq!(clean("abc", 3), "abc");
    assert_eq!(clean("a b", 2), "a…");
}

#[test]
fn a_loop_of_parent_topics_ends_the_walk_instead_of_growing_forever() {
    let mut db = Db::in_memory().unwrap();
    db.import(
        r#"{"version":1,"topic":["A"],"items":[{"type":"card","front":"needle","back":"b"}]}"#,
        "t",
        create(),
        1,
    )
    .unwrap();
    db.import(
            r#"{"version":1,"topic":["A","B"],"items":[{"type":"card","front":"needle two","back":"b"}]}"#,
            "t",
            create(),
            1,
        )
        .unwrap();
    // Crafted file: A's parent is B, and B's parent is A.
    db.conn
        .execute_batch("PRAGMA foreign_keys = OFF; UPDATE topics SET parent_id = 2 WHERE id = 1;")
        .unwrap();
    let found = db.search_items("needle", None, 5).unwrap();
    assert!(
        found.hits.is_empty(),
        "items in a looped topic have no path"
    );
    assert!(
        db.search_items("needle", Some(&["A".to_string()]), 5)
            .is_err()
    );
}

#[test]
fn clean_removes_tag_characters_and_selectors() {
    assert_eq!(clean("a\u{E0041}\u{FE0F}\u{061C}b", 10), "ab");
}

#[test]
fn topic_paths_nest_with_counts_and_respect_depth() {
    let mut db = Db::in_memory().unwrap();
    let json = |topic: &str, front: &str| {
        format!(
            r#"{{"version":1,"topic":{topic},"items":[{{"type":"card","front":"{front}","back":"b"}}]}}"#
        )
    };
    db.import(&json(r#"["Math","Calculus"]"#, "f1"), "t", create(), 1)
        .unwrap();
    db.import(
        &json(r#"["Math","Algebra","Groups"]"#, "f2"),
        "t",
        create(),
        1,
    )
    .unwrap();
    let all = db.topic_paths(16).unwrap();
    assert!(!all.truncated);
    let paths: Vec<_> = all.topics.iter().map(|t| t.path.join("/")).collect();
    assert_eq!(
        paths,
        [
            "Math",
            "Math/Calculus",
            "Math/Algebra",
            "Math/Algebra/Groups"
        ]
    );
    assert_eq!(all.topics[0].cards, 2);
    let shallow = db.topic_paths(1).unwrap();
    assert!(shallow.truncated);
    assert_eq!(shallow.topics.len(), 1);
}

#[test]
fn topic_paths_stop_at_the_cap_and_say_so() {
    let mut db = Db::in_memory().unwrap();
    for n in 0..(MAX_TOPICS + 5) {
        db.create_topic(None, &format!("T{n:04}")).unwrap();
    }
    let found = db.topic_paths(16).unwrap();
    assert_eq!(found.topics.len(), MAX_TOPICS);
    assert!(found.truncated);
}

#[test]
fn search_finds_text_not_field_names_and_says_when_it_cut() {
    let mut db = Db::in_memory().unwrap();
    let cards: Vec<String> = (0..25)
        .map(|n| {
            format!(r#"{{"type":"card","key":"k{n}","front":"Borrow {n}","back":"Rust checker"}}"#)
        })
        .collect();
    let json = format!(
        r#"{{"version":1,"topic":["Rust","Ownership"],"items":[{},{{"type":"note","title":"Notes","body":"ordinary"}},{{"type":"multiple_choice","prompt":"Pick","options":[{{"text":"yes","correct":true}},{{"text":"no","correct":false,"explanation":"x"}}]}}]}}"#,
        cards.join(",")
    );
    db.import(&json, "t", create(), 1).unwrap();
    db.import(
            r#"{"version":1,"topic":["Other"],"items":[{"type":"card","front":"borrow elsewhere","back":"b"}]}"#,
            "t",
            create(),
            1,
        )
        .unwrap();
    let found = db.search_items("BORROW", None, 10).unwrap();
    assert_eq!(found.hits.len(), 10);
    assert!(found.truncated);
    assert_eq!(found.hits[0].kind, "card");
    assert_eq!(found.hits[0].key.as_deref(), Some("k0"));
    assert_eq!(found.hits[0].topic, ["Rust", "Ownership"]);
    let scoped = db
        .search_items("borrow", Some(&["rust".to_string()]), 20)
        .unwrap();
    assert_eq!(scoped.hits.len(), 20);
    assert!(scoped.truncated);
    let all = db.search_items("borrow", None, 99).unwrap();
    assert_eq!(all.hits.len(), 20, "the limit is capped");
    // Words of the text only, never the names of fields, and every word must match.
    assert!(db.search_items("correct", None, 5).unwrap().hits.is_empty());
    assert!(db.search_items("front", None, 5).unwrap().hits.is_empty());
    assert_eq!(
        db.search_items("rust checker", None, 5).unwrap().hits.len(),
        5
    );
    assert_eq!(
        db.search_items("yes", None, 5).unwrap().hits[0].kind,
        "multiple_choice"
    );
    assert!(
        db.search_items("x", Some(&["Nope".to_string()]), 5)
            .is_err()
    );
}

#[test]
fn search_treats_wildcards_and_quotes_as_plain_text_and_bounds_the_query() {
    let mut db = Db::in_memory().unwrap();
    db.import(
            r#"{"version":1,"topic":["T"],"items":[{"type":"card","front":"100% of it's; fine_","back":"b"}]}"#,
            "t",
            create(),
            1,
        )
        .unwrap();
    for query in ["100%", "it's;", "fine_", "'; DROP TABLE items; --"] {
        let found = db.search_items(query, None, 5).unwrap();
        assert_eq!(
            found.hits.len(),
            usize::from(query != "'; DROP TABLE items; --"),
            "{query}"
        );
    }
    assert!(db.search_items("a_", None, 5).unwrap().hits.is_empty());
    assert!(db.search_items("", None, 5).is_err());
    assert!(
        db.search_items(&"a".repeat(MAX_QUERY + 1), None, 5)
            .is_err()
    );
    assert!(db.search_items(&"a".repeat(MAX_QUERY), None, 5).is_ok());
    assert!(db.search_items("a\u{0}b", None, 5).is_err());
    assert!(db.search_items("a\u{7}b", None, 5).is_err());
}

#[test]
fn a_snippet_is_short_clean_and_around_the_match() {
    let mut db = Db::in_memory().unwrap();
    let body = format!(
        "{} needle\u{202E} here {}",
        "x".repeat(500),
        "y".repeat(500)
    );
    let json = serde_json::json!({"version":1,"topic":["T"],"items":[{"type":"note","title":"t","body":body}]});
    db.import(&json.to_string(), "t", create(), 1).unwrap();
    let hit = &db.search_items("needle", None, 5).unwrap().hits[0];
    assert!(hit.snippet.contains("needle here"), "{}", hit.snippet);
    assert!(hit.snippet.chars().count() <= MAX_SNIPPET + 2);
    assert!(!hit.snippet.contains('\u{202E}'));
    assert!(hit.snippet.starts_with('…'));
}

#[test]
fn search_reads_a_challenge_by_title_and_prompt_and_never_its_code_or_tests() {
    let mut db = Db::in_memory().unwrap();
    db.import(
            r#"{"version":1,"topic":["T"],"items":[{"type":"challenge","key":"k","title":"Zebra","difficulty":"easy",
              "prompt":"Count stripes.","function":"startername","starter":{"lua":"function startername(n)\n-- startercomment\nend\n"},
              "tests":[{"args":["visiblearg"],"expected":"visibleexpected"},{"args":["hiddenarg"],"expected":"hiddenexpected","hidden":true}]}]}"#,
            "t",
            create(),
            1,
        )
        .unwrap();
    for query in ["zebra", "stripes"] {
        let hit = &db.search_items(query, None, 5).unwrap().hits[0];
        assert_eq!((hit.kind, hit.key.as_deref()), ("challenge", Some("k")));
    }
    for unread in [
        "startername",
        "startercomment",
        "visiblearg",
        "visibleexpected",
        "hiddenarg",
        "hiddenexpected",
    ] {
        assert!(
            db.search_items(unread, None, 5).unwrap().hits.is_empty(),
            "{unread}"
        );
    }
}

#[test]
fn search_reads_a_note_without_its_highlights() {
    let mut db = Db::in_memory().unwrap();
    db.import(
            r#"{"version":1,"topic":["T"],"items":[{"type":"note","title":"Tea","body":"A ==cup=={blue id=m7g2abcd} of tea, x == y."}]}"#,
            "t",
            create(),
            1,
        )
        .unwrap();
    for hidden in ["blue", "m7g2abcd", "id=", "=={"] {
        assert!(
            db.search_items(hidden, None, 5).unwrap().hits.is_empty(),
            "{hidden}"
        );
    }
    let hit = &db.search_items("cup of", None, 5).unwrap().hits[0];
    assert_eq!(hit.snippet, "A cup of tea, x == y.");
    // Equals signs that are not a highlight are still text.
    assert_eq!(db.search_items("x == y", None, 5).unwrap().hits.len(), 1);
}
