#[test]
fn formulas_stay_whole_in_card_text() {
    use super::{fold_text, highlight_text, word_text};
    assert_eq!(
        highlight_text("**Area** $\\frac{a}{b}*c$"),
        "Area $\\frac{a}{b}*c$"
    );
    assert_eq!(fold_text("Area $X$"), "area $X$");
    assert_eq!(fold_text("$ℝ$ ℝ"), "$ℝ$ r");
    assert_eq!(fold_text("costs \\$A\\$"), "costs $a$");
    let long = format!("{}$x+y$ tail", "a".repeat(197));
    let short = "a".repeat(197);
    assert_eq!(word_text(&long), (short.clone(), short, true));
    let formula = format!("${}$", "x".repeat(300));
    let long = word_text(&format!("{formula} end"));
    assert_eq!(long, (formula.clone(), formula, true));
    let plain = ("x y".to_string(), "**x** y".to_string(), false);
    assert_eq!(word_text("**x** y"), plain);
}

use super::*;
use crate::ImportOptions;
use crate::highlight_notes::HighlightChange;

fn setup(body: &str) -> (Db, i64) {
    let mut db = Db::in_memory().unwrap();
    let json = serde_json::json!({"version":1,"topic":["T"],"items":[
            {"type":"note","key":"n","title":"Tea","body": body}]});
    db.import(
        &json.to_string(),
        "mcp:test",
        ImportOptions {
            create_topics: true,
            update_existing: false,
        },
        1,
    )
    .unwrap();
    let id = db
        .conn
        .query_row("SELECT id FROM items WHERE key = 'n'", [], |r| r.get(0))
        .unwrap();
    (db, id)
}

fn card(id: &str) -> HighlightCard {
    HighlightCard {
        id: id.into(),
        front: format!("**{id}**"),
        back: "back".into(),
    }
}

fn cards(db: &Db) -> i64 {
    db.conn
        .query_row("SELECT count(*) FROM items WHERE kind = 'card'", [], |r| {
            r.get(0)
        })
        .unwrap()
}

fn message<T: std::fmt::Debug>(result: Result<T>) -> String {
    match result {
        Err(Error::Rejected(m)) => m,
        other => panic!("expected a rejection, got {other:?}"),
    }
}

fn update(db: &mut Db, id: i64, body: &str) {
    let revision: i64 = db
        .conn
        .query_row("SELECT revision FROM items WHERE id = ?1", [id], |r| {
            r.get(0)
        })
        .unwrap();
    db.update_note(id, revision, "Tea", body, Vec::new(), 9)
        .unwrap();
}

#[test]
fn the_folded_text_and_key_are_stable() {
    assert_eq!(fold_text("  Caf\u{e9}  **au** lait "), "café au lait");
    assert_eq!(fold_text("CAFE\u{301}"), "café");
    assert_eq!(fold_text("don\u{2019}t"), "don't");
    assert_eq!(fold_text("a\u{200b}b"), "ab");
    // An escaped mark is text.
    assert_eq!(fold_text("\\*star\\*"), "*star*");
    assert_eq!(
        card_key(12, "café au lait"),
        card_key(12, &fold_text("Café  au LAIT"))
    );
    assert_ne!(card_key(12, "tea"), card_key(13, "tea"));
    // The key never changes between versions: cards made before must still be found.
    assert_eq!(card_key(1, "tea"), "ph-1-56e4c91944536249");
}

