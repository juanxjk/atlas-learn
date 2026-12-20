//! The `code` item: what is accepted, how it is saved, and where it never appears.

use atlas_core::format::{
    self, CodeFile, Item, MAX_CODE_BYTES, MAX_FILE_BYTES, MAX_FILE_NAME, MAX_FILES, MAX_ITEMS,
    MAX_PAYLOAD_BYTES, MAX_TEXT, MAX_TITLE,
};
use atlas_core::prompt::{self, Scope};
use atlas_core::{Db, Error, ImportOptions};
use serde_json::{Value, json};

const NOW: i64 = 1_800_000_000;
const CREATE: ImportOptions = ImportOptions {
    create_topics: true,
    update_existing: false,
};

fn file(name: &str, content: &str) -> Value {
    json!({ "name": name, "content": content })
}

fn code(files: Vec<Value>) -> Value {
    json!({ "type": "code", "key": "stack", "title": "A stack", "files": files })
}

fn payload(item: &Value) -> String {
    json!({ "version": 1, "topic": ["Code"], "items": [item] }).to_string()
}

fn errors(item: &Value) -> String {
    match format::parse(&payload(item)) {
        Err(Error::Invalid(list)) => list.join("; "),
        other => panic!("expected invalid, got {other:?}"),
    }
}

fn accepts(item: &Value) {
    if let Err(e) = format::parse(&payload(item)) {
        panic!("{:?}", e.details());
    }
}

fn item(title: &str, files: &[(&str, &str)]) -> Item {
    Item::Code {
        key: None,
        tags: vec![],
        title: title.into(),
        description: String::new(),
        files: files
            .iter()
            .map(|(name, content)| CodeFile {
                name: (*name).into(),
                content: (*content).into(),
            })
            .collect(),
    }
}

fn setup() -> (Db, i64) {
    let mut db = Db::in_memory().unwrap();
    let json = payload(&code(vec![file("stack.lua", "return {}\n")]));
    db.import(&json, "t", CREATE, NOW).unwrap();
    let topic = db.topics(NOW).unwrap()[0].id;
    (db, topic)
}

#[test]
fn the_example_and_limits_in_the_agent_prompt_are_right() {
    let prompt = prompt::text(Scope::Code);
    let start = prompt.find("{ \"type\": \"code\", \"key\"").unwrap();
    let mut values = serde_json::Deserializer::from_str(&prompt[start..]).into_iter::<Value>();
    accepts(&values.next().unwrap().unwrap());
    for stated in [
        format!("at most {MAX_TITLE} characters"),
        format!("1 to {MAX_FILES} files"),
        format!("at most {MAX_FILE_NAME} characters"),
        format!("at most {MAX_FILE_BYTES} bytes"),
        format!("at most {MAX_CODE_BYTES} bytes"),
        format!("at most {MAX_ITEMS} items and {MAX_PAYLOAD_BYTES} bytes"),
        format!("\"description\" is at most {MAX_TEXT} characters"),
    ] {
        assert!(prompt.contains(&stated), "{stated}");
    }
}

#[test]
fn accepts_ordinary_names_and_empty_files() {
    for name in [
        "a.lua",
        "Makefile",
        ".env",
        "my file (1).js",
        "ação.py",
        "<img onerror=x>.js",
        "a..b",
        "[...slug].js",
    ] {
        accepts(&code(vec![file(name, "")]));
    }
    // Hostile code is only text.
    accepts(&code(vec![file("a.html", "<script>alert(1)</script>")]));
}

#[test]
fn refuses_names_that_look_like_paths_or_disguise_themselves() {
    for name in [
        "",
        " ",
        " a",
        "a ",
        ".",
        "..",
        "../a",
        "/etc/passwd",
        "src/a.js",
        "C:\\a",
        "a\nb",
        "a\tb",
        "a\u{0}",
        "a\u{202e}txt.exe",
        "a\u{2066}b",
        "a\u{2028}b",
    ] {
        let found = errors(&code(vec![file(name, "x")]));
        assert!(found.contains("files[0].name"), "{name:?}: {found}");
    }
}

