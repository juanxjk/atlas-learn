use super::*;
use crate::ImportOptions;

const ID: &str = "abcDEF_12-x";

fn db_with_note() -> (Db, i64) {
    let mut db = Db::in_memory().unwrap();
    let json = r#"{"version":1,"topic":["T"],"items":[
            {"type":"note","key":"n","title":"Tea","body":"A cup of tea."},
            {"type":"card","key":"c","front":"f","back":"b"}]}"#;
    let options = ImportOptions {
        create_topics: true,
        update_existing: false,
    };
    db.import(json, "mcp:test", options, 1).unwrap();
    let id = db
        .conn
        .query_row("SELECT id FROM items WHERE key = 'n'", [], |r| r.get(0))
        .unwrap();
    (db, id)
}

fn card_id(db: &Db) -> i64 {
    db.conn
        .query_row("SELECT id FROM items WHERE key = 'c'", [], |r| r.get(0))
        .unwrap()
}

fn input(lines: Vec<Line>) -> VideoInput {
    VideoInput {
        video_id: ID.into(),
        title: "A talk".into(),
        lang: "en".into(),
        source: "pasted".into(),
        transcript: lines,
    }
}

fn line(t: Option<u32>, text: &str) -> Line {
    Line {
        t,
        text: text.into(),
    }
}

