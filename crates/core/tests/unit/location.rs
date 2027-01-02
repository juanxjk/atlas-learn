use super::*;

fn at(parts: &[&str]) -> PathBuf {
    let mut path = PathBuf::from(if cfg!(windows) { "C:\\" } else { "/" });
    path.extend(parts);
    path
}

#[test]
fn location_released_and_development_folders_never_overlap() {
    let home = at(&["home", "a"]);
    let system = home.join("Library").join("Application Support");
    let repo = at(&["src", "repo"]);
    let released = data_folder_in(Channel::Released, &system, Some(&repo), Some(&home));
    assert_eq!(released, system.join("atlas-learn"));
    let here = data_folder_in(Channel::Development, &system, Some(&repo), Some(&home));
    assert_eq!(
        here,
        repo.join(".dev-data/Library/Application Support/atlas-learn")
    );
    let installed = data_folder_in(Channel::Development, &system, None, Some(&home));
    assert_eq!(installed, system.join("atlas-learn-dev"));
    for other in [here, installed] {
        assert!(!within(&other, &released) && !within(&released, &other));
    }
}

#[test]
fn location_a_system_folder_outside_home_stays_inside_the_checkout() {
    let repo = at(&["src", "repo"]);
    let outside = at(&["mnt", "data"]);
    assert_eq!(
        mirrored(&repo, Some(&at(&["home", "a"])), &outside),
        repo.join(".dev-data/mnt/data")
    );
    assert_eq!(
        mirrored(&repo, None, &outside),
        repo.join(".dev-data/mnt/data")
    );
}

#[cfg(unix)]
#[test]
fn location_another_path_to_the_folder_is_refused_too() {
    let base = std::env::temp_dir().join(format!("atlas-location-{:x}", rand::random::<u64>()));
    let released = base.join("Support").join(FOLDER);
    std::fs::create_dir_all(released.join("inner")).unwrap();
    std::os::unix::fs::symlink(&released, base.join("alias")).unwrap();
    assert!(same_place(&base.join("alias/inner"), &released));
    assert!(!same_place(&base.join("Support"), &released));
    std::fs::remove_dir_all(&base).unwrap();
}

#[cfg(debug_assertions)]
#[test]
fn location_a_debug_build_is_never_released_and_keeps_to_its_checkout() {
    assert_eq!(Channel::Released.effective(), Channel::Development);
    let folder = Channel::Released.data_folder().unwrap();
    assert!(folder.starts_with(checkout().unwrap().join(CHECKOUT_DATA)));
    assert_ne!(folder, dirs::data_dir().unwrap().join(FOLDER));
}

#[cfg(debug_assertions)]
#[test]
fn location_a_path_compiled_in_another_checkout_is_not_preferred() {
    let base = std::env::temp_dir().join(format!("atlas-checkout-{:x}", rand::random::<u64>()));
    let checkout = |root: PathBuf| {
        std::fs::create_dir_all(root.join("crates/core")).unwrap();
        std::fs::write(root.join("Cargo.toml"), "").unwrap();
        std::fs::write(root.join("crates/core/Cargo.toml"), "").unwrap();
        root
    };
    let main = checkout(base.join("main"));
    let worktree = checkout(main.join("worktrees/x"));
    let other = checkout(base.join("other"));
    // The compiled path still exists, and is another checkout's.
    let stale = other.join("crates/core");
    let package = Some(worktree.join("apps/desktop/src-tauri"));
    let program = Some(main.join("target/debug/atlas-learn"));
    let outside = Some(base.join("target/debug/atlas-learn"));

    let found = find_checkout(package, program.clone(), &stale);
    assert_eq!(found, Some(worktree));
    assert_eq!(find_checkout(None, program, &stale), Some(main.clone()));
    assert_eq!(find_checkout(None, outside.clone(), &stale), Some(other));
    let removed = main.join("worktrees/gone/crates/core");
    assert_eq!(find_checkout(None, outside, &removed), None);
    std::fs::remove_dir_all(&base).unwrap();
}

#[test]
fn location_each_kind_refuses_the_others_folder() {
    let system = at(&["nowhere", "Support"]);
    let refused = |channel, folder: &Path| refuse_other_in(channel, &system, folder).is_err();
    let released = system.join("atlas-learn");
    let development = system.join("atlas-learn-dev");
    let checkout = at(&["src", "repo", ".dev-data", "x"]);
    for folder in [
        released.clone(),
        released.join("atlas.profiles/default"),
        system.join("Atlas-Learn"),
    ] {
        assert!(refused(Channel::Development, &folder), "{folder:?}");
        assert!(!refused(Channel::Released, &folder), "{folder:?}");
    }
    for folder in [development.clone(), development.join("p"), checkout] {
        assert!(refused(Channel::Released, &folder), "{folder:?}");
        assert!(!refused(Channel::Development, &folder), "{folder:?}");
    }
    for folder in [system.join("atlas-learn-other"), at(&["home", "study"])] {
        assert!(!refused(Channel::Released, &folder));
        assert!(!refused(Channel::Development, &folder));
    }
}
