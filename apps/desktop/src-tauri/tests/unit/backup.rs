use std::fs;

use atlas_core::profiles::Profiles;

use super::*;

#[test]
fn a_cancel_reaches_only_the_backups_of_that_profile() {
    let all = BackingUp::default();
    let (one, other) = (all.start("one"), all.start("other"));
    all.cancel("one");
    assert!((one.stop())());
    assert!(!(other.stop())());
    // A later backup of the same profile is not born cancelled.
    drop(one);
    assert!(!(all.start("one").stop())());
    drop(other);
    assert!(flags(&all.0).is_empty());
}

#[test]
fn a_token_is_used_once_and_an_unwanted_preview_is_dropped() {
    let base = std::env::temp_dir().join(format!("atlas-hold-{}", atlas_github::new_token()));
    fs::create_dir_all(base.join("out")).unwrap();
    let base = fs::canonicalize(base).unwrap();
    let store = Profiles::new(base.join("data/atlas-learn.db")).unwrap();
    let id = store.create("Work").unwrap().id;
    let made = store
        .back_up(&id, &base.join("out"), "0.1.0", now())
        .unwrap();
    let held = Restoring::default();

    let (wanted, stop) = held.drop_held();
    let staged = stage(&store, Form::Folder, made.path.clone(), &stop).unwrap();
    held.drop_held();
    assert!(stop.load(Ordering::Relaxed));
    assert!(held.put(wanted, staged).is_none());
    // A preview cancelled before it copied anything leaves nothing.
    assert!(stage(&store, Form::Folder, made.path.clone(), &stop).is_err());

    let (wanted, stop) = held.drop_held();
    let staged = stage(&store, Form::Folder, made.path, &stop).unwrap();
    let token = held.put(wanted, staged).unwrap();
    assert!(held.take("other").is_err());
    let staged = held.take(&token).unwrap();
    assert!(held.take(&token).is_err());
    drop(staged);
    let left = fs::read_dir(base.join("data/atlas-learn.profiles"))
        .unwrap()
        .filter(|e| {
            e.as_ref()
                .unwrap()
                .file_name()
                .to_string_lossy()
                .starts_with(".restoring")
        })
        .count();
    assert_eq!(left, 0);
    fs::remove_dir_all(base).unwrap();
}