#[test]
fn refuses_names_with_invisible_formatting_characters() {
    for c in [
        '\u{ad}',
        '\u{61c}',
        '\u{180e}',
        '\u{200b}',
        '\u{200c}',
        '\u{200d}',
        '\u{200e}',
        '\u{202a}',
        '\u{2060}',
        '\u{2064}',
        '\u{2069}',
        '\u{feff}',
        '\u{fff9}',
        '\u{e0041}',
    ] {
        let found = errors(&code(vec![file(&format!("a{c}.js"), "x")]));
        assert!(
            found.contains("files[0].name: contains an invisible formatting character"),
            "{c:?}: {found}"
        );
    }
    // Two names that look the same cannot both be given.
    let found = errors(&code(vec![file("a.js", "x"), file("a\u{200b}.js", "y")]));
    assert!(found.contains("files[1].name"), "{found}");
    // Visible marks that join or shape letters are fine.
    accepts(&code(vec![file("नमस्ते.py", ""), file("日本.rs", "")]));
}

#[test]
fn the_agent_prompt_states_the_name_rules() {
    let prompt = prompt::text(Scope::Code);
    for rule in [
        "no control characters",
        "invisible ones",
        "zero-width spaces",
    ] {
        assert!(prompt.contains(rule), "{rule}");
    }
}

#[test]
fn names_are_unique_after_normalizing_and_ignoring_case() {
    for (a, b) in [("a.js", "a.js"), ("a.js", "A.JS"), ("\u{e9}", "e\u{301}")] {
        let found = errors(&code(vec![file(a, "x"), file(b, "y")]));
        assert!(found.contains("repeats the name"), "{a:?} {b:?}: {found}");
    }
}

#[test]
fn limits_hold_at_and_just_over_the_maximum() {
    let many = |n: usize| code((0..n).map(|i| file(&format!("{i}.txt"), "x")).collect());
    accepts(&many(MAX_FILES));
    assert!(errors(&many(MAX_FILES + 1)).contains("1 to 20 files"));
    assert!(errors(&many(0)).contains("1 to 20 files"));

    accepts(&code(vec![file(&"n".repeat(MAX_FILE_NAME), "")]));
    assert!(errors(&code(vec![file(&"n".repeat(MAX_FILE_NAME + 1), "")])).contains("too long"));

    let full = "a".repeat(MAX_FILE_BYTES);
    accepts(&code(vec![file("a", &full)]));
    assert!(errors(&code(vec![file("a", &format!("{full}a"))])).contains("larger than"));
    // The limit counts bytes, not characters.
    let wide = "\u{e9}".repeat(MAX_FILE_BYTES / 2 + 1);
    assert!(errors(&code(vec![file("a", &wide)])).contains("larger than"));

    let five: Vec<Value> = (0..MAX_CODE_BYTES / MAX_FILE_BYTES)
        .map(|i| file(&i.to_string(), &full))
        .collect();
    accepts(&code(five.clone()));
    let over = [five, vec![file("one-more", "a")]].concat();
    assert!(errors(&code(over)).contains("together"));

    let mut long = code(vec![file("a", "x")]);
    long["title"] = "t".repeat(MAX_TITLE + 1).into();
    long["description"] = "d".repeat(MAX_TEXT + 1).into();
    let found = errors(&long);
    assert!(found.contains("title: is too long"), "{found}");
    assert!(found.contains("description: is too long"), "{found}");
}

#[test]
fn refuses_control_characters_unknown_fields_and_missing_parts() {
    assert!(errors(&code(vec![file("a", "bell\u{7}")])).contains("control character"));
    let extra = code(vec![json!({ "name": "a", "content": "", "path": "/tmp" })]);
    assert!(errors(&extra).contains("unknown field"));
    assert!(errors(&code(vec![json!({ "name": "a" })])).contains("content"));
    let mut untitled = code(vec![file("a", "")]);
    untitled["title"] = " ".into();
    assert!(errors(&untitled).contains("title: must not be empty"));
}

