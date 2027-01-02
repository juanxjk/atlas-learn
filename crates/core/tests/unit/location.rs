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
