use std::fs;
use std::path::{Path, PathBuf};

use atlas_core::location::{self, DB_NAME, Mode};
use atlas_core::profiles::{DEFAULT_ID, Profiles};
use atlas_core::{Db, ImportOptions};

const NOW: i64 = 1_800_000_000;
const MINE: &str =
    r#"{"version":1,"topic":["Mine"],"items":[{"type":"card","front":"q","back":"a"}]}"#;

/// A temporary folder, removed afterwards.
struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!("atlas-loc-{:x}", rand::random::<u64>()));
        fs::create_dir_all(&path).unwrap();
        Folder(fs::canonicalize(path).unwrap())
    }

    fn dir(&self, name: &str) -> PathBuf {
        let path = self.0.join(name);
        fs::create_dir_all(&path).unwrap();
        path
    }

    fn config(&self) -> PathBuf {
        self.0.join("config").join("location.json")
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn topics(db: &Db) -> Vec<String> {
    db.topics(NOW)
        .unwrap()
        .into_iter()
        .map(|t| t.name)
        .collect()
}

fn add(db: &mut Db) {
    let options = ImportOptions {
        create_topics: true,
        update_existing: false,
    };
    db.import(MINE, "test", options, NOW).unwrap();
}

fn rejected(result: atlas_core::Result<impl std::fmt::Debug>, part: &str) {
    let message = result.unwrap_err().to_string();
    assert!(
        message.contains(part),
        "{message:?} should mention {part:?}"
    );
}

/// The environment variable decides before the saved folder, so these tests need it unset.
fn env_free() -> bool {
    std::env::var_os("ATLAS_LEARN_DB").is_none()
}

#[test]
fn validation_refuses_bad_paths() {
    let folder = Folder::new();
    let file = folder.0.join("a-file");
    fs::write(&file, b"x").unwrap();

    rejected(location::validate_folder(Path::new("")), "1 to");
    rejected(
        location::validate_folder(Path::new("relative/dir")),
        "absolute",
    );
    rejected(
        location::validate_folder(&folder.0.join("..").join("x")),
        "..",
    );
    rejected(
        location::validate_folder(&folder.0.join("bad\nname")),
        "control",
    );
    rejected(
        location::validate_folder(&folder.0.join("missing")),
        "does not exist",
    );
    rejected(location::validate_folder(&file), "not a folder");
    // At and over the length limit.
    let long = PathBuf::from(format!("/{}", "a".repeat(1024)));
    rejected(location::validate_folder(&long), "1 to");
    assert_eq!(location::validate_folder(&folder.0).unwrap(), folder.0);
}

#[cfg(unix)]
#[test]
fn validation_refuses_a_folder_that_cannot_be_written() {
    use std::os::unix::fs::PermissionsExt;
    let folder = Folder::new();
    let locked = folder.dir("locked");
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o555)).unwrap();
    let result = location::validate_folder(&locked);
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();
    // A user who can write anywhere (root) cannot be refused.
    if result.is_err() {
        rejected(result, "not writable");
    }
}

#[test]
fn a_chosen_folder_is_saved_and_used_and_the_default_comes_back() {
    if !env_free() {
        return;
    }
    let folder = Folder::new();
    let chosen = folder.dir("mine");
    let current = folder.dir("old").join(DB_NAME);

    location::choose(&folder.config(), &chosen, &current, Mode::Use).unwrap();
    let resolved = location::resolve(Some(&folder.config())).unwrap();
    assert!(resolved.custom && !resolved.env && resolved.warning.is_none());
    assert_eq!(resolved.main, chosen.join(DB_NAME));

    location::use_default(&folder.config()).unwrap();
    location::use_default(&folder.config()).unwrap();
    let resolved = location::resolve(Some(&folder.config())).unwrap();
    assert!(!resolved.custom && resolved.warning.is_none());
    assert_ne!(resolved.main, chosen.join(DB_NAME));
}

