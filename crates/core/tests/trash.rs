//! The Trash: what it hides, what it keeps and what comes back.

use atlas_core::format;
use atlas_core::highlight_cards::HighlightCard;
use atlas_core::highlight_notes::HighlightChange;
use atlas_core::video_notes::{Line, VideoInput};
use atlas_core::{Db, Error, ImportOptions};
use serde_json::{Value, json};

const NOW: i64 = 1_800_000_000;
const CREATE: ImportOptions = ImportOptions {
    create_topics: true,
    update_existing: false,
};
/// In every text a trashed item holds, so any read that returns one shows it.
const SECRET: &str = "zzsecret";

/// One item of every kind, each with the sentinel in every field, keyed by kind.
fn six() -> Vec<Value> {
    let s = SECRET;
    vec![
        json!({ "type": "note", "key": format!("note-{s}"), "tags": [s], "title": s,
            "body": format!("{s} ==word {s}=={{id=abcd1234}} and ==more {s}=={{id=efgh5678}}") }),
        json!({ "type": "card", "key": format!("card-{s}"), "tags": [s], "front": s, "back": s }),
        json!({ "type": "multiple_choice", "key": format!("mc-{s}"), "tags": [s], "prompt": s,
            "options": [{ "text": s, "correct": true },
                        { "text": format!("{s}2"), "correct": false, "explanation": s }] }),
        json!({ "type": "challenge", "key": format!("ch-{s}"), "tags": [s], "title": s,
            "difficulty": "easy", "prompt": s, "function": "f",
            "starter": { "lua": format!("function f(x) -- {s}\nend"),
                "javascript": format!("function f(x) {{}} // {s}") },
            "tests": [{ "args": [s], "expected": s }] }),
        json!({ "type": "drawing", "key": format!("dr-{s}"), "tags": [s], "title": s,
            "scene": json!({ "elements": [{ "id": "a", "type": "text", "x": 0, "y": 0,
                "width": 10, "height": 10, "text": s }] }).to_string() }),
        json!({ "type": "code", "key": format!("code-{s}"), "tags": [s], "title": s,
            "description": s, "files": [{ "name": format!("{s}.lua"), "content": format!("-- {s}") }] }),
    ]
}

fn payload(topic: &[&str], items: &[Value]) -> String {
    json!({ "version": 1, "topic": topic, "items": items }).to_string()
}

fn ids(db: &Db, topic: i64) -> Vec<i64> {
    db.items(topic).unwrap().iter().map(|i| i.id).collect()
}

fn root(db: &Db) -> i64 {
    db.topics(NOW).unwrap()[0].id
}

/// A topic with one item of each kind, a highlight note, a card, a learned mark and a transcript.
fn library() -> (Db, i64, Vec<i64>) {
    let mut db = Db::in_memory().unwrap();
    db.import(&payload(&["T"], &six()), "mcp:t", CREATE, NOW)
        .unwrap();
    let topic = root(&db);
    let all = ids(&db, topic);
    let note = all[0];
    db.set_highlight_notes(
        note,
        &[HighlightChange {
            id: "abcd1234".into(),
            note: Some(SECRET.into()),
            status: Some("study".into()),
        }],
    )
    .unwrap();
    db.set_video(
        note,
        &VideoInput {
            video_id: "abcdefghijk".into(),
            title: SECRET.into(),
            lang: "en".into(),
            source: "pasted".into(),
            transcript: vec![Line {
                t: Some(1),
                text: SECRET.into(),
            }],
        },
    )
    .unwrap();
    db.set_learned(&[note], true, NOW).unwrap();
    (db, topic, all)
}

fn assert_clean(label: &str, shown: String) {
    assert!(
        !shown.contains(SECRET),
        "{label} shows a trashed item: {shown}"
    );
}

#[test]
fn no_read_returns_anything_of_a_trashed_item() {
    let (mut db, topic, all) = library();
    for id in &all {
        db.trash_item(*id, NOW).unwrap();
    }

    assert_eq!(db.topics(NOW).unwrap()[0].notes, 0);
    assert_clean("topics", format!("{:?}", db.topics(NOW).unwrap()));
    assert_clean("items", format!("{:?}", db.items(topic).unwrap()));
    assert_clean("listed", format!("{:?}", db.listed_items(topic).unwrap()));
    assert_clean("challenges", format!("{:?}", db.challenges().unwrap()));
    assert_clean(
        "export",
        format!(
            "{:?}",
            db.export_payloads(atlas_core::export::Limits {
                max_items: 500,
                max_bytes: 4_000_000
            })
            .unwrap()
        ),
    );
    assert_clean(
        "search",
        format!("{:?}", db.search_items(SECRET, None, 20).unwrap().hits),
    );
    assert_clean("paths", format!("{:?}", db.topic_paths(16).unwrap().topics));
    assert_clean(
        "words",
        format!("{:?}", db.highlight_words(None, None, 100).unwrap()),
    );
    assert_clean(
        "drill",
        format!("{:?}", db.drill_with(topic, true, NOW).unwrap()),
    );
    assert_eq!(db.drill_pool(topic, NOW).unwrap().available, 0);
    let pool = db.exam_pool(&[topic]).unwrap();
    assert_eq!((pool.available, pool.learned_excluded), (0, 0));
    assert!(db.start_exam(&[topic], 5, NOW).is_err());
    let harmless = format::parse(&payload(
        &["T"],
        &[json!({ "type": "card", "front": "f", "back": "b" })],
    ))
    .unwrap();
    assert_clean(
        "check",
        format!("{:?}", db.check_import(&harmless).unwrap().similar),
    );
}