#[test]
fn creates_reads_and_saves_revisions() {
    let (mut db, topic) = setup();
    let mut new = item("Mine", &[("a.js", "1"), ("b.js", "2")]);
    if let Item::Code { key, .. } = &mut new {
        *key = Some("stack".into());
    }
    // A key sent by the caller is dropped, so it cannot clash with the imported one.
    let id = db.create_code(topic, new, NOW).unwrap();
    assert_eq!(db.code_item(id).unwrap().content.key(), None);

    let edited = item("Mine", &[("b.js", "changed")]);
    assert_eq!(db.update_item(id, 1, edited.clone(), NOW).unwrap(), 2);
    // The same content adds no revision, and an old revision cannot be saved over.
    assert_eq!(db.update_item(id, 2, edited.clone(), NOW).unwrap(), 2);
    assert!(db.update_item(id, 1, edited, NOW).is_err());
    let Item::Code { files, .. } = db.code_item(id).unwrap().content else {
        panic!("not code")
    };
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].content, "changed");

    // The imported item keeps its key through an edit.
    let imported = db.items(topic).unwrap()[0].id;
    db.update_item(imported, 1, item("New", &[("a", "")]), NOW)
        .unwrap();
    assert_eq!(db.code_item(imported).unwrap().content.key(), Some("stack"));
}

#[test]
fn bad_saves_change_nothing() {
    let (mut db, topic) = setup();
    let id = db.items(topic).unwrap()[0].id;
    let bad = item("x", &[("ok", ""), ("../no", "")]);
    match db.update_item(id, 1, bad.clone(), NOW) {
        Err(Error::Invalid(list)) => assert!(list[0].starts_with("file 2.name:"), "{list:?}"),
        other => panic!("{other:?}"),
    }
    assert!(matches!(
        db.create_code(topic, bad, NOW),
        Err(Error::Invalid(_))
    ));
    let note = Item::Note {
        key: None,
        tags: vec![],
        title: "t".into(),
        body: "b".into(),
    };
    assert!(db.create_code(topic, note, NOW).is_err());
    assert!(db.create_code(9_999, item("x", &[("a", "")]), NOW).is_err());
    assert_eq!(db.items(topic).unwrap().len(), 1);
    assert_eq!(db.code_item(id).unwrap().revision, 1);

    let other = db.create_note(topic, "n", "b", vec![], NOW).unwrap();
    assert!(db.code_item(other).is_err(), "a note is not code");
    assert!(
        db.update_item(other, 1, item("x", &[("a", "")]), NOW)
            .is_err()
    );
}

#[test]
fn is_listed_without_contents_and_never_drilled_or_examined() {
    let (mut db, topic) = setup();
    let listed = db.listed_items(topic).unwrap();
    assert_eq!(
        listed[0].content,
        json!({ "type": "code", "title": "A stack", "description": "",
                "tags": [], "files": ["stack.lua"] })
    );
    let tree = db.topics(NOW).unwrap();
    assert_eq!((tree[0].code, tree[0].due), (1, 0));
    assert!(db.drill(topic, NOW).unwrap().is_empty());
    assert!(db.start_exam(&[topic], 5, NOW).is_err());
    let id = db.items(topic).unwrap()[0].id;
    assert!(db.answer_card(id, true, 1, NOW).is_err());
}

#[test]
fn moves_with_its_topic_and_survives_a_key_clash() {
    let (mut db, topic) = setup();
    let other = db.create_topic(None, "Other").unwrap();
    let json = payload(&code(vec![file("other.lua", "")])).replace("\"Code\"", "\"Other\"");
    db.import(&json, "t", CREATE, NOW).unwrap();
    let report = db.merge_topic(topic, other, NOW).unwrap();
    assert_eq!(report.renamed_keys, ["stack -> stack-2"]);
    assert_eq!(db.items(other).unwrap().len(), 2);
}