#[test]
fn a_saved_folder_that_is_gone_falls_back_and_says_why() {
    if !env_free() {
        return;
    }
    let folder = Folder::new();
    let chosen = folder.dir("gone");
    let current = folder.dir("old").join(DB_NAME);
    location::choose(&folder.config(), &chosen, &current, Mode::Use).unwrap();
    fs::remove_dir_all(&chosen).unwrap();

    let resolved = location::resolve(Some(&folder.config())).unwrap();
    assert!(!resolved.custom);
    assert_eq!(resolved.warning.unwrap().reason, "unusable");
    // An unreadable file is reported too, and kept.
    fs::write(folder.config(), b"not json").unwrap();
    let resolved = location::resolve(Some(&folder.config())).unwrap();
    assert_eq!(resolved.warning.unwrap().reason, "unreadable");
    assert_eq!(fs::read(folder.config()).unwrap(), b"not json");
}

#[test]
fn a_database_from_a_newer_version_or_a_plain_file_is_refused() {
    let folder = Folder::new();
    let current = folder.dir("old").join(DB_NAME);

    let newer = folder.dir("newer");
    let db = rusqlite::Connection::open(newer.join(DB_NAME)).unwrap();
    db.pragma_update(None, "user_version", 99).unwrap();
    drop(db);
    rejected(
        location::choose(&folder.config(), &newer, &current, Mode::Use),
        "newer version",
    );

    let plain = folder.dir("plain");
    fs::write(plain.join(DB_NAME), b"this is not a database at all").unwrap();
    rejected(
        location::choose(&folder.config(), &plain, &current, Mode::Use),
        "not a readable",
    );
    assert!(!folder.config().exists(), "nothing was saved");
}

#[test]
fn the_folder_in_use_cannot_be_chosen_again() {
    let folder = Folder::new();
    let here = folder.dir("here");
    rejected(
        location::choose(&folder.config(), &here, &here.join(DB_NAME), Mode::Use),
        "already in use",
    );
}

#[test]
fn moving_happens_at_the_next_start_and_takes_what_was_written_meanwhile() {
    if !env_free() {
        return;
    }
    let folder = Folder::new();
    let old = folder.dir("old");
    let store = Profiles::new(old.join(DB_NAME)).unwrap();
    let mut default = store.open(DEFAULT_ID, NOW).unwrap();
    add(&mut default);
    drop(default);
    let ana = store.create("Ana").unwrap();
    add(&mut store.open(&ana.id, NOW).unwrap());

    let new = folder.dir("new");
    location::choose(&folder.config(), &new, &old.join(DB_NAME), Mode::Move).unwrap();
    assert_eq!(
        fs::read_dir(&new).unwrap().count(),
        0,
        "nothing is copied yet"
    );

    // The app keeps running on the old folder until it restarts.
    let more =
        r#"{"version":1,"topic":["Later"],"items":[{"type":"card","front":"q","back":"a"}]}"#;
    let options = ImportOptions {
        create_topics: true,
        update_existing: false,
    };
    store
        .open(DEFAULT_ID, NOW)
        .unwrap()
        .import(more, "test", options, NOW)
        .unwrap();
    let before = fs::read_dir(&old).unwrap().count();

    let resolved = location::resolve(Some(&folder.config())).unwrap();
    assert!(resolved.custom && resolved.warning.is_none());
    assert_eq!(resolved.main, new.join(DB_NAME));

    let moved = Profiles::new(new.join(DB_NAME)).unwrap();
    let registry = moved.load().unwrap();
    let names: Vec<_> = registry.profiles.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, ["Default", "Ana"]);
    let default_topics = topics(&moved.open(DEFAULT_ID, NOW).unwrap());
    assert!(
        default_topics.contains(&"Mine".to_string())
            && default_topics.contains(&"Later".to_string())
    );
    assert_eq!(topics(&moved.open(&ana.id, NOW).unwrap()), ["Mine"]);
    assert!(
        fs::read_dir(&old).unwrap().count() >= before,
        "the old folder keeps its files"
    );

    // Used once: the next start only opens the folder.
    let saved = fs::read_to_string(folder.config()).unwrap();
    assert!(!saved.contains("move_from"));
    assert!(location::resolve(Some(&folder.config())).unwrap().custom);
}