fn items_state(db: &Db) -> (i64, String) {
    db.conn
        .query_row(
            "SELECT revision, content FROM items WHERE key = 'n'",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap()
}

#[test]
fn video_limits_hold_at_the_limit_and_fail_one_over() {
    // 1,000,000 characters in 20,000 lines of 50.
    let line50 = "a".repeat(50);
    let at: String = (0..20_000).map(|_| format!("{line50}\n")).collect();
    assert_eq!(parse_transcript(&at).unwrap().len(), 20_000);
    let over: String = (0..20_001).map(|_| "a\n").collect();
    assert!(parse_transcript(&over).is_err(), "20,001 lines");
    // A line of 2,000 code points, and 2,001.
    assert!(parse_transcript(&"a".repeat(2_000)).is_ok());
    assert!(parse_transcript(&"a".repeat(2_001)).is_err());
    // Emoji count as one character each, not as bytes or UTF-16 units.
    assert!(parse_transcript(&"😀".repeat(2_000)).is_ok());
    assert!(parse_transcript(&"😀".repeat(2_001)).is_err());
    // 500 lines of 2,000 is exactly 1,000,000; one more character is over.
    let full: String = (0..500)
        .map(|_| format!("{}\n", "a".repeat(2_000)))
        .collect();
    assert_eq!(parse_transcript(&full).unwrap().len(), 500);
    assert!(parse_transcript(&format!("{full}a")).is_err());
    // Title: 300 and 301.
    let (mut db, id) = db_with_note();
    let mut v = input(vec![]);
    v.title = "t".repeat(300);
    db.set_video(id, &v).unwrap();
    v.title = "t".repeat(301);
    assert!(db.set_video(id, &v).is_err());
    assert_eq!(db.video_of(id, ID).unwrap().unwrap().title.len(), 300);
}

#[test]
fn the_limit_counts_the_text_after_nfc() {
    // Two code points that fold to one: 2,000 of them make a 2,000-character line.
    let text = "e\u{301}".repeat(2_000);
    let lines = parse_transcript(&text).unwrap();
    assert_eq!(lines[0].text.chars().count(), 2_000);
    assert_eq!(lines[0].text, "é".repeat(2_000));
}

#[test]
fn empty_and_minimal_transcripts() {
    assert!(parse_transcript("").unwrap().is_empty());
    assert!(parse_transcript("  \n\t\n\r\n").unwrap().is_empty());
    assert_eq!(
        parse_transcript("0:00 a\n").unwrap(),
        vec![line(Some(0), "a")]
    );
    assert_eq!(
        parse_transcript("hello").unwrap(),
        vec![line(None, "hello")]
    );
    // A time alone is a line with no text, so it is dropped.
    assert!(parse_transcript("1:30").unwrap().is_empty());
}

#[test]
fn controls_are_refused_and_line_endings_are_normalized() {
    for bad in [
        "a\u{0}b",
        "a\u{1b}[31m",
        "a\u{85}b",
        "a\u{2028}b",
        "a\u{202e}b",
        "a\u{2067}b",
    ] {
        assert!(parse_transcript(bad).is_err(), "{bad:?}");
    }
    let lines = parse_transcript("\u{feff}0:01 one\r\n0:02\ttwo\r0:03 three").unwrap();
    assert_eq!(
        lines,
        vec![
            line(Some(1), "one"),
            line(Some(2), "two"),
            line(Some(3), "three")
        ]
    );
    // A zero-width space or a direction mark is allowed in a caption, not in a title.
    assert!(parse_transcript("a\u{200f}b").is_ok());
    let (mut db, id) = db_with_note();
    let mut v = input(vec![]);
    v.title = "a\u{202e}b".into();
    assert!(db.set_video(id, &v).is_err());
    v.title = "a\u{200b}b".into();
    assert!(db.set_video(id, &v).is_err());
    v.title = "a\nb".into();
    assert!(db.set_video(id, &v).is_err());
}

#[test]
fn times_are_pinned() {
    for (text, want) in [
        ("0:00", Some(0)),
        ("00:00", Some(0)),
        ("59:59", Some(3599)),
        ("1:02:03", Some(3723)),
        ("99:59:59", Some(MAX_SECONDS)),
        ("60:00", None),
        ("1:60", None),
        ("1:5", None),
        ("-1:00", None),
        ("100:00:00", None),
        ("1:02:03.500", None),
        ("99999999999:00", None),
        ("١:٠٠", None),
        ("１:００", None),
    ] {
        assert_eq!(parse_time(text), want, "{text}");
    }
    assert_eq!(format_time(0), "0:00");
    assert_eq!(format_time(90), "1:30");
    assert_eq!(format_time(3600), "1:00:00");
    // A stored time round-trips, and text that looks like a time stays text.
    let lines = parse_transcript("1:30 12:30 is lunch\n12:30 is lunch").unwrap();
    assert_eq!(
        lines,
        vec![
            line(Some(90), "12:30 is lunch"),
            line(Some(750), "is lunch")
        ]
    );
    let (mut db, id) = db_with_note();
    db.set_video(id, &input(vec![line(None, "12:30 is lunch")]))
        .unwrap();
    let back = db.video_of(id, ID).unwrap().unwrap();
    assert_eq!(back.transcript, vec![line(None, "12:30 is lunch")]);
}

#[test]
fn hostile_text_is_stored_as_text_and_changes_nothing_else() {
    let (mut db, id) = db_with_note();
    let before = items_state(&db);
    let hostile = [
        "<script>alert(1)</script>",
        "<img src=x onerror=alert(1)>",
        "javascript:alert(1)",
        "[x](javascript:alert(1))",
        "==w=={id=abcd}",
        r"$\def\x{}$",
    ];
    let lines: Vec<Line> = hostile.iter().map(|t| line(Some(1), t)).collect();
    let mut v = input(lines.clone());
    v.title = "<b>t</b> ==w=={id=abcd}".into();
    db.set_video(id, &v).unwrap();
    let back = db.video_of(id, ID).unwrap().unwrap();
    assert_eq!(back.transcript, lines);
    assert_eq!(back.title, v.title);
    assert_eq!(
        items_state(&db),
        before,
        "no revision, no change to the item"
    );
    assert!(db.highlight_notes(id).unwrap().is_empty());
}

#[test]
fn only_a_note_can_have_a_video() {
    let (mut db, note) = db_with_note();
    let card = card_id(&db);
    for bad in [card, 0, -1, 9999] {
        assert!(db.set_video(bad, &input(vec![])).is_err(), "{bad}");
    }
    assert!(db.video_of(card, ID).unwrap().is_none());
    assert!(db.video_of(note, ID).unwrap().is_none());
    let rows: i64 = db
        .conn
        .query_row("SELECT count(*) FROM video_transcripts", [], |r| r.get(0))
        .unwrap();
    assert_eq!(rows, 0);
}

#[test]
fn a_bad_id_language_or_source_is_refused() {
    let (mut db, id) = db_with_note();
    for bad_id in [
        "abc",
        "abcDEF_12-xy",
        "abcDEF_12-?",
        "abc?list=PL",
        "a/../../xyz",
        "",
    ] {
        let mut v = input(vec![]);
        v.video_id = bad_id.into();
        assert!(db.set_video(id, &v).is_err(), "{bad_id:?}");
    }
    let mut v = input(vec![]);
    v.lang = "en\"><x".into();
    assert!(db.set_video(id, &v).is_err());
    v.lang = "x".repeat(36);
    assert!(db.set_video(id, &v).is_err());
    v.lang = "pt-BR".into();
    v.source = "evil".into();
    assert!(db.set_video(id, &v).is_err());
    assert!(
        db.video_of(id, ID).unwrap().is_none(),
        "nothing was written"
    );
}

#[test]
fn deleting_the_item_deletes_its_video_and_a_new_note_does_not_inherit_it() {
    let (mut db, id) = db_with_note();
    db.set_video(id, &input(vec![line(Some(1), "a")])).unwrap();
    db.conn.execute("PRAGMA foreign_keys = ON", []).unwrap();
    // As undo does: the item's schedule and revisions go first.
    for sql in [
        "DELETE FROM schedule WHERE item_id = ?1",
        "DELETE FROM item_revisions WHERE item_id = ?1",
        "DELETE FROM items WHERE id = ?1",
    ] {
        db.conn.execute(sql, [id]).unwrap();
    }
    let rows: i64 = db
        .conn
        .query_row("SELECT count(*) FROM video_transcripts", [], |r| r.get(0))
        .unwrap();
    assert_eq!(rows, 0);
    // The id is free again for the next note, which starts with no video.
    let json = r#"{"version":1,"topic":["T"],"items":[
            {"type":"note","key":"m","title":"M","body":"b"}]}"#;
    let options = ImportOptions {
        create_topics: true,
        update_existing: false,
    };
    db.import(json, "mcp:test", options, 2).unwrap();
    let new: i64 = db
        .conn
        .query_row("SELECT id FROM items WHERE key = 'm'", [], |r| r.get(0))
        .unwrap();
    assert!(db.video_of(new, ID).unwrap().is_none());
}

