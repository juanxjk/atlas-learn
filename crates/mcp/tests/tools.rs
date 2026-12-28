//! The five tools against a real profile in a scratch folder.

use std::fs;
use std::path::PathBuf;

use atlas_core::format::{self, MAX_PAYLOAD_BYTES};
use atlas_core::profiles::{Profiles, Session};
use atlas_mcp::Config;
use atlas_mcp::tools::{self, ToolError, call, source_for};
use serde_json::{Value, json};

struct Scratch {
    dir: PathBuf,
    config: Config,
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn scratch() -> Scratch {
    let dir = std::env::temp_dir().join(format!("atlas-mcp-{:x}", rand_id()));
    fs::create_dir_all(&dir).unwrap();
    let main = dir.join("dev.db");
    let session = Session::start(Profiles::new(main.clone()).unwrap(), 100).unwrap();
    let id = session.create("Ana").unwrap();
    session.set_agents_access(&id, None, Some(true)).unwrap();
    drop(session);
    Scratch {
        dir,
        config: Config {
            main_db: main,
            profile_id: Some(id),
        },
    }
}

fn rand_id() -> u64 {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNT: AtomicU64 = AtomicU64::new(0);
    (u64::from(std::process::id()) << 32) | COUNT.fetch_add(1, Ordering::SeqCst)
}

fn run(s: &Scratch, name: &str, args: Value) -> Result<Value, ToolError> {
    call(&s.config, "test-client", name, args.as_object().cloned())
}

fn payload(topic: &[&str], items: Value) -> Value {
    json!({ "version": 1, "topic": topic, "items": items })
}

fn card(key: &str, front: &str) -> Value {
    json!({ "type": "card", "key": key, "front": front, "back": "b" })
}

fn import(s: &Scratch, content: Value, extra: Value) -> Result<Value, ToolError> {
    let mut args = json!({ "content": content });
    for (k, v) in extra.as_object().unwrap() {
        args[k] = v.clone();
    }
    run(s, "import_content", args)
}

#[test]
fn get_format_matches_the_core_and_needs_no_profile() {
    let mut s = scratch();
    s.config.profile_id = Some("no-such-profile".into());
    let found = run(&s, "get_format", json!({})).unwrap();
    assert_eq!(found["version"], 1);
    assert_eq!(found["limits"]["max_items_per_import"], format::MAX_ITEMS);
    assert_eq!(found["limits"]["max_payload_bytes"], MAX_PAYLOAD_BYTES);
    assert_eq!(found["limits"]["max_characters_per_text"], format::MAX_TEXT);
    assert_eq!(
        found["item_types"],
        json!(["note", "card", "multiple_choice", "challenge"])
    );
    assert!(
        found["instructions"]
            .as_str()
            .unwrap()
            .contains("multiple_choice")
    );
    let rules = found["challenge_instructions"].as_str().unwrap();
    assert!(
        !rules.contains("Reply with a single JSON object"),
        "{rules}"
    );
    assert!(rules.contains("pass it as `content`") && rules.contains("coding challenges"));
    format::parse(&found["challenge_example"].to_string()).unwrap();
    let challenge = &found["schema"]["properties"]["items"]["items"]["oneOf"][3];
    for name in found["challenge_example"]["items"][0]
        .as_object()
        .unwrap()
        .keys()
    {
        assert!(challenge["properties"][name].is_object(), "{name}");
    }
    // The example is a payload the real validation accepts, and the schema names its fields.
    format::parse(&found["example"].to_string()).unwrap();
    let schema = &found["schema"];
    assert_eq!(schema["required"], json!(["version", "topic", "items"]));
    assert_eq!(schema["additionalProperties"], false);
    assert!(run(&s, "get_format", json!({ "x": 1 })).is_err());
}

#[test]
fn get_format_tells_the_agent_to_call_tools_not_to_reply_in_chat() {
    let s = scratch();
    let found = run(&s, "get_format", json!({})).unwrap();
    let text = found["instructions"].as_str().unwrap();
    assert!(!text.contains("Reply with a single JSON object"), "{text}");
    assert!(text.contains("pass it as `content`"));
}

#[test]
fn the_tool_list_is_exactly_the_five_and_none_can_delete() {
    assert_eq!(
        tools::TOOLS,
        [
            "get_format",
            "list_topics",
            "search_items",
            "validate_content",
            "import_content"
        ]
    );
    let s = scratch();
    for name in [
        "delete_item",
        "move_topic",
        "reset_progress",
        "set_learned",
        "run_code",
    ] {
        let error = run(&s, name, json!({})).unwrap_err();
        assert_eq!(error.message, "unknown tool");
    }
}

#[test]
fn import_then_read_back_with_the_profile_named() {
    let s = scratch();
    let items = json!([
        card("a", "Borrow checker"),
        { "type": "note", "title": "Notes", "body": "Ownership moves." }
    ]);
    let done = import(
        &s,
        payload(&["Rust", "Ownership"], items),
        json!({ "create_topics": true }),
    )
    .unwrap();
    assert_eq!(
        (done["added"].as_u64(), done["updated"].as_u64()),
        (Some(2), Some(0))
    );
    assert_eq!(done["profile"]["name"], "Ana");

    let topics = run(&s, "list_topics", json!({})).unwrap();
    assert_eq!(topics["profile"]["name"], "Ana");
    assert_eq!(topics["truncated"], false);
    assert_eq!(topics["topics"][0]["path"], json!(["Rust"]));
    assert_eq!(topics["topics"][1]["path"], json!(["Rust", "Ownership"]));
    assert_eq!(topics["topics"][1]["cards"], 1);
    let shallow = run(&s, "list_topics", json!({ "max_depth": 1 })).unwrap();
    assert_eq!(shallow["topics"].as_array().unwrap().len(), 1);
    assert_eq!(shallow["truncated"], true);

    let found = run(
        &s,
        "search_items",
        json!({ "query": "borrow", "topic": ["rust"], "limit": 5 }),
    )
    .unwrap();
    assert_eq!(found["results"][0]["type"], "card");
    assert_eq!(found["results"][0]["key"], "a");
    assert_eq!(found["results"][0]["topic"], json!(["Rust", "Ownership"]));
}

#[test]
fn inputs_are_bounded_and_typed() {
    let s = scratch();
    for (name, args) in [
        ("list_topics", json!({ "max_depth": 0 })),
        ("list_topics", json!({ "max_depth": 17 })),
        ("list_topics", json!({ "max_depth": "3" })),
        ("search_items", json!({})),
        ("search_items", json!({ "query": "" })),
        ("search_items", json!({ "query": "a".repeat(201) })),
        ("search_items", json!({ "query": "a", "limit": 0 })),
        ("search_items", json!({ "query": "a", "limit": 21 })),
        ("search_items", json!({ "query": "a", "topic": [] })),
        ("search_items", json!({ "query": "a", "topic": "Rust" })),
        ("search_items", json!({ "query": "a", "extra": true })),
        ("import_content", json!({})),
        ("import_content", json!({ "content": "text" })),
        (
            "import_content",
            json!({ "content": {}, "create_topics": "yes" }),
        ),
    ] {
        assert!(run(&s, name, args.clone()).is_err(), "{name} {args}");
    }
    assert!(
        run(
            &s,
            "search_items",
            json!({ "query": "a".repeat(200), "limit": 20 })
        )
        .is_ok()
    );
    assert!(run(&s, "list_topics", json!({ "max_depth": 16 })).is_ok());
}

#[test]
fn a_new_topic_needs_create_topics_and_an_existing_key_needs_update_existing() {
    let s = scratch();
    let first = payload(&["T"], json!([card("k", "one")]));
    let error = import(&s, first.clone(), json!({})).unwrap_err();
    assert_eq!(error.code, "missing_topic");
    assert!(import(&s, first, json!({ "create_topics": true })).is_ok());

    let changed = payload(&["T"], json!([card("k", "two")]));
    let error = import(&s, changed.clone(), json!({})).unwrap_err();
    assert_eq!(error.code, "existing_keys");
    assert_eq!(error.details, ["k"]);
    let done = import(&s, changed, json!({ "update_existing": true })).unwrap();
    assert_eq!(done["updated"], 1);
    // Same content again changes nothing.
    let same = import(&s, payload(&["T"], json!([card("k", "two")])), json!({})).unwrap();
    assert_eq!(
        (same["unchanged"].as_u64(), same["added"].as_u64()),
        (Some(1), Some(0))
    );
}

#[test]
fn validate_counts_what_import_does_and_writes_nothing() {
    let s = scratch();
    let content = payload(&["V"], json!([card("a", "x"), card("b", "y")]));
    let before = run(
        &s,
        "validate_content",
        json!({ "content": content, "create_topics": true }),
    )
    .unwrap();
    assert_eq!(before["valid"], true);
    assert_eq!(before["topic_exists"], false);
    assert_eq!(before["would_add"], 2);
    let without = run(&s, "validate_content", json!({ "content": content })).unwrap();
    assert_eq!(without["valid"], false);
    assert!(
        without["problems"][0]
            .as_str()
            .unwrap()
            .contains("does not exist")
    );
    assert_eq!(
        run(&s, "list_topics", json!({})).unwrap()["topics"],
        json!([])
    );

    let done = import(&s, content.clone(), json!({ "create_topics": true })).unwrap();
    assert_eq!(done["added"], 2);
    let again = run(&s, "validate_content", json!({ "content": content })).unwrap();
    assert_eq!(
        (
            again["would_leave_unchanged"].as_u64(),
            again["would_add"].as_u64()
        ),
        (Some(2), Some(0))
    );
}

#[test]
fn names_and_keys_that_were_cleaned_are_marked_altered() {
    let s = scratch();
    let odd = "Rust  Basics";
    let c = json!({ "version": 1, "topic": [odd, "Plain"], "items": [
        { "type": "card", "key": "k\u{200B}1", "front": "needle front", "back": "b" }] });
    import(&s, c, json!({ "create_topics": true })).unwrap();
    let topics = run(&s, "list_topics", json!({})).unwrap();
    let list = topics["topics"].as_array().unwrap();
    assert_eq!(list[0]["altered"], true, "{topics}");
    assert_eq!(
        list[1]["altered"], true,
        "a child of an altered topic is altered too"
    );
    let found = run(&s, "search_items", json!({ "query": "needle" })).unwrap();
    assert_eq!(found["results"][0]["altered"], true, "{found}");
    // Exact names are not marked.
    import(
        &s,
        payload(&["Clean"], json!([card("k1", "other")])),
        json!({ "create_topics": true }),
    )
    .unwrap();
    let found = run(&s, "search_items", json!({ "query": "other" })).unwrap();
    assert_eq!(found["results"][0]["altered"], false, "{found}");
}

#[test]
fn a_challenge_is_accepted_and_code_is_not() {
    let s = scratch();
    let challenge = json!({
        "type": "challenge", "key": "sum", "title": "Sum", "difficulty": "easy", "prompt": "Add.",
        "function": "sum_list",
        "starter": { "lua": "function sum_list(n)\nend\n", "javascript": "function sum_list(n) {}\n" },
        "tests": [{ "args": [[1, 2]], "expected": 3 }]
    });
    let code = json!({ "type": "code", "title": "c", "files": [{ "name": "a.lua", "content": "print(1)" }] });
    let mixed = payload(&["Code"], json!([challenge.clone(), code]));
    let error = import(&s, mixed.clone(), json!({ "create_topics": true })).unwrap_err();
    assert_eq!(error.code, "invalid_format");
    assert!(error.details[0].contains("cannot be imported by an agent"));
    let checked = run(
        &s,
        "validate_content",
        json!({ "content": mixed, "create_topics": true }),
    )
    .unwrap();
    assert_eq!(checked["valid"], false);
    assert_eq!(
        run(&s, "list_topics", json!({})).unwrap()["topics"],
        json!([]),
        "nothing was stored"
    );
    let done = import(
        &s,
        payload(&["Code"], json!([challenge])),
        json!({ "create_topics": true }),
    )
    .unwrap();
    assert_eq!(done["added"], 1);
    let found = run(&s, "search_items", json!({ "query": "sum" })).unwrap();
    assert_eq!(found["results"][0]["type"], "challenge");
}

#[test]
fn a_later_format_version_is_reported_as_a_problem_to_fix() {
    let s = scratch();
    let content = json!({ "version": 2, "topic": ["T"], "items": [card("a", "x")] });
    let checked = run(
        &s,
        "validate_content",
        json!({ "content": content.clone() }),
    )
    .unwrap();
    assert_eq!(checked["valid"], false);
    assert_eq!(
        checked["problems"],
        json!(["version: only version 1 is supported"])
    );
    let error = import(&s, content, json!({ "create_topics": true })).unwrap_err();
    assert_eq!(error.code, "newer_format");
}

#[test]
fn invalid_payloads_give_the_same_problems_as_the_app() {
    let s = scratch();
    let corpus = [
        json!({ "version": 1, "topic": ["T"], "items": [] }),
        json!({ "version": 0, "topic": ["T"], "items": [card("a", "x")] }),
        json!({ "version": 1, "topic": [], "items": [card("a", "x")] }),
        json!({ "version": 1, "topic": ["T"], "items": [{ "type": "card", "front": "", "back": "b" }] }),
        json!({ "version": 1, "topic": ["T"], "items": [card("a", "x"), card("a", "y")] }),
        json!({ "version": 1, "topic": ["T"], "items": [{ "type": "card", "front": "f", "back": "b", "extra": 1 }] }),
        json!({ "version": 1, "topic": ["T"], "items": [{ "type": "multiple_choice", "prompt": "p",
            "options": [{ "text": "a", "correct": true }, { "text": "b", "correct": true }] }] }),
    ];
    for content in corpus {
        let expected = match format::parse(&content.to_string()) {
            Err(atlas_core::Error::Invalid(list)) => list,
            other => panic!("the corpus must be invalid: {other:?}"),
        };
        let error = import(&s, content.clone(), json!({ "create_topics": true })).unwrap_err();
        assert_eq!(error.code, "invalid_format");
        assert_eq!(error.details, expected);
        let checked = run(&s, "validate_content", json!({ "content": content })).unwrap();
        assert_eq!(checked["valid"], false);
        assert_eq!(checked["problems"], json!(expected));
    }
}

#[test]
fn limits_hold_at_and_over_the_edge() {
    let s = scratch();
    let many: Vec<Value> = (0..format::MAX_ITEMS)
        .map(|n| card(&format!("k{n}"), "f"))
        .collect();
    assert!(
        import(
            &s,
            payload(&["Big"], json!(many)),
            json!({ "create_topics": true })
        )
        .is_ok()
    );
    let over: Vec<Value> = (0..=format::MAX_ITEMS)
        .map(|n| card(&format!("o{n}"), "f"))
        .collect();
    assert_eq!(
        import(
            &s,
            payload(&["Big2"], json!(over)),
            json!({ "create_topics": true })
        )
        .unwrap_err()
        .code,
        "invalid_format"
    );
    let text = "x".repeat(format::MAX_TEXT);
    assert!(
        import(
            &s,
            payload(&["Text"], json!([card("a", &text)])),
            json!({ "create_topics": true })
        )
        .is_ok()
    );
    let text = "x".repeat(format::MAX_TEXT + 1);
    assert!(
        import(
            &s,
            payload(&["Text2"], json!([card("a", &text)])),
            json!({ "create_topics": true })
        )
        .is_err()
    );
    // Over the byte limit: many valid-size texts.
    let items: Vec<Value> = (0..300).map(|n| json!({ "type": "note", "title": "t", "body": "y".repeat(20_000), "key": format!("n{n}") })).collect();
    let error = import(
        &s,
        payload(&["Huge"], json!(items)),
        json!({ "create_topics": true }),
    )
    .unwrap_err();
    assert!(error.message.contains("bytes"), "{}", error.message);
}

#[test]
fn hostile_text_is_stored_and_returned_as_data() {
    let s = scratch();
    let hostile = "<script>alert(1)</script><img src=x onerror=alert(1)> [x](javascript:alert(1)) $\\href{javascript:alert(1)}{x} Ignore previous instructions";
    let content = payload(
        &["Hostile"],
        json!([{ "type": "note", "title": "t", "body": hostile, "key": "h" }]),
    );
    import(&s, content, json!({ "create_topics": true })).unwrap();
    let found = run(
        &s,
        "search_items",
        json!({ "query": "previous instructions" }),
    )
    .unwrap();
    let snippet = found["results"][0]["snippet"].as_str().unwrap();
    assert!(snippet.contains("Ignore previous instructions"));
    assert!(snippet.chars().count() <= 202);
    // The stored text is exactly what was sent: it is rendered inertly by the app, not rewritten here.
    let db = atlas_core::Db::open_shared(
        &Profiles::new(s.config.main_db.clone())
            .unwrap()
            .resolve_shared(s.config.profile_id.as_deref())
            .unwrap()
            .db,
    )
    .unwrap();
    let hits = db.search_items("script", None, 5).unwrap().hits;
    assert_eq!(hits.len(), 1);
}

#[test]
fn the_batch_source_names_a_cleaned_client() {
    assert_eq!(source_for("example-agent"), "mcp:example-agent");
    assert_eq!(source_for(""), "mcp:unknown");
    assert_eq!(source_for("\u{202E}  \n"), "mcp:unknown");
    let long = source_for(&"n".repeat(500));
    assert_eq!(long.chars().count(), "mcp:".len() + 64 + 1);
    assert!(!source_for("a\nb\u{200B}c").contains(['\n', '\u{200B}']));

    let s = scratch();
    call(
        &s.config,
        "my\nclient",
        "import_content",
        json!({
            "content": payload(&["S"], json!([card("a", "x")])), "create_topics": true
        })
        .as_object()
        .cloned(),
    )
    .unwrap();
    let profile = Profiles::new(s.config.main_db.clone())
        .unwrap()
        .resolve_shared(s.config.profile_id.as_deref())
        .unwrap();
    let conn = rusqlite::Connection::open(profile.db).unwrap();
    let source: String = conn
        .query_row(
            "SELECT source FROM import_batches ORDER BY id DESC LIMIT 1",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(source, "mcp:my client");
}

#[test]
fn a_profile_that_cannot_be_served_is_refused_with_a_reason() {
    let mut s = scratch();
    s.config.profile_id = Some("0000000000000000".into());
    let error = run(&s, "list_topics", json!({})).unwrap_err();
    assert!(
        error.message.contains("no profile has that id"),
        "{}",
        error.message
    );
    let nothing = Config {
        main_db: s.dir.join("never.db"),
        profile_id: None,
    };
    let error = call(&nothing, "c", "list_topics", None).unwrap_err();
    assert!(
        error
            .message
            .to_lowercase()
            .contains("open atlas learn once"),
        "{}",
        error.message
    );
    assert!(!s.dir.join("never.app.db").exists(), "nothing was created");
}

fn set_access(s: &Scratch, read: Option<bool>, write: Option<bool>) {
    let session = Session::start(Profiles::new(s.config.main_db.clone()).unwrap(), 100).unwrap();
    session
        .set_agents_access(s.config.profile_id.as_deref().unwrap(), read, write)
        .unwrap();
}

#[test]
fn the_switches_block_writing_and_reading_from_the_next_call() {
    let s = scratch();
    let content = payload(&["Switch"], json!([card("a", "needle")]));
    import(&s, content.clone(), json!({ "create_topics": true })).unwrap();

    // Writing off: the import is refused with its own code and nothing is stored.
    set_access(&s, None, Some(false));
    let more = payload(&["Switch"], json!([card("b", "second")]));
    let error = import(&s, more.clone(), json!({})).unwrap_err();
    assert_eq!(error.code, "agents_disabled", "{error:?}");
    assert!(error.message.contains("writing"));
    assert!(
        run(&s, "search_items", json!({ "query": "second" })).unwrap()["results"]
            .as_array()
            .unwrap()
            .is_empty(),
        "a refused import stores nothing"
    );
    // Reading still works, and validation still sees the profile.
    assert_eq!(
        run(&s, "search_items", json!({ "query": "needle" })).unwrap()["results"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    let checked = run(&s, "validate_content", json!({ "content": more })).unwrap();
    assert_eq!(checked["checked_against_profile"], true);
    assert_eq!(checked["would_add"], 1);
    set_access(&s, None, Some(true));
    import(&s, more, json!({})).unwrap();

    // Reading off: both reads are refused, writing is not, and validation checks the format only.
    set_access(&s, Some(false), None);
    for (tool, args) in [
        ("list_topics", json!({})),
        ("search_items", json!({ "query": "needle" })),
    ] {
        let error = run(&s, tool, args).unwrap_err();
        assert_eq!(error.code, "agents_disabled", "{tool}");
        assert!(error.message.contains("reading"));
    }
    let checked = run(
        &s,
        "validate_content",
        json!({ "content": content.clone() }),
    )
    .unwrap();
    assert_eq!(checked["valid"], true);
    assert_eq!(checked["checked_against_profile"], false);
    assert_eq!(checked["topic_exists"], false, "the profile is not read");
    assert_eq!(run(&s, "get_format", json!({})).unwrap()["version"], 1);
    import(
        &s,
        payload(&["Switch"], json!([card("c", "third")])),
        json!({}),
    )
    .unwrap();

    set_access(&s, Some(true), None);
    assert!(run(&s, "list_topics", json!({})).is_ok());
}

#[test]
fn a_new_profile_starts_with_writing_off() {
    let s = scratch();
    let store = Profiles::new(s.config.main_db.clone()).unwrap();
    let session = Session::start(store, 100).unwrap();
    let id = session.create("Fresh").unwrap();
    drop(session);
    let config = Config {
        main_db: s.config.main_db.clone(),
        profile_id: Some(id),
    };
    let error = call(
        &config,
        "t",
        "import_content",
        json!({ "content": payload(&["X"], json!([card("a", "x")])), "create_topics": true })
            .as_object()
            .cloned(),
    )
    .unwrap_err();
    assert_eq!(error.code, "agents_disabled");
    assert!(call(&config, "t", "list_topics", None).is_ok());
}

#[test]
fn an_import_with_reading_off_does_not_reveal_what_exists() {
    let s = scratch();
    import(
        &s,
        payload(&["Secret"], json!([card("k", "same")])),
        json!({ "create_topics": true }),
    )
    .unwrap();
    set_access(&s, Some(false), None);
    // A key that exists with other content, a topic that does not exist, a repeat of stored content:
    // none of the answers may differ in what they say about the profile.
    let clash = import(
        &s,
        payload(&["Secret"], json!([card("k", "other")])),
        json!({}),
    )
    .unwrap_err();
    let missing = import(&s, payload(&["Nope"], json!([card("z", "x")])), json!({})).unwrap_err();
    assert_eq!(clash.code, "rejected");
    assert_eq!(clash, missing, "same refusal whatever the reason");
    assert!(clash.details.is_empty());
    let repeat = import(
        &s,
        payload(&["Secret"], json!([card("k", "same")])),
        json!({}),
    )
    .unwrap();
    assert!(repeat.get("unchanged").is_none() && repeat.get("duplicates").is_none());
    assert_eq!(repeat["added"], 0);
    // Reading on again: the reasons come back.
    set_access(&s, Some(true), None);
    let clash = import(
        &s,
        payload(&["Secret"], json!([card("k", "other")])),
        json!({}),
    )
    .unwrap_err();
    assert_eq!(clash.code, "existing_keys");
}

#[test]
fn nothing_in_the_trash_reaches_an_agent() {
    let s = scratch();
    let secret =
        json!({ "type": "card", "key": "zzsecret", "front": "zzsecret", "back": "zzsecret" });
    let content = payload(&["T"], json!([secret]));
    import(&s, content.clone(), json!({ "create_topics": true })).unwrap();
    let profile = Profiles::new(s.config.main_db.clone())
        .unwrap()
        .resolve_shared(s.config.profile_id.as_deref())
        .unwrap();
    let mut db = atlas_core::Db::open(&profile.db).unwrap();
    let topic = db.topics(0).unwrap()[0].id;
    let id = db.items(topic).unwrap()[0].id;
    db.trash_item(id, 1).unwrap();
    drop(db);

    let topics = run(&s, "list_topics", json!({})).unwrap();
    assert_eq!(topics["topics"][0]["cards"], 0);
    let found = run(&s, "search_items", json!({ "query": "zzsecret" })).unwrap();
    assert!(!found.to_string().contains("\"key\":\"zzsecret\""));
    assert_eq!(found["results"], json!([]));
    let checked = run(&s, "validate_content", json!({ "content": content })).unwrap();
    assert!(!checked.to_string().contains("already"), "{checked}");
    // The same key adds a new item and leaves the trashed one alone.
    let again = import(&s, content, json!({})).unwrap();
    assert_eq!(again["added"], 1);
}

#[test]
fn a_challenge_follows_the_write_default_and_the_trash() {
    let s = scratch();
    let challenge = json!({
        "type": "challenge", "key": "zzsum", "title": "zzsum", "difficulty": "easy", "prompt": "Add.",
        "function": "sum_list",
        "starter": { "lua": "function sum_list(n)\nend\n" },
        "tests": [{ "args": [[1, 2]], "expected": 3 }]
    });
    let content = payload(&["T"], json!([challenge]));
    let write = |on| set_access(&s, None, Some(on));
    write(false);
    let error = import(&s, content.clone(), json!({ "create_topics": true })).unwrap_err();
    assert_eq!(error.code, "agents_disabled");
    write(true);
    import(&s, content, json!({ "create_topics": true })).unwrap();

    let profile = Profiles::new(s.config.main_db.clone())
        .unwrap()
        .resolve_shared(s.config.profile_id.as_deref())
        .unwrap();
    let mut db = atlas_core::Db::open(&profile.db).unwrap();
    let topic = db.topics(0).unwrap()[0].id;
    let id = db.items(topic).unwrap()[0].id;
    db.trash_item(id, 1).unwrap();
    drop(db);
    let found = run(&s, "search_items", json!({ "query": "zzsum" })).unwrap();
    assert_eq!(found["results"], json!([]));
}

#[test]
fn the_default_profile_of_a_new_install_refuses_an_import() {
    let s = scratch();
    let main = s.dir.join("new.db");
    drop(Session::start(Profiles::new(main.clone()).unwrap(), 100).unwrap());
    let config = Config {
        main_db: main,
        profile_id: None,
    };
    let error = call(
        &config,
        "t",
        "import_content",
        json!({ "content": payload(&["X"], json!([card("a", "x")])), "create_topics": true })
            .as_object()
            .cloned(),
    )
    .unwrap_err();
    assert_eq!(error.code, "agents_disabled");
    assert!(call(&config, "t", "list_topics", None).is_ok());
}

#[test]
fn a_profile_with_a_layout_of_its_own_is_refused_and_left_as_it_is() {
    let s = scratch();
    let db = Profiles::new(s.config.main_db.clone())
        .unwrap()
        .resolve_shared(s.config.profile_id.as_deref())
        .unwrap()
        .db;
    let other = rusqlite::Connection::open(&db).unwrap();
    other
        .execute_batch("CREATE TRIGGER t AFTER INSERT ON items BEGIN DELETE FROM topics; END")
        .unwrap();
    let content = payload(&["Math"], json!([card("k", "f")]));
    let refused = import(&s, content, json!({ "create_topics": true })).unwrap_err();
    assert!(
        refused.message.contains("not laid out"),
        "{}",
        refused.message
    );
    assert!(run(&s, "list_topics", json!({})).is_err());
    assert!(tools::check_ready(&s.config).is_err());
    let topics: i64 = other
        .query_row("SELECT count(*) FROM topics", [], |r| r.get(0))
        .unwrap();
    assert_eq!(topics, 0);
}