#[test]
fn deleting_a_topic_that_holds_code_needs_a_destination() {
    let (mut db, topic) = setup();
    assert!(db.delete_topic(topic, None, NOW).is_err());
    assert_eq!(db.items(topic).unwrap().len(), 1);
}

#[test]
fn counts_repeats_as_the_topic_changes_during_an_import() {
    let (mut db, _) = setup();
    let keyed = |key: &str, content: &str| {
        let mut item = code(vec![file("a", content)]);
        item["key"] = key.into();
        item
    };
    let json =
        |items: &[Value]| json!({ "version": 1, "topic": ["Code"], "items": items }).to_string();
    let update = ImportOptions {
        create_topics: false,
        update_existing: true,
    };
    let mut keyless = keyed("x", "same");
    keyless.as_object_mut().unwrap().remove("key");

    // Within one file, and against what is stored, whatever the keys.
    let first = [keyless.clone(), keyless.clone(), keyed("one", "same")];
    assert_eq!(
        db.import(&json(&first), "t", CREATE, NOW)
            .unwrap()
            .duplicates,
        2
    );
    assert_eq!(
        db.import(&json(&first[..1]), "t", CREATE, NOW)
            .unwrap()
            .duplicates,
        1
    );

    // An update changes what counts as a repeat from then on.
    db.import(&json(&[keyed("two", "old")]), "t", CREATE, NOW)
        .unwrap();
    let items = [
        keyed("three", "unrelated"),
        keyed("two", "new"),
        keyed("four", "old"),
        keyed("five", "new"),
    ];
    let report = db.import(&json(&items), "t", update, NOW).unwrap();
    assert_eq!((report.updated, report.duplicates), (1, 1));
}

#[test]
fn refuses_an_oversized_payload_before_reading_it() {
    let json = payload(&code(vec![file("a", "x")]));
    // Trailing spaces are still valid JSON, so only the size differs.
    let sized = |n: usize| format!("{json}{}", " ".repeat(n - json.len()));
    assert!(format::parse(&sized(MAX_PAYLOAD_BYTES)).is_ok());
    for over in [
        sized(MAX_PAYLOAD_BYTES + 1),
        "{".repeat(MAX_PAYLOAD_BYTES + 1),
    ] {
        let found = format::parse(&over).unwrap_err().details().join("; ");
        assert!(found.contains("larger than"), "{found}");
    }
}

#[test]
fn keeps_file_contents_exactly_as_written() {
    // Decomposed accents and characters that NFC would replace.
    let written = "s = \"e\u{301} \u{212b} \u{f900}\"\r\n\tend\n";
    let (mut db, topic) = setup();
    let id = db
        .create_code(topic, item("t\u{65}\u{301}", &[("a", written)]), NOW)
        .unwrap();
    let Item::Code { title, files, .. } = db.code_item(id).unwrap().content else {
        panic!("not code")
    };
    assert_eq!(files[0].content, written);
    assert_eq!(title, "t\u{e9}");
}

#[test]
fn code_may_hold_form_feeds_and_is_not_told_about_formulas() {
    accepts(&code(vec![file("a.c", "one\n\u{c}\ntwo\n")]));
    let found = errors(&code(vec![file("a", "bell\u{7}")]));
    assert!(
        found.ends_with("content: contains a control character"),
        "{found}"
    );
}

#[test]
fn lists_file_names_in_order_whatever_they_hold() {
    let (mut db, topic) = setup();
    let names = ["z \"q\".js", "{\"a\":1}", "[1]", "ação.py", "a"];
    let files: Vec<(&str, &str)> = names.iter().map(|n| (*n, "secret")).collect();
    db.create_code(topic, item("t", &files), NOW).unwrap();
    let listed = db.listed_items(topic).unwrap();
    assert_eq!(listed[1].content["files"], json!(names));
}