#[test]
fn cards_are_made_once_per_word_and_never_overwritten() {
    let (mut db, note) = setup("A ==cup=={id=aaaa} of ==tea=={id=bbbb}, a ==Cup=={id=cccc}.");
    let report = db
        .create_highlight_cards(note, &[card("aaaa"), card("bbbb"), card("cccc")], 2)
        .unwrap();
    // "cup" and "Cup" are the same word: one card.
    assert_eq!((report.added, report.skipped), (2, 1));
    assert_eq!(cards(&db), 2);
    assert_eq!(db.highlight_cards_made(note).unwrap(), [0, 1, 2]);
    // A card edited in the app is kept as it is when asked again.
    let key = card_key(note, "cup");
    db.conn
        .execute(
            "UPDATE items SET content = replace(content, 'back', 'edited') WHERE key = ?1",
            [&key],
        )
        .unwrap();
    let again = db.create_highlight_cards(note, &[card("aaaa")], 3).unwrap();
    assert_eq!((again.added, again.skipped), (0, 1));
    let content: String = db
        .conn
        .query_row("SELECT content FROM items WHERE key = ?1", [&key], |r| {
            r.get(0)
        })
        .unwrap();
    assert!(content.contains("edited"), "{content}");
    // The rows keep the card, and say so.
    let rows = db.highlight_notes(note).unwrap();
    assert!(rows.iter().all(|r| r.card), "{rows:?}");
}

#[test]
fn a_card_stays_made_when_its_highlights_text_is_edited() {
    let (mut db, note) = setup("A ==cupp=={id=aaaa} of tea.");
    db.create_highlight_cards(note, &[card("aaaa")], 2).unwrap();
    update(&mut db, note, "A ==cup=={id=aaaa} of tea and a ==cupp==.");
    // The highlight keeps its card; another highlight of the old text finds it by its text.
    assert_eq!(db.highlight_cards_made(note).unwrap(), [0, 1]);
    let again = db.create_highlight_cards(note, &[card("aaaa")], 3).unwrap();
    assert_eq!((again.added, again.skipped), (0, 1));
    // Its row goes with the id when the text no longer names it; the card stays.
    update(&mut db, note, "A cup of tea and a ==cupp==.");
    assert!(db.highlight_notes(note).unwrap().is_empty());
    assert_eq!(db.highlight_cards_made(note).unwrap(), [0]);
    assert_eq!(cards(&db), 1);
}