#[test]
fn undoing_a_batch_keeps_a_note_with_a_video_and_removes_the_other() {
    let mut db = Db::in_memory().unwrap();
    let json = r#"{"version":1,"topic":["T"],"items":[
            {"type":"note","key":"a","title":"A","body":"x"},
            {"type":"note","key":"b","title":"B","body":"y"}]}"#;
    let options = ImportOptions {
        create_topics: true,
        update_existing: false,
    };
    db.import(json, "mcp:test", options, 1).unwrap();
    let batch = db.agent_batches().unwrap()[0].id;
    let a: i64 = db
        .conn
        .query_row("SELECT id FROM items WHERE key = 'a'", [], |r| r.get(0))
        .unwrap();
    db.set_video(a, &input(vec![line(Some(1), "a")])).unwrap();
    let report = db.undo_batch(batch).unwrap();
    assert_eq!((report.removed, report.kept), (1, 1), "{report:?}");
    assert!(db.video_of(a, ID).unwrap().is_some());
    let left: i64 = db
        .conn
        .query_row("SELECT count(*) FROM items", [], |r| r.get(0))
        .unwrap();
    assert_eq!(left, 1);
}

#[test]
fn an_update_by_key_leaves_the_video_alone_and_a_second_run_is_unchanged() {
    let (mut db, id) = db_with_note();
    db.set_video(id, &input(vec![line(Some(1), "a")])).unwrap();
    let json = r#"{"version":1,"topic":["T"],"items":[
            {"type":"note","key":"n","title":"Tea","body":"A new body."}]}"#;
    let options = ImportOptions {
        create_topics: true,
        update_existing: true,
    };
    let first = db.import(json, "mcp:test", options, 2).unwrap();
    assert_eq!(first.updated, 1);
    assert!(db.video_of(id, ID).unwrap().is_some());
    let second = db.import(json, "mcp:test", options, 3).unwrap();
    assert_eq!((second.updated, second.unchanged), (0, 1));
    assert_eq!(db.video_of(id, ID).unwrap().unwrap().transcript.len(), 1);
}

#[test]
fn search_never_reads_the_video() {
    let (mut db, id) = db_with_note();
    let mut v = input(vec![line(Some(1), "zebrafish")]);
    v.title = "quokka".into();
    db.set_video(id, &v).unwrap();
    for word in ["zebrafish", "quokka"] {
        assert!(db.search_items(word, None, 10).unwrap().hits.is_empty());
    }
    assert_eq!(db.search_items("tea", None, 10).unwrap().hits.len(), 1);
}

#[test]
fn a_failed_write_changes_nothing_and_a_replace_works() {
    let (mut db, id) = db_with_note();
    db.set_video(id, &input(vec![line(Some(1), "first")]))
        .unwrap();
    let mut bad = input(vec![line(Some(1), "second")]);
    bad.title = "a\u{0}b".into();
    assert!(db.set_video(id, &bad).is_err());
    assert_eq!(
        db.video_of(id, ID).unwrap().unwrap().transcript,
        vec![line(Some(1), "first")]
    );
    let mut next = input(vec![line(Some(2), "second")]);
    next.source = "fetched".into();
    db.set_video(id, &next).unwrap();
    let back = db.video_of(id, ID).unwrap().unwrap();
    assert_eq!(back.source, "fetched");
    assert_eq!(back.transcript, vec![line(Some(2), "second")]);
}

