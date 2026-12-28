//! The `challenge` item: what the import accepts, and where it never appears.

use atlas_core::format::{self, Item};
use atlas_core::prompt::{self, Scope};
use atlas_core::{Db, Error, ImportOptions};
use serde_json::{Value, json};

const NOW: i64 = 1_800_000_000;
const CREATE: ImportOptions = ImportOptions {
    create_topics: true,
    update_existing: false,
};

fn challenge() -> Value {
    json!({
        "type": "challenge",
        "key": "sum",
        "title": "Sum",
        "difficulty": "easy",
        "prompt": "Add them.",
        "function": "sum_list",
        "starter": {
            "lua": "function sum_list(numbers)\nend\n",
            "javascript": "function sum_list(numbers) {}\n"
        },
        "tests": [
            { "args": [[1, 2]], "expected": 3 },
            { "args": [[]], "expected": 0, "hidden": true }
        ]
    })
}

fn payload(item: &Value) -> String {
    json!({ "version": 1, "topic": ["Code"], "items": [item] }).to_string()
}

/// The challenge with the field at `pointer` set to `value`.
fn with(pointer: &str, value: Value) -> Value {
    let mut item = challenge();
    match item.pointer_mut(pointer) {
        Some(slot) => *slot = value,
        None => {
            let (parent, field) = pointer.rsplit_once('/').unwrap();
            item.pointer_mut(parent).unwrap()[field] = value;
        }
    }
    item
}

fn errors(item: &Value) -> String {
    match format::parse(&payload(item)) {
        Err(Error::Invalid(list)) => list.join("; "),
        other => panic!("expected invalid for {item}, got {other:?}"),
    }
}

fn accepts(item: &Value) {
    if let Err(e) = format::parse(&payload(item)) {
        panic!("{item}: {:?}", e.details());
    }
}

fn nested(levels: usize) -> Value {
    (0..levels).fold(json!(1), |inner, _| json!([inner]))
}

#[test]
fn rejects_each_broken_challenge_rule() {
    accepts(&challenge());
    let test = json!({ "args": [1], "expected": 1 });
    for (item, expected) in [
        (with("/extra", json!(1)), "unknown field"),
        (with("/difficulty", json!("brutal")), "unknown variant"),
        (with("/compare", json!("loose")), "unknown variant"),
        (with("/starter/python", json!("x")), "unknown field"),
        (with("/tests/0/check", json!("x")), "unknown field"),
        (with("/title", json!(" ")), "title: must not be empty"),
        (with("/title", json!("t".repeat(121))), "title: is too long"),
        (with("/prompt", json!("a\u{7}")), "control character"),
        (with("/function", json!("")), "function: needs"),
        (with("/function", json!("1st")), "function: needs"),
        (with("/function", json!("a b")), "function: needs"),
        (with("/function", json!("__proto__")), "function: needs"),
        (with("/function", json!("f".repeat(41))), "function: needs"),
        (with("/function", json!("end")), "reserved word"),
        (with("/function", json!("delete")), "reserved word"),
        (with("/starter", json!({})), "needs lua, javascript or both"),
        (
            with("/starter/lua", json!("sum_list".repeat(700))),
            "lua: is too long",
        ),
        (
            with("/starter/javascript", json!("function other() {}")),
            "must define the function",
        ),
        (with("/tests", json!([])), "needs 1 to 50 tests"),
        (
            with("/tests", json!(vec![test.clone(); 51])),
            "needs 1 to 50 tests",
        ),
        (with("/tests/0/hidden", json!(true)), "not hidden"),
        (with("/tests/0/args", json!([])), "needs 1 to 6 values"),
        (
            with("/tests/0/args", json!([1, 2, 3, 4, 5, 6, 7])),
            "needs 1 to 6 values",
        ),
        (
            with("/tests/0/args", json!([1, 2])),
            "same number of values",
        ),
        (
            with("/tests/0/expected", json!([null])),
            "null cannot be inside",
        ),
        (
            with("/tests/0/args", json!([{ "a": null }])),
            "null cannot be inside",
        ),
        (
            with("/tests/0/expected", json!(9_007_199_254_740_992_u64)),
            "too large",
        ),
        (
            with("/tests/0/expected", json!(-9_007_199_254_740_992_i64)),
            "too large",
        ),
        (with("/tests/0/expected", json!(1e300)), "too large"),
        (
            with("/tests/0/expected", json!("a\u{0}")),
            "control character",
        ),
        (
            with("/tests/0/expected", json!({ "a\u{1}": 1 })),
            "control character",
        ),
        (with("/tests/0/expected", nested(7)), "nested too deeply"),
        (
            with("/tests/0/expected", json!("x".repeat(4_000))),
            "tests[0]: is too large",
        ),
    ] {
        let found = errors(&item);
        assert!(found.contains(expected), "{expected}: {found}");
    }
    for missing in [
        "title",
        "prompt",
        "difficulty",
        "function",
        "starter",
        "tests",
    ] {
        let mut item = challenge();
        item.as_object_mut().unwrap().remove(missing);
        assert!(errors(&item).contains(missing), "{missing}");
    }
    let mut item = challenge();
    item["tests"][0].as_object_mut().unwrap().remove("expected");
    assert!(errors(&item).contains("expected"));
}