#[test]
fn a_kept_key_whose_card_is_gone_gives_way_to_the_new_word() {
    let (mut db, note) = setup("A ==cup=={id=aaaa} of tea.");
    db.create_highlight_cards(note, &[card("aaaa")], 2).unwrap();
    update(&mut db, note, "A ==saucer=={id=aaaa} of tea.");
    // The old card is still there: the highlight keeps it.
    assert_eq!(db.highlight_cards_made(note).unwrap(), [0]);
    let again = db.create_highlight_cards(note, &[card("aaaa")], 3).unwrap();
    assert_eq!((again.added, again.skipped), (0, 1));
    // The old card is gone from the topic (here its key is changed by hand): the highlight is
    // not made, and the new word gets its own card.
    db.conn
        .execute(
            "UPDATE items SET key = 'gone' WHERE key = ?1",
            [card_key(note, "cup")],
        )
        .unwrap();
    assert!(db.highlight_cards_made(note).unwrap().is_empty());
    let fresh = db.create_highlight_cards(note, &[card("aaaa")], 4).unwrap();
    assert_eq!((fresh.added, fresh.skipped), (1, 0));
    let key: String = db
        .conn
        .query_row(
            "SELECT card_key FROM highlight_notes WHERE hid = 'aaaa'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(key, "saucer");
    let made: i64 = db
        .conn
        .query_row(
            "SELECT count(*) FROM items WHERE key = ?1",
            [card_key(note, "saucer")],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(made, 1);
    assert_eq!(db.highlight_cards_made(note).unwrap(), [0]);
}

#[test]
fn a_highlight_not_in_the_text_or_a_bad_card_adds_nothing() {
    let (mut db, note) = setup("A ==cup=={id=aaaa} of ==tea==.");
    assert_eq!(
        message(db.create_highlight_cards(note, &[card("aaaa"), card("zzzz")], 2)),
        "that highlight is not in this note"
    );
    assert_eq!(
        message(db.create_highlight_cards(note, &[card("")], 2)),
        "that highlight is not in this note"
    );
    let empty = HighlightCard {
        id: "aaaa".into(),
        front: String::new(),
        back: "b".into(),
    };
    assert!(db.create_highlight_cards(note, &[empty], 2).is_err());
    assert_eq!(cards(&db), 0);
    // Nothing of a refused call is kept, the card key included.
    assert!(db.highlight_notes(note).unwrap().is_empty());
    let many: Vec<HighlightCard> = (0..=MAX_HIGHLIGHT_CARDS).map(|_| card("aaaa")).collect();
    assert_eq!(
        message(db.create_highlight_cards(note, &many, 2)),
        "at most 500 cards can be made at once"
    );
}

#[test]
fn only_a_note_makes_cards() {
    let (mut db, note) = setup("A ==cup=={id=aaaa}.");
    let other = note + 100;
    assert_eq!(
        message(db.create_highlight_cards(other, &[card("aaaa")], 2)),
        format!("item {other} does not exist or is not a note")
    );
    assert!(db.highlight_cards_made(other).is_err());
}

#[test]
fn a_card_key_taken_by_another_kind_is_refused() {
    let (mut db, note) = setup("A ==cup=={id=aaaa}.");
    let key = card_key(note, "cup");
    let topic: i64 = db
        .conn
        .query_row("SELECT topic_id FROM items WHERE id = ?1", [note], |r| {
            r.get(0)
        })
        .unwrap();
    db.conn
            .execute(
                "INSERT INTO items (topic_id, kind, key, content, revision) VALUES (?1, 'note', ?2, '{}', 1)",
                params![topic, key],
            )
            .unwrap();
    assert_eq!(
        message(db.create_highlight_cards(note, &[card("aaaa")], 2)),
        "the key of that card is taken by another item"
    );
    assert!(db.highlight_cards_made(note).unwrap().is_empty());
}

#[test]
fn a_status_and_a_card_keep_the_row_and_the_card_key_never_comes_from_a_change() {
    let (mut db, note) = setup("A ==cup=={id=aaaa}.");
    db.create_highlight_cards(note, &[card("aaaa")], 2).unwrap();
    // Clearing the note and status leaves the row: it still holds the card.
    db.set_highlight_notes(
        note,
        &[HighlightChange {
            id: "aaaa".into(),
            note: Some(String::new()),
            status: Some(String::new()),
        }],
    )
    .unwrap();
    assert!(db.highlight_notes(note).unwrap()[0].card);
}

fn st(id: &str, status: &str, note: &str) -> HighlightChange {
    HighlightChange {
        id: id.into(),
        note: Some(note.into()),
        status: Some(status.into()),
    }
}

#[test]
fn words_list_the_highlights_with_a_status_or_a_note_page_by_page() {
    let (mut db, first) = setup(
        "==One=={id=aaaa} ==two== ==three=={id=cccc} ==**four**=={id=dddd} ==gone=={id=eeee}",
    );
    db.set_highlight_notes(
        first,
        &[
            st("aaaa", "study", ""),
            st("cccc", "", "drei"),
            st("dddd", "known", "vier"),
            st("zzzz", "known", "not in the text"),
        ],
    )
    .unwrap();
    // A highlight with nothing kept is listed too, with an empty note and status.
    db.create_highlight_cards(first, &[card("eeee")], 2)
        .unwrap();
    let page = db.highlight_words(None, None, 500).unwrap();
    let listed: Vec<(&str, &str, &str, &str)> = page
        .words
        .iter()
        .map(|w| {
            (
                w.id.as_str(),
                w.text.as_str(),
                w.note.as_str(),
                w.status.as_str(),
            )
        })
        .collect();
    assert_eq!(
        listed,
        [
            ("aaaa", "One", "", "study"),
            ("", "two", "", ""),
            ("cccc", "three", "drei", ""),
            ("dddd", "four", "vier", "known"),
            ("eeee", "gone", "", ""),
        ]
    );
    let numbers: Vec<usize> = page.words.iter().map(|w| w.index).collect();
    assert_eq!(numbers, [0, 1, 2, 3, 4]);
    assert_eq!(page.next, None);
    assert!(page.words.iter().all(|w| w.card == (w.id == "eeee")));
    // Once its card is made, a word says so.
    db.create_highlight_cards(first, &[card("cccc")], 3)
        .unwrap();
    let again = db.highlight_words(None, None, 500).unwrap().words;
    let made: Vec<(&str, bool)> = again.iter().map(|w| (w.id.as_str(), w.card)).collect();
    assert_eq!(
        made,
        [
            ("aaaa", false),
            ("", false),
            ("cccc", true),
            ("dddd", false),
            ("eeee", true)
        ]
    );
    assert_eq!(page.words[0].title, "Tea");
    // Pages of two: the cursor goes on inside the note.
    let one = db.highlight_words(None, None, 2).unwrap();
    assert_eq!(one.words.len(), 2);
    let two = db.highlight_words(None, one.next, 2).unwrap();
    assert_eq!(two.words.len(), 2);
    let three = db.highlight_words(None, two.next, 2).unwrap();
    assert_eq!(three.words.len(), 1);
    assert_eq!(three.words[0].id, "eeee");
    assert_eq!(three.next, None);
    // Another topic has none of them.
    let topic: i64 = db
        .conn
        .query_row("SELECT topic_id FROM items WHERE id = ?1", [first], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(
        db.highlight_words(Some(topic), None, 500)
            .unwrap()
            .words
            .len(),
        5
    );
    assert!(
        db.highlight_words(Some(topic + 99), None, 500)
            .unwrap()
            .words
            .is_empty()
    );
}

#[test]
fn two_highlights_of_one_word_share_their_card_in_the_words_list() {
    let (mut db, note) = setup("==cup=={id=aaaa} and ==cup=={id=bbbb}.");
    db.set_highlight_notes(
        note,
        &[st("aaaa", "study", "taza"), st("bbbb", "study", "taza")],
    )
    .unwrap();
    db.create_highlight_cards(note, &[card("aaaa")], 2).unwrap();
    let made: Vec<(String, bool)> = db
        .highlight_words(None, None, 500)
        .unwrap()
        .words
        .into_iter()
        .map(|w| (w.id, w.card))
        .collect();
    assert_eq!(made, [("aaaa".into(), true), ("bbbb".into(), true)]);
}

#[test]
fn words_go_on_across_notes_and_a_page_is_never_larger_than_the_limit() {
    let body: String = (0..600)
        .map(|i| format!("==w{i}=={{id=id{i:04}}} "))
        .collect();
    let (mut db, note) = setup(&body);
    for chunk in (0..600).collect::<Vec<_>>().chunks(500) {
        let list: Vec<HighlightChange> = chunk
            .iter()
            .map(|i| st(&format!("id{i:04}"), "study", ""))
            .collect();
        db.set_highlight_notes(note, &list).unwrap();
    }
    let json = r#"{"version":1,"topic":["T"],"items":[
            {"type":"note","key":"m","title":"More","body":"==later=={id=llll}"}]}"#;
    db.import(
        json,
        "mcp:test",
        ImportOptions {
            create_topics: true,
            update_existing: false,
        },
        2,
    )
    .unwrap();
    let second: i64 = db
        .conn
        .query_row("SELECT id FROM items WHERE key = 'm'", [], |r| r.get(0))
        .unwrap();
    db.set_highlight_notes(second, &[st("llll", "known", "")])
        .unwrap();
    let first = db.highlight_words(None, None, 10_000).unwrap();
    assert_eq!(first.words.len(), MAX_WORDS_PER_PAGE);
    let rest = db.highlight_words(None, first.next, 10_000).unwrap();
    assert_eq!(rest.words.len(), 101);
    assert_eq!(rest.words.last().unwrap().text, "later");
    assert_eq!(rest.words[0].text, "w500");
    assert_eq!(rest.next, None);
}

/// Writes a body straight into the stored note, as a build before the dedupe could have left it.
fn store_raw(db: &Db, id: i64, body: &str) {
    let content = serde_json::json!({"type":"note","key":"n","tags":[],"title":"Tea","body":body});
    db.conn
        .execute(
            "UPDATE items SET content = ?1 WHERE id = ?2",
            params![content.to_string(), id],
        )
        .unwrap();
}

#[test]
fn saving_a_copied_highlight_keeps_its_id_on_the_first_only() {
    let (mut db, note) = setup("A ==cup=={id=aaaa} of tea.");
    db.set_highlight_notes(note, &[st("aaaa", "study", "taza")])
        .unwrap();
    update(
        &mut db,
        note,
        "A ==cup=={id=aaaa} of tea. A ==cup=={blue id=aaaa}.",
    );
    let content: String = db
        .conn
        .query_row("SELECT content FROM items WHERE id = ?1", [note], |r| {
            r.get(0)
        })
        .unwrap();
    assert!(content.contains("A ==cup=={id=aaaa} of tea. A ==cup=={blue}."));
    let words = db.highlight_words(None, None, 500).unwrap().words;
    // Both highlights are listed; only the first keeps the id and the note.
    assert_eq!(words.len(), 2);
    assert_eq!(
        (words[0].id.as_str(), words[0].note.as_str()),
        ("aaaa", "taza")
    );
    assert_eq!((words[1].id.as_str(), words[1].note.as_str()), ("", ""));
}

#[test]
fn a_stored_repeated_id_makes_no_card_and_no_word() {
    let (mut db, note) = setup("A ==cup=={id=aaaa} of ==tea=={id=bbbb}.");
    db.set_highlight_notes(
        note,
        &[st("aaaa", "study", "taza"), st("bbbb", "known", "")],
    )
    .unwrap();
    store_raw(
        &db,
        note,
        "A ==cup=={id=aaaa} of ==tea=={id=bbbb} and ==milk=={id=aaaa}.",
    );
    assert_eq!(
        message(db.create_highlight_cards(note, &[card("bbbb"), card("aaaa")], 2)),
        "that highlight is in this note more than once; edit the note and save it again"
    );
    assert_eq!(cards(&db), 0);
    db.create_highlight_cards(note, &[card("bbbb")], 2).unwrap();
    let words = db.highlight_words(None, None, 500).unwrap().words;
    let ids: Vec<&str> = words.iter().map(|w| w.id.as_str()).collect();
    // The repeated id carries nothing, and the listing says which highlight is which by its number.
    assert_eq!(ids, ["", "bbbb", ""]);
    assert!(words.iter().all(|w| w.note.is_empty() || w.id == "bbbb"));
    // Only "tea" has a card; "cup" and "milk" are looked up by their own text.
    assert_eq!(db.highlight_cards_made(note).unwrap(), [1]);
}

#[test]
fn a_development_table_altered_by_hand_works() {
    // A profile made at schema 3 before these columns: `note` has no default, and the two columns were added with
    // ALTER TABLE, as the plan says to do after a backup.
    let (mut db, note) = setup("A ==cup=={id=aaaa} of ==tea=={id=bbbb}.");
    db.conn
            .execute_batch(
                "DROP TABLE highlight_notes;
                 CREATE TABLE highlight_notes (
                   item_id INTEGER NOT NULL REFERENCES items(id) ON DELETE CASCADE,
                   hid TEXT NOT NULL CHECK (length(hid) BETWEEN 4 AND 16),
                   note TEXT NOT NULL,
                   PRIMARY KEY (item_id, hid));
                 ALTER TABLE highlight_notes ADD COLUMN status TEXT NOT NULL DEFAULT '' CHECK (status IN ('', 'study', 'known'));
                 ALTER TABLE highlight_notes ADD COLUMN card_key TEXT NOT NULL DEFAULT '';",
            )
            .unwrap();
    db.set_highlight_notes(note, &[st("aaaa", "study", "")])
        .unwrap();
    db.set_highlight_notes(
        note,
        &[HighlightChange {
            id: "bbbb".into(),
            note: None,
            status: Some("known".into()),
        }],
    )
    .unwrap();
    db.create_highlight_cards(note, &[card("aaaa"), card("bbbb")], 2)
        .unwrap();
    assert_eq!(db.highlight_words(None, None, 500).unwrap().words.len(), 2);
    assert!(db.highlight_notes(note).unwrap().iter().all(|r| r.card));
}
