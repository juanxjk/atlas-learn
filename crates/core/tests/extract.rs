use atlas_core::Error;
use atlas_core::format::{self, extract};
use std::time::{Duration, Instant};

const PAYLOAD: &str =
    r#"{ "version": 1, "topic": ["A"], "items": [{ "type": "note", "title": "t", "body": "b" }] }"#;

fn found(text: &str) -> String {
    extract(text).unwrap().to_string()
}

fn not_json(text: &str) -> (usize, usize, bool) {
    match extract(text).unwrap_err() {
        Error::NotJson {
            line,
            column,
            copied_from_chat,
        } => (line, column, copied_from_chat),
        other => panic!("expected NotJson, got {other:?}"),
    }
}

#[test]
fn bare_json_is_returned_as_it_is() {
    assert_eq!(found(PAYLOAD), PAYLOAD);
    assert_eq!(found(&format!("  \n{PAYLOAD}\n\n")), PAYLOAD);
}

#[test]
fn a_byte_order_mark_and_windows_line_ends_are_accepted() {
    assert_eq!(found(&format!("\u{feff}{PAYLOAD}")), PAYLOAD);
    assert_eq!(
        found(&format!("Here:\r\n```json\r\n{PAYLOAD}\r\n```\r\n")),
        PAYLOAD
    );
}

#[test]
fn fenced_blocks_are_found_with_or_without_the_tag() {
    assert_eq!(
        found(&format!("Sure!\n```json\n{PAYLOAD}\n```\nEnjoy.")),
        PAYLOAD
    );
    assert_eq!(found(&format!("```\n{PAYLOAD}\n```")), PAYLOAD);
    assert_eq!(found(&format!("~~~json\n{PAYLOAD}\n~~~")), PAYLOAD);
}

#[test]
fn a_longer_closing_fence_and_an_unclosed_fence_work() {
    assert_eq!(found(&format!("```json\n{PAYLOAD}\n`````")), PAYLOAD);
    assert_eq!(found(&format!("```json\n{PAYLOAD}\n")), PAYLOAD);
}

#[test]
fn two_blocks_with_a_version_are_refused_but_other_blocks_are_ignored() {
    let other = r#"{ "version": 2 }"#;
    let text = format!("```\n{other}\n```\n```json\n{PAYLOAD}\n```");
    // both have a version key, so they are refused, not guessed
    assert!(matches!(extract(&text), Err(Error::Invalid(_))));
    let text = format!("```\nprint(1)\n```\n```json\n{PAYLOAD}\n```");
    assert_eq!(found(&text), PAYLOAD);
}

#[test]
fn a_json_block_wins_over_a_valid_block_without_a_version() {
    let text = format!("```\n{{ \"a\": 1 }}\n```\n```json\n{PAYLOAD}\n```");
    assert_eq!(found(&text), PAYLOAD);
}

#[test]
fn braces_closed_too_early_are_not_imported_in_part() {
    let early = r#"{"version":1,"topic":["A"],"items":[{"type":"note","title":"t","body":"b"}]} , {"type":"note","title":"u","body":"c"} ] }"#;
    assert!(matches!(extract(early), Err(Error::NotJson { .. })));
    let fenced = format!("```json\n{early}\n```");
    assert!(matches!(extract(&fenced), Err(Error::NotJson { .. })));
}

#[test]
fn placeholders_in_the_words_do_not_use_up_the_candidates() {
    let words: String = (0..20).map(|i| format!("{{f{i}}} ")).collect();
    assert_eq!(found(&format!("{words}\n{PAYLOAD}")), PAYLOAD);
}

#[test]
fn an_empty_object_in_the_words_hides_the_real_error() {
    // The error points at the broken block, not at `{}`.
    let (line, _, _) = not_json("Use {} for none.\n```json\n{ \"version\": 1, }\n```");
    assert_eq!(line, 3);
}

#[test]
fn a_block_that_is_not_json_does_not_hide_the_broken_object() {
    let (line, _, _) = not_json("```bash\necho hi\n```\n{ \"version\": 1, }");
    assert_eq!(line, 4);
}

