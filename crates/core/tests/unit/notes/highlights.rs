use super::*;

#[derive(serde::Deserialize)]
struct Case {
    name: String,
    body: String,
    markers: Vec<Expected>,
    plain: String,
    stripped: String,
}

#[derive(serde::Deserialize)]
struct Expected {
    text: String,
    color: String,
    id: String,
}

#[test]
fn agrees_with_the_interface_on_every_shared_case() {
    let cases: Vec<Case> =
        serde_json::from_str(include_str!("../../../../../testdata/highlightCases.json")).unwrap();
    assert!(cases.len() >= 50);
    for case in &cases {
        let found: Vec<(String, String, String)> = parse_markers(&case.body)
            .into_iter()
            .map(|m| {
                (
                    case.body[m.text_from..m.text_to].to_string(),
                    m.color.unwrap_or("").to_string(),
                    m.id,
                )
            })
            .collect();
        let expected: Vec<(String, String, String)> = case
            .markers
            .iter()
            .map(|m| (m.text.clone(), m.color.clone(), m.id.clone()))
            .collect();
        assert_eq!(found, expected, "markers of {}", case.name);
        assert_eq!(plain_text(&case.body), case.plain, "plain of {}", case.name);
        assert_eq!(
            strip_ids(&case.body),
            case.stripped,
            "stripped of {}",
            case.name
        );
    }
}

#[test]
fn positions_cover_the_marker_and_its_block() {
    let body = "é ==three=={blue id=k7f2m9qa} x";
    let m = &parse_markers(body)[0];
    assert_eq!(&body[m.from..m.to], "==three=={blue id=k7f2m9qa}");
    assert_eq!(&body[m.text_from..m.text_to], "three");
    assert_eq!(&body[m.attr_from..m.attr_to], "{blue id=k7f2m9qa}");
    assert_eq!(m.id, "k7f2m9qa");
}

#[test]
fn a_body_with_highlights_passes_the_same_validation_and_limit() {
    let payload = |body: &str| {
        crate::format::parse(&format!(
            r#"{{"version":1,"topic":["T"],"items":[{{"type":"note","title":"t","body":{}}}]}}"#,
            serde_json::to_string(body).unwrap()
        ))
    };
    assert!(payload("A ==cup=={blue id=k7f2m9qa} of tea.").is_ok());
    let marked = format!("=={}==", "a".repeat(crate::format::MAX_TEXT - 4));
    assert!(payload(&marked).is_ok());
    // The marks count: the same text with one more highlight is over the limit.
    assert!(payload(&format!("{marked} ==b==")).is_err());
}

#[test]
fn is_quick_on_a_long_note() {
    let body = "word ==marked== text. ".repeat(50_000);
    let start = std::time::Instant::now();
    assert_eq!(parse_markers(&body).len(), 50_000);
    assert_eq!(plain_text(&body).len(), body.len() - 4 * 50_000);
    // Far above a slow runner's time, far below what reading it in quadratic time would take.
    assert!(start.elapsed().as_secs_f64() < 20.0);
}

fn ids(body: &str) -> Vec<String> {
    parse_markers(body).into_iter().map(|m| m.id).collect()
}

#[test]
fn a_repeated_id_stays_only_on_its_first_marker() {
    let body = "A ==cup=={blue id=aaaa} and ==tea=={id=bbbb}. Copy: ==cup=={blue id=aaaa}, ==tea=={id=bbbb} and ==cup=={id=aaaa}.";
    let out = dedupe_ids(body);
    assert_eq!(
        out,
        "A ==cup=={blue id=aaaa} and ==tea=={id=bbbb}. Copy: ==cup=={blue}, ==tea== and ==cup==."
    );
    assert_eq!(ids(&out), ["aaaa", "bbbb", "", "", ""]);
    assert_eq!(plain_text(&out), plain_text(body));
    // A second pass changes nothing.
    assert_eq!(dedupe_ids(&out), out);
}

#[test]
fn a_body_with_no_repeat_is_returned_as_it_is() {
    for body in [
        "",
        "no marks",
        "==a=={id=aaaa} ==b=={id=bbbb} ==c==",
        "id= but no marker",
    ] {
        assert!(matches!(dedupe_ids(body), std::borrow::Cow::Borrowed(_)));
    }
}

