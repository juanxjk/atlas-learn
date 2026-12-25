use std::fs;
use std::path::PathBuf;

use atlas_core::Error;
use atlas_core::profiles::Profiles;
use atlas_github::archive::{Manifest, Study, StudyFile};
use atlas_github::{SOURCE, check, import};
use serde_json::json;

const NOW: i64 = 1_800_000_000;

struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!("atlas-study-{:x}", rand::random::<u64>()));
        fs::create_dir_all(&path).unwrap();
        Folder(path)
    }

    fn store(&self) -> Profiles {
        Profiles::new(self.0.join("atlas.db")).unwrap()
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn study(name: &str, files: &[(&str, String)]) -> Study {
    Study {
        manifest: Manifest {
            name: name.to_string(),
            description: Some("About".into()),
            language: Some("en".into()),
            content: "content".into(),
        },
        files: files
            .iter()
            .map(|(path, json)| StudyFile {
                path: path.to_string(),
                json: json.clone(),
            })
            .collect(),
    }
}

fn payload(topic: &[&str], items: serde_json::Value) -> String {
    json!({ "version": 1, "topic": topic, "items": items }).to_string()
}

fn challenge() -> serde_json::Value {
    json!({
        "type": "challenge", "title": "c", "difficulty": "easy", "prompt": "Return it.",
        "function": "same", "starter": { "lua": "function same(x) end" },
        "tests": [{ "args": [2.0], "expected": 2.0 }]
    })
}

fn names(store: &Profiles) -> Vec<String> {
    store
        .load()
        .unwrap()
        .profiles
        .into_iter()
        .map(|p| p.name)
        .collect()
}

#[test]
fn the_summary_counts_what_is_in_the_study() {
    let found = check(&study(
        "Calculus",
        &[
            (
                "content/a.json",
                payload(
                    &["Math", "Limits"],
                    json!([
                        { "type": "note", "title": "n", "body": "b" },
                        { "type": "card", "front": "f", "back": "b" },
                        { "type": "card", "front": "f2", "back": "b" },
                        { "type": "multiple_choice", "prompt": "p",
                          "options": [{ "text": "a", "correct": true }, { "text": "b", "correct": false, "explanation": "no" }] }
                    ]),
                ),
            ),
            ("content/b.json", payload(&["Math"], json!([challenge()]))),
        ],
    ))
    .unwrap();
    assert_eq!(found.name, "Calculus");
    assert_eq!((found.files, found.items), (2, 5));
    assert_eq!(
        (
            found.notes,
            found.cards,
            found.questions,
            found.challenges,
            found.code_files,
            found.drawings
        ),
        (1, 2, 1, 1, 0, 0)
    );
    assert_eq!(found.topics, ["Math", "Math / Limits"]);
    assert_eq!(found.topics_total, 2);
}

#[test]
fn checking_saves_nothing() {
    let folder = Folder::new();
    let store = folder.store();
    let before = names(&store);
    check(&study(
        "S",
        &[(
            "content/a.json",
            payload(
                &["A"],
                json!([{ "type": "note", "title": "n", "body": "b" }]),
            ),
        )],
    ))
    .unwrap();
    assert_eq!(names(&store), before);
}

#[test]
fn files_that_do_not_follow_the_format_are_reported_by_path() {
    let bad = payload(
        &["A"],
        json!([{ "type": "note", "title": "", "body": "b" }]),
    );
    let good = payload(
        &["A"],
        json!([{ "type": "note", "title": "t", "body": "b" }]),
    );
    let err = check(&study(
        "S",
        &[
            ("content/good.json", good),
            ("content/bad.json", bad),
            ("content/worse.json", "not json".into()),
        ],
    ))
    .unwrap_err();
    let Error::Invalid(lines) = err else {
        panic!("{err:?}")
    };
    assert!(
        lines.iter().any(|l| l.starts_with("content/bad.json: ")),
        "{lines:?}"
    );
    assert!(
        lines.iter().any(|l| l.starts_with("content/worse.json: ")),
        "{lines:?}"
    );
    assert!(lines.iter().all(|l| !l.starts_with("content/good.json")));
}

#[test]
fn a_file_of_a_newer_format_makes_the_study_newer() {
    let newer = r#"{"version":2,"topic":["T"],"items":[]}"#.to_string();
    let error = check(&study("s", &[("content/a.json", newer)])).unwrap_err();
    assert!(error.to_string().contains("newer version"), "{error}");
}

#[test]
fn the_same_key_with_other_content_in_two_files_is_refused() {
    let one = payload(
        &["A"],
        json!([{ "type": "card", "key": "k", "front": "f1", "back": "b" }]),
    );
    let two = payload(
        &["A"],
        json!([{ "type": "card", "key": "k", "front": "f2", "back": "b" }]),
    );
    let err = check(&study(
        "S",
        &[("content/1.json", one.clone()), ("content/2.json", two)],
    ))
    .unwrap_err();
    assert!(matches!(err, Error::ExistingKeys(_)), "{err:?}");
    // identical content in two files is only unchanged
    assert!(
        check(&study(
            "S",
            &[("content/1.json", one.clone()), ("content/2.json", one)]
        ))
        .is_ok()
    );
}

#[test]
fn an_import_makes_a_new_profile_named_from_the_manifest() {
    let folder = Folder::new();
    let store = folder.store();
    let profile = import(
        &store,
        &study(
            "Calculus",
            &[(
                "content/a.json",
                payload(
                    &["A"],
                    json!([{ "type": "note", "title": "n", "body": "b" }]),
                ),
            )],
        ),
        NOW,
    )
    .unwrap();
    assert_eq!(profile.name, "Calculus");
    assert!(names(&store).contains(&"Calculus".to_string()));
    let db = store.open(&profile.id, NOW).unwrap();
    assert_eq!(db.topics(NOW).unwrap().len(), 1);
}

#[test]
fn importing_the_same_study_twice_makes_two_profiles() {
    let folder = Folder::new();
    let store = folder.store();
    let s = study(
        "Same",
        &[(
            "content/a.json",
            payload(
                &["A"],
                json!([{ "type": "note", "title": "n", "body": "b" }]),
            ),
        )],
    );
    let one = import(&store, &s, NOW).unwrap();
    let two = import(&store, &s, NOW).unwrap();
    assert_eq!((one.name.as_str(), two.name.as_str()), ("Same", "Same (2)"));
}

#[test]
fn a_challenge_from_a_study_is_not_shipped() {
    assert_eq!(SOURCE, "github");
    let folder = Folder::new();
    let store = folder.store();
    let profile = import(
        &store,
        &study(
            "C",
            &[("content/c.json", payload(&["C"], json!([challenge()])))],
        ),
        NOW,
    )
    .unwrap();
    let db = store.open(&profile.id, NOW).unwrap();
    let list = db.challenges().unwrap();
    assert_eq!(list.len(), 1);
    assert!(!list[0].shipped);
}

#[test]
fn a_failing_file_leaves_no_profile_behind() {
    let folder = Folder::new();
    let store = folder.store();
    let before = names(&store);
    let good = payload(
        &["A"],
        json!([{ "type": "note", "title": "n", "body": "b" }]),
    );
    // import() does not re-check: it must still leave nothing if a file is refused midway
    let result = import(
        &store,
        &study(
            "Half",
            &[
                ("content/a.json", good),
                ("content/b.json", "{ nope".into()),
            ],
        ),
        NOW,
    );
    assert!(result.is_err());
    assert_eq!(names(&store), before);
}

#[test]
fn hostile_text_in_the_manifest_is_only_data() {
    let name = "<script>alert(1)</script>";
    let found = check(&study(name, &[("content/a.json", payload(&["<img onerror=x>"], json!([{ "type": "note", "title": "<b>t</b>", "body": "[x](javascript:alert(1))" }])))])).unwrap();
    assert_eq!(found.name, name);
    assert_eq!(found.topics, ["<img onerror=x>"]);
}