/// Imports one code item with the given batch source and returns its id.
fn imported_from(db: &mut Db, source: &str) -> i64 {
    let key = source.replace(|c: char| !c.is_ascii_alphanumeric(), "-");
    let json =
        payload(&code(vec![file("a.lua", "return 1")])).replace("\"stack\"", &format!("\"{key}\""));
    db.import(&json, source, CREATE, NOW).unwrap();
    let topic = db.topics(NOW).unwrap()[0].id;
    db.items(topic)
        .unwrap()
        .iter()
        .find(|i| i.content.key() == Some(key.as_str()))
        .unwrap()
        .id
}

#[test]
fn code_item_own_is_true_only_for_code_made_in_the_app() {
    let (mut db, topic) = setup();
    let made = db
        .create_code(topic, item("Mine", &[("a.lua", "x")]), NOW)
        .unwrap();
    assert!(db.code_item(made).unwrap().own);
    db.update_item(made, 1, item("Mine", &[("a.lua", "y")]), NOW)
        .unwrap();
    assert!(
        db.code_item(made).unwrap().own,
        "an edit of own code stays own"
    );

    for source in ["seed", "github", "app", "mcp:x", "foo"] {
        let id = imported_from(&mut db, source);
        assert!(!db.code_item(id).unwrap().own, "{source}");
    }
}

#[test]
fn editing_imported_code_does_not_make_it_own() {
    let (mut db, _) = setup();
    let id = imported_from(&mut db, "github");
    db.update_item(id, 1, item("Edited", &[("a.lua", "changed")]), NOW)
        .unwrap();
    let got = db.code_item(id).unwrap();
    assert_eq!(got.revision, 2);
    assert!(!got.own);
}

#[test]
fn code_item_own_is_false_without_a_revision_row_and_never_fails() {
    let path = std::env::temp_dir().join(format!("atlas-own-{}.db", std::process::id()));
    let _ = std::fs::remove_file(&path);
    let mut db = Db::open(&path).unwrap();
    let json = payload(&code(vec![file("a.lua", "x")]));
    db.import(&json, "t", CREATE, NOW).unwrap();
    let topic = db.topics(NOW).unwrap()[0].id;
    let id = db
        .create_code(topic, item("Mine", &[("a.lua", "x")]), NOW)
        .unwrap();
    assert!(db.code_item(id).unwrap().own);
    rusqlite::Connection::open(&path)
        .unwrap()
        .execute("DELETE FROM item_revisions WHERE item_id = ?1", [id])
        .unwrap();
    assert!(!db.code_item(id).unwrap().own);
    drop(db);
    let _ = std::fs::remove_file(&path);
}

#[test]
fn code_item_own_needs_revision_one_from_the_app() {
    let path = std::env::temp_dir().join(format!("atlas-own1-{}.db", std::process::id()));
    let _ = std::fs::remove_file(&path);
    let mut db = Db::open(&path).unwrap();
    let json = payload(&code(vec![file("a.lua", "x")]));
    db.import(&json, "github", CREATE, NOW).unwrap();
    let topic = db.topics(NOW).unwrap()[0].id;
    let id = db.items(topic).unwrap()[0].id;
    db.update_item(id, 1, item("Edited", &[("a.lua", "y")]), NOW)
        .unwrap();
    // Revision 1 (the import) goes missing: the edit left at revision 2 must not make the item the user's.
    rusqlite::Connection::open(&path)
        .unwrap()
        .execute(
            "DELETE FROM item_revisions WHERE item_id = ?1 AND revision = 1",
            [id],
        )
        .unwrap();
    assert!(!db.code_item(id).unwrap().own);
    drop(db);
    let _ = std::fs::remove_file(&path);
}

#[test]
fn an_import_cannot_use_the_source_of_the_users_own_edits() {
    let (mut db, _) = setup();
    let json = payload(&code(vec![file("a.lua", "x")])).replace("\"stack\"", "\"other\"");
    assert!(matches!(
        db.import(&json, "edit", CREATE, NOW),
        Err(Error::Rejected(_))
    ));
    assert!(db.import(&json, "app", CREATE, NOW).is_ok());
}