#[test]
fn the_visible_text_never_changes() {
    // Taking the block out would let a letter follow the closer (`==cup==s`), so an empty block stays.
    let body = "==cup=={id=aaaa} ==cup=={id=aaaa}s";
    let out = dedupe_ids(body);
    assert_eq!(out, "==cup=={id=aaaa} ==cup=={}s");
    assert_eq!(plain_text(&out), plain_text(body));
    assert_eq!(ids(&out), ["aaaa", ""]);
    // A literal block written after the marker would become its block: an empty block stays too.
    let body = "==a=={id=aaaa} ==a=={id=aaaa}{blue}";
    let out = dedupe_ids(body);
    assert_eq!(out, "==a=={id=aaaa} ==a=={}{blue}");
    assert_eq!(plain_text(&out), plain_text(body));
}

#[test]
fn code_and_escapes_are_left_alone() {
    let body = "==a=={id=aaaa}\n```\n==a=={id=aaaa}\n```\n`==a=={id=aaaa}` \\==a=={id=aaaa} ==a=={id=aaaa}";
    let out = dedupe_ids(body);
    assert_eq!(
        out,
        "==a=={id=aaaa}\n```\n==a=={id=aaaa}\n```\n`==a=={id=aaaa}` \\==a=={id=aaaa} ==a=="
    );
    assert_eq!(plain_text(&out), plain_text(body));
}

#[test]
fn dedupe_never_rewrites_an_id_inside_a_fence() {
    for code in [
        "~~~lua\n==a=={id=aaaa}\n~~~",
        "````\n```\n==a=={id=aaaa}\n```\n````",
        "```lua\n==a=={id=aaaa}\nprint(1)",
        "- item\n\n  ```lua\n  ==a=={id=aaaa}\n  ```",
        "- item\n\n  ~~~\n  ==a=={id=aaaa}\n  ~~~",
        "1. step\n\n    ~~~\n    ==a=={id=aaaa}\n    ~~~",
        "- ~~~\n  ==a=={id=aaaa}\n  ~~~",
        "> ~~~\n> ==a=={id=aaaa}\n> ~~~",
    ] {
        let body = format!("==a=={{id=aaaa}}\n\n{code}");
        assert_eq!(ids(&body), ["aaaa"], "{code}");
        assert_eq!(dedupe_ids(&body), body, "{code}");
    }
    // After the fence, a copy loses its id again.
    let body = "==a=={id=aaaa}\n\n> ~~~\n> ==a=={id=aaaa}\n> ~~~\n\n==a=={id=aaaa}";
    assert_eq!(
        dedupe_ids(body),
        "==a=={id=aaaa}\n\n> ~~~\n> ==a=={id=aaaa}\n> ~~~\n\n==a=="
    );
}

#[test]
fn dedupe_keeps_the_id_on_the_highlight_after_a_copy_in_code() {
    for code in [
        "- > ```\n  > ==a=={id=aaaa}\n  > ```",
        " > ```\n> ==a=={id=aaaa}\n> ```",
        "- item\n\n      ==a=={id=aaaa}",
    ] {
        let body = format!("{code}\n\n==a=={{id=aaaa}}");
        assert_eq!(ids(&body), ["aaaa"], "{code}");
        assert_eq!(dedupe_ids(&body), body, "{code}");
    }
}

#[test]
fn every_shared_case_reads_the_same_with_crlf_and_cr_line_ends() {
    let cases: Vec<Case> =
        serde_json::from_str(include_str!("../../../../../testdata/highlightCases.json")).unwrap();
    for case in cases {
        for eol in ["\r\n", "\r"] {
            let body = case.body.replace("\r\n", "\n").replace('\n', eol);
            assert_eq!(
                parse_markers(&body).len(),
                parse_markers(&case.body).len(),
                "{} {eol:?}",
                case.name
            );
        }
    }
}

/// Notes at the 20,000-character limit made to cost the block pass the most.
fn hostile_blocks() -> Vec<String> {
    let fill = |start: String, unit: &str| {
        let mut body = start;
        while body.len() < 19_990 {
            body.push_str(unit);
        }
        body.truncate(19_990);
        body + "\n\n==a=="
    };
    vec![
        fill("- ".repeat(100), "x\n"),
        fill("- ".repeat(100) + "a\n", "x\n"),
        fill("> ".repeat(100) + "a\n", "x\n"),
        fill("- ".repeat(100) + "a\n", "\n"),
        fill(String::new(), "> "),
        fill(String::new(), ">\t"),
        fill(String::new(), "- ~~~\n"),
        fill(String::new(), &("- ".repeat(100) + "x\n")),
    ]
}