#[test]
fn words_before_and_after_are_dropped() {
    assert_eq!(
        found(&format!(
            "first grade biology\n{PAYLOAD}\nHope it helps {{:)"
        )),
        PAYLOAD
    );
}

#[test]
fn backticks_and_braces_inside_strings_do_not_confuse_it() {
    let json = r#"{ "version": 1, "topic": ["A"], "items": [{ "type": "note", "title": "t", "body": "use ```js\nlet a = {};``` and } here" }] }"#;
    assert_eq!(found(&format!("Intro: the set {{a, b}}\n{json}")), json);
    assert_eq!(found(json), json);
}

#[test]
fn two_importable_objects_are_refused() {
    let text = format!("{PAYLOAD}\n\n{PAYLOAD}\n{{ \"version\": 1, \"x\": 2 }}");
    assert!(matches!(extract(&text), Err(Error::Invalid(_))));
}

#[test]
fn valid_json_without_a_version_still_reaches_parse() {
    let json = r#"{ "topic": ["A"], "items": [] }"#;
    assert_eq!(found(json), json);
    assert!(matches!(format::parse(json), Err(Error::Invalid(_))));
}

#[test]
fn a_shape_error_stays_invalid_and_never_falls_through() {
    let bad = r#"{ "version": 1, "topic": ["A"], "items": [{ "type": "nope" }] }"#;
    let text = format!("```json\n{bad}\n```\n{PAYLOAD}");
    // the first candidate is valid JSON with a version, the second too: refused
    assert!(matches!(extract(&text), Err(Error::Invalid(_))));
    // alone, it is returned and parse reports the shape error as Invalid
    let json = extract(bad).unwrap();
    assert!(matches!(format::parse(json), Err(Error::Invalid(_))));
}

#[test]
fn nothing_found_says_where_it_went_wrong() {
    assert_eq!(not_json("no json here"), (1, 2, false));
    assert_eq!(not_json("Intro\n{ \"version\": 1, }"), (2, 17, false));
    assert_eq!(not_json("```json\n{ \"version\": \n```"), (3, 1, false));
}

#[test]
fn the_position_counts_characters_not_bytes() {
    let (line, column, _) = not_json("é é é\n{ \"a\": ñ }");
    assert_eq!((line, column), (2, 8));
}

#[test]
fn text_copied_from_a_rendered_chat_gets_the_chat_hint() {
    let junk = "first grade biology{\\\n&#x20; \"version\": 1,\\\n}";
    assert!(not_json(junk).2);
    let escapes = r#"{ "version": 1, "topic": ["A"], "items": [{ "type": "note", "title": "t", "body": "\*\*bold\*\*" }] }"#;
    assert!(not_json(escapes).2);
    let brackets = escapes.replace(r"\*\*bold\*\*", r"\[x\] \# y");
    assert!(not_json(&brackets).2);
}

#[test]
fn other_faults_do_not_get_the_chat_hint() {
    assert!(!not_json("see &#x41; in HTML\n{ \"version\": 1, }").2);
    assert!(!not_json("{ \"version\": 1, \"items\": [1,] }").2);
}

#[test]
fn pasted_markup_never_reaches_the_message() {
    let text = "<script>alert(1)</script> {";
    let message = extract(text).unwrap_err().to_string();
    assert!(!message.contains("script"), "{message}");
}

#[test]
fn a_paste_over_the_limit_is_refused() {
    let big = "a".repeat(format::MAX_PAYLOAD_BYTES + 1);
    assert!(matches!(extract(&big), Err(Error::Invalid(_))));
}

#[test]
fn huge_hostile_pastes_finish_quickly() {
    let size = format::MAX_PAYLOAD_BYTES - 1;
    let texts = [
        "{".repeat(size),
        "`".repeat(size),
        "```\n".repeat(size / 4),
        "{\"".repeat(size / 2),
        "{}".repeat(size / 2),
    ];
    for text in &texts {
        let started = Instant::now();
        let _ = extract(text);
        assert!(
            started.elapsed() < Duration::from_secs(10),
            "took {:?}",
            started.elapsed()
        );
    }
}