#[test]
fn moving_never_replaces_data_already_in_the_folder() {
    let folder = Folder::new();
    let old = folder.dir("old");
    add(&mut Db::open(&old.join(DB_NAME)).unwrap());
    let new = folder.dir("new");
    add(&mut Db::open(&new.join(DB_NAME)).unwrap());
    let size = fs::metadata(new.join(DB_NAME)).unwrap().len();

    rejected(
        location::choose(&folder.config(), &new, &old.join(DB_NAME), Mode::Move),
        "already holds",
    );
    assert_eq!(fs::metadata(new.join(DB_NAME)).unwrap().len(), size);
    assert!(!folder.config().exists());

    // Using it as it is works, and keeps what it holds.
    location::choose(&folder.config(), &new, &old.join(DB_NAME), Mode::Use).unwrap();
    assert_eq!(topics(&Db::open(&new.join(DB_NAME)).unwrap()), ["Mine"]);
}

#[test]
fn a_failed_move_opens_the_default_folder_and_leaves_no_partial_files() {
    if !env_free() {
        return;
    }
    let folder = Folder::new();
    let old = folder.dir("old");
    add(&mut Db::open(&old.join(DB_NAME)).unwrap());
    // A profile file that is not a database makes the copy fail halfway.
    fs::write(old.join("atlas.db.profile-0123456789abcdef.db"), b"junk").unwrap();
    let new = folder.dir("new");
    location::choose(&folder.config(), &new, &old.join(DB_NAME), Mode::Move).unwrap();

    let resolved = location::resolve(Some(&folder.config())).unwrap();
    assert!(!resolved.custom);
    assert_eq!(
        resolved.main,
        old.join(DB_NAME),
        "keeps the data it was working on"
    );
    assert_eq!(resolved.warning.unwrap().reason, "move_failed");
    assert_eq!(
        fs::read_dir(&new).unwrap().count(),
        0,
        "partial copy removed"
    );
    assert!(
        !fs::read_to_string(folder.config())
            .unwrap()
            .contains("move_from")
    );
}

#[test]
fn a_file_that_appears_in_the_target_is_never_removed_by_the_cleanup() {
    if !env_free() {
        return;
    }
    let folder = Folder::new();
    let old = folder.dir("old");
    add(&mut Db::open(&old.join(DB_NAME)).unwrap());
    let new = folder.dir("new");
    location::choose(&folder.config(), &new, &old.join(DB_NAME), Mode::Move).unwrap();
    // Somebody puts a database there after the choice was made.
    add(&mut Db::open(&new.join(DB_NAME)).unwrap());

    let resolved = location::resolve(Some(&folder.config())).unwrap();
    assert!(!resolved.custom && resolved.warning.is_some());
    assert_eq!(topics(&Db::open(&new.join(DB_NAME)).unwrap()), ["Mine"]);
}

#[test]
fn using_an_empty_folder_makes_its_database_and_a_missing_one_is_noticed() {
    if !env_free() {
        return;
    }
    let folder = Folder::new();
    let chosen = folder.dir("drive");
    let current = folder.dir("old").join(DB_NAME);
    location::choose(&folder.config(), &chosen, &current, Mode::Use).unwrap();
    assert!(chosen.join(DB_NAME).exists());

    // Like a drive that is not mounted: the folder is there but its database is not.
    fs::remove_file(chosen.join(DB_NAME)).unwrap();
    let resolved = location::resolve(Some(&folder.config())).unwrap();
    assert!(!resolved.custom, "no fresh database is made in its place");
    assert_eq!(resolved.warning.unwrap().reason, "unusable");
    assert!(!chosen.join(DB_NAME).exists());
}

#[cfg(windows)]
#[test]
fn network_shares_are_refused() {
    rejected(
        location::validate_folder(Path::new(r"\\server\share\atlas")),
        "network share",
    );
}

