use atlas_github::archive::{Manifest, StudyFile};

use super::*;

fn study(name: &str) -> Study {
    Study {
        manifest: Manifest {
            name: name.into(),
            description: None,
            language: None,
            content: "content".into(),
        },
        files: vec![StudyFile {
            path: "content/a.json".into(),
            json: "{}".into(),
        }],
    }
}

#[test]
fn only_the_token_of_the_last_preview_works() {
    let held = Preview::default();
    let first = held.put(study("one"));
    let second = held.put(study("two"));
    assert_ne!(first, second);
    assert_eq!(
        held.with(&first, |_| Ok(())).unwrap_err().code,
        "preview_gone"
    );
    assert_eq!(held.with("", |_| Ok(())).unwrap_err().code, "preview_gone");
    assert_eq!(
        held.with(&second, |s| Ok(s.manifest.name.clone()))
            .map_err(|e| e.code)
            .unwrap(),
        "two"
    );
}

#[test]
fn a_finished_import_drops_the_study_but_a_failed_one_keeps_it() {
    let held = Preview::default();
    let token = held.put(study("one"));
    let failed = held.with(&token, |_| {
        Err::<(), _>(atlas_core::Error::Rejected("no".into()))
    });
    assert_eq!(failed.unwrap_err().code, "rejected");
    assert!(held.with(&token, |_| Ok(())).is_ok());
    assert_eq!(
        held.with(&token, |_| Ok(())).unwrap_err().code,
        "preview_gone"
    );
}

#[test]
fn cancelling_drops_the_study() {
    let held = Preview::default();
    let token = held.put(study("one"));
    held.clear();
    assert_eq!(
        held.with(&token, |_| Ok(())).unwrap_err().code,
        "preview_gone"
    );
}

#[test]
fn a_fetch_error_keeps_its_code_and_params() {
    let failure = Failure::from(FetchError::Archive(atlas_github::ArchiveError::NotText(
        "a.json".into(),
    )));
    assert_eq!(failure.code, "archive_not_text");
    assert_eq!(
        failure.params.get("path").map(String::as_str),
        Some("a.json")
    );
}

fn session_in(dir: &std::path::Path) -> App {
    let store = atlas_core::profiles::Profiles::new(dir.join("atlas.db")).unwrap();
    App(Ok(Mutex::new(
        atlas_core::profiles::Session::start(store, 1_800_000_000).unwrap(),
    )))
}

fn temp() -> std::path::PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("atlas-export-cmd-{nanos}"));
    std::fs::create_dir_all(dir.join("out")).unwrap();
    dir
}

#[test]
fn exports_only_what_the_user_made_from_the_open_profile() {
    let dir = temp();
    let app = session_in(&dir);
    let id = app.session().unwrap().list().unwrap().active.unwrap();
    // the example studies of the default profile came with the app and are not exported
    let only_examples = export(&app, &id, &dir.join("out"));
    let note = r#"{"version":1,"topic":["Mine"],"items":[{"type":"note","key":"n","title":"t","body":"b"}]}"#;
    let options = atlas_core::ImportOptions {
        create_topics: true,
        update_existing: false,
    };
    app.with(&id, |db| db.import(note, "app", options, 1_800_000_000))
        .unwrap();
    if let Err(failure) = only_examples {
        assert_eq!(failure.code, "export_empty");
    }
    let done = export(&app, &id, &dir.join("out"))
        .map_err(|e| e.code)
        .unwrap();
    assert_eq!((done.files, done.items), (1, 1));
    assert!(
        std::path::Path::new(&done.folder)
            .join("atlas-learn.json")
            .exists()
    );
    // the same name is never written over
    assert_eq!(
        export(&app, &id, &dir.join("out"))
            .map(|_| ())
            .unwrap_err()
            .code,
        "export_exists"
    );
    // only the open profile can be exported
    assert_eq!(
        export(&app, "0123456789abcdef", &dir.join("out"))
            .map(|_| ())
            .unwrap_err()
            .code,
        "rejected"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