#[test]
fn hostile_lists_quotes_and_fences_are_read_quickly() {
    for body in hostile_blocks() {
        let start = std::time::Instant::now();
        assert_eq!(parse_markers(&body).len(), 1, "{}", &body[..12]);
        assert!(
            start.elapsed().as_secs_f64() < 0.5,
            "slow on {}",
            &body[..12]
        );
    }
}

#[test]
fn reads_the_generated_cases_as_the_interface_does() {
    let cases: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../../../../../testdata/highlightRandomCases.json"
    ))
    .unwrap();
    assert!(cases.len() >= 300);
    for case in cases {
        let body = case["body"].as_str().unwrap();
        let read: Vec<serde_json::Value> = parse_markers(body)
            .into_iter()
            .map(|m| {
                serde_json::json!({
                    "text": &body[m.text_from..m.text_to],
                    "color": m.color.unwrap_or_default(),
                    "id": m.id,
                })
            })
            .collect();
        assert_eq!(serde_json::Value::from(read), case["markers"], "{body:?}");
    }
}

#[test]
fn ids_are_named_as_the_interface_names_them() {
    let named = named_ids("id=id=abcd \u{24d0}id=efgh {id=ijkl} grid=mnop");
    let mut named: Vec<_> = named.into_iter().collect();
    named.sort();
    assert_eq!(named, ["abcd", "efgh", "ijkl"]);
}

#[test]
fn dedupe_follows_the_parser_on_every_shared_case() {
    let cases: Vec<Case> =
        serde_json::from_str(include_str!("../../../../../testdata/highlightCases.json")).unwrap();
    for case in &cases {
        // Each case twice: every id in the second copy is a repeat.
        let body = format!("{}\n\n{}", case.body, case.body);
        let out = dedupe_ids(&body);
        assert_eq!(
            plain_text(&out),
            plain_text(&body),
            "plain of {}",
            case.name
        );
        let found = ids(&out);
        assert_eq!(found.len(), ids(&body).len(), "markers of {}", case.name);
        let named: Vec<&String> = found.iter().filter(|i| !i.is_empty()).collect();
        let unique: std::collections::HashSet<&&String> = named.iter().collect();
        if out != body {
            assert_eq!(named.len(), unique.len(), "repeats left in {}", case.name);
        }
    }
}

#[test]
fn repeated_ids_are_found() {
    let markers = parse_markers("==a=={id=aaaa} ==b=={id=bbbb} ==c=={id=aaaa} ==d==");
    let found = repeated_ids(&markers);
    assert_eq!(found.len(), 1);
    assert!(found.contains("aaaa"));
}

#[test]
fn dedupe_is_quick_on_many_and_hostile_markers() {
    let many: String = (0..2000)
        .map(|i| format!("==w{i}=={{blue id=id{:04}}} ", i % 1000))
        .collect();
    let hostile = [
        many,
        "==a=={id=aaaa} ".repeat(50_000),
        "==a=={id=aaaa}a ".repeat(30_000),
        "==a=={id=aaaa}{blue} ".repeat(30_000),
        "==a=={id=".repeat(20_000),
        "$==a=={id=aaaa}".repeat(20_000),
    ];
    for body in &hostile {
        let start = std::time::Instant::now();
        let out = dedupe_ids(body);
        assert_eq!(plain_text(&out), plain_text(body));
        assert!(
            start.elapsed().as_secs_f64() < 10.0,
            "slow on {}",
            &body[..12]
        );
    }
    let out = dedupe_ids(&hostile[0]);
    assert_eq!(ids(&out).iter().filter(|i| !i.is_empty()).count(), 1000);
}

#[test]
fn is_quick_on_hostile_notes() {
    let hostile = [
        "==a ".repeat(50_000),
        "`` `".repeat(50_000),
        "](".repeat(100_000),
        "<a:".repeat(70_000),
        "$a".repeat(100_000),
        "==a=={id=".repeat(20_000),
        "==a=={blue id=abcd ".repeat(20_000),
        "==a==={".repeat(30_000),
    ];
    // A long run of link openers, with an `==` so that the note is read at all.
    let links = ["](", "](<", "](a \"", "](a (", "](a ", "](   ", "](\\"]
        .map(|unit| format!("{}==a==", unit.repeat(200_000 / unit.len())));
    for body in hostile.iter().chain(&links) {
        let start = std::time::Instant::now();
        parse_markers(body);
        assert!(
            start.elapsed().as_secs_f64() < 5.0,
            "slow on {}",
            &body[..8]
        );
    }
}