#[test]
fn a_stored_row_is_held_to_the_same_rules_when_read_back() {
    let (db, id) = db_with_note();
    let put = |transcript: &str| {
        db.conn
            .execute("DELETE FROM video_transcripts", [])
            .unwrap();
        db.conn
            .execute(
                "INSERT INTO video_transcripts (item_id, video_id, title, lang, source, transcript)
                     VALUES (?1, ?2, 't', 'en', 'pasted', ?3)",
                params![id, ID, transcript],
            )
            .unwrap();
    };
    // Lines the storing code would have refused.
    put(r#"[{"t":1,"text":"a\u202eb"}]"#);
    assert!(db.video_of(id, ID).is_err(), "bidi override");
    put(r#"[{"t":1,"text":"a\u0001b"}]"#);
    assert!(db.video_of(id, ID).is_err(), "control character");
    put(r#"[{"t":4000000,"text":"late"}]"#);
    assert!(db.video_of(id, ID).is_err(), "time over the largest");
    let many = format!("[{}]", vec![r#"{"t":1,"text":"x"}"#; 20_001].join(","));
    put(&many);
    assert!(db.video_of(id, ID).is_err(), "more lines than allowed");
    put(r#"[{"t":1,"text":"ok"}]"#);
    assert!(db.video_of(id, ID).is_ok());
    // Size is bytes: multibyte text and a NUL cannot hide a heavy value.
    let heavy = format!(r#"[{{"t":1,"text":"{}"}}]"#, "é".repeat(4_100_000));
    put(&heavy);
    assert!(db.video_of(id, ID).is_err(), "multibyte over the cap");
    let nul = format!("[\u{0}{}", "a".repeat(8_100_000));
    db.conn
        .execute("DELETE FROM video_transcripts", [])
        .unwrap();
    db.conn
        .execute(
            "INSERT INTO video_transcripts (item_id, video_id, title, lang, source, transcript)
                 VALUES (?1, ?2, 't', 'en', 'pasted', ?3)",
            params![id, ID, nul],
        )
        .unwrap();
    assert!(db.video_of(id, ID).is_err(), "a NUL does not hide the size");
    // A title that is heavy in bytes.
    db.conn
        .execute("DELETE FROM video_transcripts", [])
        .unwrap();
    db.conn
        .execute(
            "INSERT INTO video_transcripts (item_id, video_id, title, lang, source, transcript)
                 VALUES (?1, ?2, ?3, 'en', 'pasted', '[]')",
            params![id, ID, "é".repeat(5_000)],
        )
        .unwrap();
    assert!(db.video_of(id, ID).is_err());
}

#[test]
fn a_hostile_database_row_never_reaches_the_interface() {
    let (db, id) = db_with_note();
    let put = |video_id: &str, source: &str, lang: &str, transcript: &str| {
        db.conn
            .execute("DELETE FROM video_transcripts", [])
            .unwrap();
        db.conn
            .execute(
                "INSERT INTO video_transcripts (item_id, video_id, title, lang, source, transcript)
                     VALUES (?1, ?2, 't', ?3, ?4, ?5)",
                params![id, video_id, lang, source, transcript],
            )
            .unwrap();
    };
    put(ID, "pasted", "en", "[]");
    assert!(db.video_of(id, ID).unwrap().is_some());
    // 11 characters, but not an id.
    for bad in ["abc?list=PL", "a/../../xyz", "<script>xx>"] {
        put(bad, "pasted", "en", "[]");
        assert!(db.video_of(id, bad).is_err(), "{bad}");
    }
    put(ID, "pasted", "en\"><x", "[]");
    assert!(db.video_of(id, ID).is_err());
    put(ID, "pasted", "en", "not json");
    assert!(db.video_of(id, ID).is_err());
    // The table itself refuses a source it does not know and an id of the wrong length.
    assert!(
        db.conn
            .execute(
                "INSERT INTO video_transcripts (item_id, video_id, source) VALUES (?1, ?2, 'evil')",
                params![id + 100, ID],
            )
            .is_err()
    );
    // A transcript too heavy to read back.
    let heavy = format!("[{{\"t\":1,\"text\":\"{}\"}}]", "a".repeat(8_100_000));
    put(ID, "pasted", "en", &heavy);
    assert!(db.video_of(id, ID).is_err());
}

/// The same table is read by `videoTime.test.ts`, so both languages read a time the same way.
#[test]
fn times_match_the_shared_table() {
    let table: serde_json::Value = serde_json::from_str(include_str!(
        "../../../../../testdata/video_time_cases.json"
    ))
    .unwrap();
    let parse = table["parse"].as_array().unwrap();
    assert!(parse.len() >= 30);
    for case in parse {
        let text = case["text"].as_str().unwrap();
        let want = case["seconds"].as_u64().map(|s| s as u32);
        assert_eq!(parse_time(text), want, "parse {text:?}");
    }
    for case in table["format"].as_array().unwrap() {
        let seconds = case["seconds"].as_u64().unwrap() as u32;
        assert_eq!(format_time(seconds), case["text"].as_str().unwrap());
        assert_eq!(parse_time(&format_time(seconds)), Some(seconds));
    }
}

fn texts(lines: &[Line]) -> Vec<(Option<u32>, &str)> {
    lines.iter().map(|l| (l.t, l.text.as_str())).collect()
}

#[test]
fn webvtt_becomes_timed_lines() {
    let vtt = "\u{feff}WEBVTT\r\nKind: captions\r\nLanguage: en\r\n\r\nSTYLE\r\n::cue { color: red }\r\n\r\nNOTE a comment\r\n\r\nintro-1\r\n00:00:01.000 --> 00:00:03.500 align:start position:0%\r\n<c.colorE5E5E5>Hello</c> <00:00:02.000><c>there</c>\r\n\r\n2\r\n01:05.250 --> 01:08.000\r\n[Music]\r\nsecond &amp; line &lt;b&gt;\r\n\r\n01:02:03.000 --> 01:02:04.000\r\n&amp;lt; once\r\n";
    let lines = transcript_from_paste(vtt).unwrap();
    assert_eq!(
        texts(&lines),
        vec![
            (Some(1), "Hello there"),
            (Some(65), "[Music] second & line <b>"),
            (Some(3723), "&lt; once"),
        ]
    );
}

#[test]
fn srt_becomes_timed_lines() {
    let srt = "1\n00:00:00,500 --> 00:00:02,000\nFirst line\n\n2\n00:00:02,500 --> 00:00:04,000\nSecond\nover two lines\n\n10\n00:10:00,000 --> 00:10:01,000\nTen minutes\n";
    assert_eq!(
        texts(&transcript_from_paste(srt).unwrap()),
        vec![
            (Some(0), "First line"),
            (Some(2), "Second over two lines"),
            (Some(600), "Ten minutes"),
        ]
    );
}

#[test]
fn a_cue_with_hostile_text_stays_text() {
    let vtt = "WEBVTT\n\n00:00:01.000 --> 00:00:02.000\n<script>alert(1)</script><img src=x onerror=alert(2)> a < b > c\n";
    let lines = transcript_from_paste(vtt).unwrap();
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].text, "alert(1) a < b > c");
    // A control character in a cue is refused like anywhere else.
    assert!(transcript_from_paste("WEBVTT\n\n00:00:01.000 --> 00:00:02.000\nbad\u{7}\n").is_err());
}

#[test]
fn a_cue_time_that_is_not_one_is_refused_with_nothing_kept() {
    for bad in [
        "xx:00 --> 00:02\ntext",
        "1 --> 2\ntext",
        "00:75:00.000 --> 00:76:00.000\ntext",
        "100:00:00.000 --> 100:00:01.000\ntext",
        "-0:01 --> 0:02\ntext",
        "٠٠:٠١ --> 00:02\ntext",
    ] {
        assert!(transcript_from_paste(bad).is_err(), "{bad}");
    }
}

#[test]
fn the_show_transcript_copy_joins_each_time_to_its_text() {
    let copy = "0:00\nHello and welcome\n0:03\n[Music]\n1:02:03\nvery late\n\n12:30 stays as it is\nand an untimed line\n";
    assert_eq!(
        texts(&transcript_from_paste(copy).unwrap()),
        vec![
            (Some(0), "Hello and welcome"),
            (Some(3), "[Music]"),
            (Some(3723), "very late"),
            (Some(750), "stays as it is"),
            (None, "and an untimed line"),
        ]
    );
}

#[test]
fn plain_pasted_text_goes_through_unchanged() {
    let plain = "\u{feff}0:05 hello\r\n\r\nno time\r\n1:00 [Music]\r\n";
    assert_eq!(
        texts(&transcript_from_paste(plain).unwrap()),
        vec![(Some(5), "hello"), (None, "no time"), (Some(60), "[Music]")]
    );
    assert!(transcript_from_paste("").unwrap().is_empty());
    assert!(transcript_from_paste("WEBVTT\n").unwrap().is_empty());
    // The same limits as `parse_transcript`.
    let over: String = (0..20_001).map(|_| "a\n").collect();
    assert!(transcript_from_paste(&over).is_err());
}