fn ids(config: &Path) -> Vec<(String, String, bool, bool)> {
    let mut list: Vec<_> = location::list(config)
        .unwrap()
        .into_iter()
        .map(|v| (v.id, v.name, v.current, v.available))
        .collect();
    list.sort_by(|a, b| a.1.cmp(&b.1));
    list
}

#[test]
fn folders_are_listed_once_and_switched_without_touching_their_files() {
    if !env_free() {
        return;
    }
    let folder = Folder::new();
    let a = folder.dir("a");
    let b = folder.dir("b");
    let current = folder.dir("old").join(DB_NAME);

    location::choose(&folder.config(), &a, &current, Mode::Use).unwrap();
    location::choose(&folder.config(), &b, &current, Mode::Use).unwrap();
    // The same folder again, spelled another way, is not listed twice.
    location::choose(
        &folder.config(),
        &a.join(".").join("."),
        &current,
        Mode::Use,
    )
    .unwrap();
    let list = ids(&folder.config());
    assert_eq!(list.len(), 2, "{list:?}");
    assert!(list[0].2 && !list[1].2, "a is current again");
    let (a_id, b_id) = (list[0].0.clone(), list[1].0.clone());

    // Open b, and the choice survives a start.
    location::open_vault(&folder.config(), &b_id).unwrap();
    assert_eq!(
        location::resolve(Some(&folder.config())).unwrap().main,
        b.join(DB_NAME)
    );
    // The current one cannot be removed, another can, and no file changes.
    rejected(
        location::forget(&folder.config(), &b_id),
        "cannot be removed",
    );
    rejected(
        location::forget(&folder.config(), "nope"),
        "not in the list",
    );
    let before = fs::read_dir(&a).unwrap().count();
    location::forget(&folder.config(), &a_id).unwrap();
    assert_eq!(fs::read_dir(&a).unwrap().count(), before);
    assert!(a.join(DB_NAME).exists());
    assert_eq!(ids(&folder.config()).len(), 1);

    // The default again keeps the list.
    location::use_default(&folder.config()).unwrap();
    assert_eq!(ids(&folder.config()).len(), 1);
    assert!(!location::resolve(Some(&folder.config())).unwrap().custom);
}

#[test]
fn a_listed_folder_that_is_gone_is_shown_as_missing_and_can_be_removed() {
    if !env_free() {
        return;
    }
    let folder = Folder::new();
    let a = folder.dir("a");
    let b = folder.dir("b");
    let current = folder.dir("old").join(DB_NAME);
    location::choose(&folder.config(), &a, &current, Mode::Use).unwrap();
    location::choose(&folder.config(), &b, &current, Mode::Use).unwrap();
    fs::remove_dir_all(&a).unwrap();

    let list = ids(&folder.config());
    assert!(!list[0].3 && list[1].3, "{list:?}");
    rejected(
        location::open_vault(&folder.config(), &list[0].0),
        "does not exist",
    );
    location::forget(&folder.config(), &list[0].0).unwrap();
    assert_eq!(ids(&folder.config()).len(), 1);
}

#[test]
fn a_version_one_file_becomes_a_list_of_one() {
    if !env_free() {
        return;
    }
    let folder = Folder::new();
    let chosen = folder.dir("mine");
    Db::open(&chosen.join(DB_NAME)).unwrap();
    fs::create_dir_all(folder.config().parent().unwrap()).unwrap();
    fs::write(
        folder.config(),
        format!(
            r#"{{"version":1,"folder":{}}}"#,
            serde_json::to_string(chosen.to_str().unwrap()).unwrap()
        ),
    )
    .unwrap();

    let list = ids(&folder.config());
    assert_eq!(list.len(), 1);
    assert!(list[0].2 && list[0].3);
    let resolved = location::resolve(Some(&folder.config())).unwrap();
    assert!(resolved.custom);
    assert_eq!(resolved.main, chosen.join(DB_NAME));
    // The next change writes version 2.
    location::use_default(&folder.config()).unwrap();
    assert!(
        fs::read_to_string(folder.config())
            .unwrap()
            .contains("\"version\": 2")
    );
}