#[test]
fn every_way_to_reach_a_trashed_item_by_id_says_it_is_in_the_trash() {
    let (mut db, _, all) = library();
    let [note, card, choice, challenge, drawing, code] = all[..] else {
        panic!("six items");
    };
    for id in &all {
        db.trash_item(*id, NOW).unwrap();
    }
    let change = [HighlightChange {
        id: "abcd1234".into(),
        note: Some("new".into()),
        status: None,
    }];
    let cards = [HighlightCard {
        id: "efgh5678".into(),
        front: "f".into(),
        back: "b".into(),
    }];
    let item: format::Item =
        serde_json::from_value(json!({ "type": "card", "front": "x", "back": "y" })).unwrap();
    let video = VideoInput {
        video_id: "abcdefghijk".into(),
        title: "t".into(),
        lang: "en".into(),
        source: "pasted".into(),
        transcript: Vec::new(),
    };
    let results: Vec<(&str, Result<(), Error>)> = vec![
        ("answer card", db.answer_card(card, true, 1, NOW)),
        (
            "answer choice",
            db.answer_choice(choice, 0, false, 1, NOW).map(drop),
        ),
        ("edit card", db.update_item(card, 1, item, NOW).map(drop)),
        (
            "edit note",
            db.update_note(note, 1, "t", "b", vec![], NOW).map(drop),
        ),
        (
            "edit drawing",
            db.update_drawing(drawing, 1, "t", "{\"elements\":[]}", NOW)
                .map(drop),
        ),
        ("learned", db.set_learned(&[card], true, NOW)),
        ("unlearned", db.set_learned(&[note], false, NOW)),
        ("highlight note", db.set_highlight_notes(note, &change)),
        ("highlight read", db.highlight_notes(note).map(drop)),
        (
            "cards",
            db.create_highlight_cards(note, &cards, NOW).map(drop),
        ),
        ("cards made", db.highlight_cards_made(note).map(drop)),
        ("transcript", db.set_video(note, &video)),
        (
            "transcript read",
            db.video_of(note, "abcdefghijk").map(drop),
        ),
        ("note own", db.note_own(note, 1).map(drop)),
        ("drawing", db.drawing(drawing).map(drop)),
        ("code", db.code_item(code).map(drop)),
        ("challenge", db.challenge(challenge).map(drop)),
        ("tests", db.challenge_tests(challenge, 1).map(drop)),
        ("attempt", db.record_attempt(challenge, 1, true, 1, NOW)),
        ("trash again", db.trash_item(card, NOW).map(drop)),
    ];
    for (label, result) in results {
        assert!(matches!(result, Err(Error::Trashed)), "{label}: {result:?}");
    }
    for unknown in [0, -1, 999] {
        assert!(
            matches!(db.trash_item(unknown, NOW), Err(Error::Rejected(_))),
            "{unknown}"
        );
    }
}

#[test]
fn importing_the_key_of_a_trashed_item_adds_a_new_one() {
    for update_existing in [false, true] {
        let mut db = Db::in_memory().unwrap();
        let card = json!({ "type": "card", "key": "k", "front": "f", "back": "b" });
        let note = json!({ "type": "note", "key": "k", "title": "t", "body": "b" });
        db.import(
            &payload(&["T"], std::slice::from_ref(&card)),
            "t",
            CREATE,
            NOW,
        )
        .unwrap();
        let topic = root(&db);
        let options = ImportOptions {
            create_topics: false,
            update_existing,
        };
        // The same content, then another kind under the same key.
        for (round, next) in [&card, &note].into_iter().enumerate() {
            let last = *ids(&db, topic).last().unwrap();
            db.trash_item(last, NOW).unwrap();
            let parsed = format::parse(&payload(&["T"], std::slice::from_ref(next))).unwrap();
            let preview = db.preview_import(&parsed, options).unwrap();
            assert_eq!(
                (preview.would_add, preview.problems.len()),
                (1, 0),
                "{round}"
            );
            let report = db.import_payload(&parsed, "t", options, NOW).unwrap();
            assert_eq!(report.added, 1, "{round}");
            assert_eq!(ids(&db, topic).len(), 1);
            assert!(ids(&db, topic)[0] > last);
        }
    }
}

#[test]
fn trashing_between_check_and_import_saves_nothing() {
    let mut db = Db::in_memory().unwrap();
    let card = json!({ "type": "card", "key": "k", "front": "f", "back": "b" });
    let text = payload(&["T"], &[card]);
    db.import(&text, "t", CREATE, NOW).unwrap();
    let parsed = format::parse(&text).unwrap();
    let check = db.check_import(&parsed).unwrap();
    assert_eq!(check.unchanged, 1);
    let topic = root(&db);
    db.trash_item(ids(&db, topic)[0], NOW).unwrap();
    assert!(matches!(
        db.import_checked(&parsed, "t", CREATE, &check.seal, NOW),
        Err(Error::Changed)
    ));
    assert!(ids(&db, topic).is_empty());
}
