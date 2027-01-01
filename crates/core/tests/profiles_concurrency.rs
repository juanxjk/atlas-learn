use std::thread;

use atlas_core::profiles::Profiles;

/// Two running copies of the app, each changing the list at the same time.
#[test]
fn two_writers_do_not_damage_the_list() {
    let folder = std::env::temp_dir().join(format!("atlas-two-writers-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let main = folder.join("atlas.db");

    thread::scope(|scope| {
        for writer in ["a", "b"] {
            let main = main.clone();
            scope.spawn(move || {
                let store = Profiles::new(main).unwrap();
                for n in 0..25 {
                    let profile = store.create(&format!("{writer}{n}")).unwrap();
                    store.set_default(&profile.id).unwrap();
                }
            });
        }
    });

    let store = Profiles::new(main).unwrap();
    let list = store.load().unwrap().profiles;
    assert_eq!(list.len(), 51, "the default and 50 more");
    assert!(list.iter().all(|p| !p.name.starts_with("Recovered")));
    for profile in &list[1..] {
        store.open(&profile.id, 0).unwrap();
    }
    let strays = std::fs::read_dir(&folder)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|name| name.ends_with(".tmp") || name.contains("damaged"))
        .count();
    assert_eq!(strays, 0);
    std::fs::remove_dir_all(&folder).unwrap();
}