#[test]
fn a_list_from_a_newer_version_is_refused_and_kept() {
    if !env_free() {
        return;
    }
    let folder = Folder::new();
    fs::create_dir_all(folder.config().parent().unwrap()).unwrap();
    fs::write(folder.config(), br#"{"version":9,"vaults":[]}"#).unwrap();
    rejected(location::list(&folder.config()), "newer version");
    let resolved = location::resolve(Some(&folder.config())).unwrap();
    assert_eq!(resolved.warning.unwrap().reason, "unreadable");
    assert_eq!(
        fs::read(folder.config()).unwrap(),
        br#"{"version":9,"vaults":[]}"#
    );
}

#[test]
fn a_copy_cut_short_is_not_taken_for_data() {
    if !env_free() {
        return;
    }
    let folder = Folder::new();
    let old = folder.dir("old");
    add(&mut Db::open(&old.join(DB_NAME)).unwrap());
    let new = folder.dir("new");
    // What a killed copy leaves behind: a temporary name, never a database name.
    fs::write(new.join(".atlas-copy-0123456789abcdef.tmp"), b"half").unwrap();
    location::choose(&folder.config(), &new, &old.join(DB_NAME), Mode::Move).unwrap();
    let resolved = location::resolve(Some(&folder.config())).unwrap();
    assert!(resolved.custom && resolved.warning.is_none());
    assert_eq!(topics(&Db::open(&new.join(DB_NAME)).unwrap()), ["Mine"]);
}

#[test]
fn opening_a_listed_folder_without_its_database_is_refused() {
    if !env_free() {
        return;
    }
    let folder = Folder::new();
    let drive = folder.dir("drive");
    let current = folder.dir("old").join(DB_NAME);
    location::choose(&folder.config(), &drive, &current, Mode::Use).unwrap();
    location::use_default(&folder.config()).unwrap();
    fs::remove_file(drive.join(DB_NAME)).unwrap();
    let id = location::list(&folder.config()).unwrap()[0].id.clone();
    rejected(
        location::open_vault(&folder.config(), &id),
        "no Atlas Learn database",
    );
    assert!(
        !drive.join(DB_NAME).exists(),
        "no database made in its place"
    );
}

#[test]
fn two_starts_at_once_agree_on_the_move() {
    if !env_free() {
        return;
    }
    let folder = Folder::new();
    let old = folder.dir("old");
    add(&mut Db::open(&old.join(DB_NAME)).unwrap());
    let new = folder.dir("new");
    location::choose(&folder.config(), &new, &old.join(DB_NAME), Mode::Move).unwrap();

    let config = folder.config();
    let starts: Vec<_> = (0..4)
        .map(|_| {
            let config = config.clone();
            std::thread::spawn(move || location::resolve(Some(&config)).unwrap())
        })
        .collect();
    for start in starts {
        let resolved = start.join().unwrap();
        assert!(
            resolved.custom && resolved.warning.is_none(),
            "{resolved:?}"
        );
        assert_eq!(resolved.main, new.join(DB_NAME));
    }
    assert_eq!(topics(&Db::open(&new.join(DB_NAME)).unwrap()), ["Mine"]);
}

#[test]
fn a_version_one_file_converts_to_the_same_id_every_time() {
    if !env_free() {
        return;
    }
    let folder = Folder::new();
    let chosen = folder.dir("mine");
    fs::create_dir_all(folder.config().parent().unwrap()).unwrap();
    fs::write(
        folder.config(),
        format!(
            r#"{{"version":1,"folder":{}}}"#,
            serde_json::to_string(chosen.to_str().unwrap()).unwrap()
        ),
    )
    .unwrap();
    let first = location::list(&folder.config()).unwrap();
    assert_eq!(first, location::list(&folder.config()).unwrap());
}