#[test]
fn accepts_values_at_the_limits() {
    let test = json!({ "args": [1], "expected": 1 });
    let long = "f".repeat(40);
    let mut named = with("/function", json!(long));
    named["starter"] = json!({ "lua": format!("function {long}() end") });
    for item in [
        named,
        with("/tests", json!(vec![test; 50])),
        with("/title", json!("t".repeat(120))),
        with("/tests/0/expected", nested(6)),
        with("/tests/0/expected", json!(9_007_199_254_740_991_u64)),
        with("/tests/0/expected", json!(null)),
        with("/tests/0/args", json!([null])),
        with("/tests/0/expected", json!("")),
        with("/tests/0/expected", json!([{}, [], "", false, -2.5])),
        // The arguments `[1,2]` are 5 bytes of the 4000, the quotes 2 more.
        with("/tests/0/expected", json!("x".repeat(4_000 - 7))),
        with("/compare", json!("any_order")),
        with("/starter", json!({ "lua": "function sum_list() end" })),
    ] {
        accepts(&item);
    }
    errors(&with("/tests/0/expected", json!("x".repeat(4_000 - 6))));
}

#[test]
fn test_strings_are_normalized_and_numbers_keep_their_kind() {
    let item = with(
        "/tests/0/expected",
        json!({ "e\u{301}": ["e\u{301}", 2.0, 2] }),
    );
    let parsed = format::parse(&payload(&item)).unwrap();
    let Item::Challenge { tests, .. } = &parsed.items[0] else {
        panic!("expected a challenge");
    };
    assert_eq!(tests[0].expected.to_string(), "{\"é\":[\"é\",2.0,2]}");
    assert!(tests[1].hidden && !tests[0].hidden);
}

#[test]
fn challenges_are_never_drilled_or_examined() {
    let mut db = Db::in_memory().unwrap();
    db.import(&payload(&challenge()), "t", CREATE, NOW).unwrap();
    let topic = &db.topics(NOW).unwrap()[0];
    assert_eq!(
        (topic.challenges, topic.due, topic.questions, topic.cards),
        (1, 0, 0, 0)
    );
    assert!(db.drill(topic.id, NOW).unwrap().is_empty());
    assert!(db.start_exam(&[topic.id], 5, NOW).is_err());
}

#[test]
fn one_bad_challenge_stores_nothing() {
    let mut db = Db::in_memory().unwrap();
    let json = json!({
        "version": 1,
        "topic": ["Code"],
        "items": [challenge(), with("/function", json!("end"))]
    })
    .to_string();
    assert!(db.import(&json, "t", CREATE, NOW).is_err());
    assert!(db.is_empty().unwrap());
}

#[test]
fn the_example_in_the_challenge_prompt_is_valid() {
    let prompt = prompt::text(Scope::Challenges);
    let marker = "A challenge is:\n";
    let start = prompt.find(marker).unwrap() + marker.len();
    let end = prompt.find("\nFields:").unwrap();
    let example: Value = serde_json::from_str(&prompt[start..end]).unwrap();
    accepts(&example);
}

#[test]
fn the_list_of_problems_is_capped() {
    let item = with("/tests/0/expected", json!(vec![Value::Null; 1_000]));
    let Err(Error::Invalid(list)) = format::parse(&payload(&item)) else {
        panic!("expected invalid");
    };
    assert_eq!(list.len(), format::MAX_ERRORS + 1);
    // 1000 nulls and one "too large".
    assert_eq!(list.last().unwrap(), "and 901 more");

    // Too many arguments are refused without looking at each of them.
    let args = vec![json!([null]); 1_000];
    let item = with("/tests/0/args", json!(args));
    assert_eq!(errors(&item), "items[0].tests[0].args: needs 1 to 6 values");
}

/// serde_json reads an object that starts with this name as raw JSON. Stored objects have their
/// names sorted, which would put it first, and the item could not be read again.
#[test]
fn refuses_an_object_name_that_would_not_read_back() {
    let item = with("/tests/0/args", json!(["HERE"]));
    let good = payload(&item);
    // Written by hand: `json!` would sort the name to the front.
    let bad = good.replace(
        r#""HERE""#,
        r#"{"a":1,"$serde_json::private::RawValue":"x"}"#,
    );
    let mut db = Db::in_memory().unwrap();
    db.import(&good, "t", CREATE, NOW).unwrap();
    let limits = atlas_core::export::Limits {
        max_items: 500,
        max_bytes: 5_000_000,
    };
    let stored = |db: &Db| format!("{:?}", db.export_payloads(limits).unwrap());
    let before = stored(&db);
    let update = ImportOptions {
        create_topics: true,
        update_existing: true,
    };
    match db.import(&bad, "t", update, NOW) {
        Err(Error::Invalid(list)) => {
            assert!(list.join("; ").contains("reserved name"), "{list:?}")
        }
        other => panic!("expected invalid, got {other:?}"),
    }
    assert_eq!(stored(&db), before);
}
