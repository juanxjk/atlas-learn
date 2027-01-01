use crate::channel_rule::{Facts, RELEASED_IDENTIFIER, released, version};

fn tagged() -> Facts<'static> {
    Facts {
        version: "1.2.3",
        hash: Some("abc1234"),
        clean: true,
        tagged: true,
        ..Facts::default()
    }
}

#[test]
fn channel_rule_only_a_clean_tagged_commit_or_the_explicit_switch_is_plain() {
    assert_eq!(version(&tagged()), "1.2.3");
    let dirty = Facts {
        clean: false,
        ..tagged()
    };
    assert_eq!(version(&dirty), "1.2.3+abc1234");
    let untagged = Facts {
        tagged: false,
        ..tagged()
    };
    assert_eq!(version(&untagged), "1.2.3+abc1234");
    let no_git = Facts {
        hash: None,
        ..tagged()
    };
    assert_eq!(version(&no_git), "1.2.3+unknown");
    assert_eq!(
        version(&Facts {
            version: "1.2.3",
            ..Facts::default()
        }),
        "1.2.3+unknown"
    );
    let forced = Facts {
        version: "1.2.3",
        release_env: Some("1"),
        ..Facts::default()
    };
    assert_eq!(version(&forced), "1.2.3");
    let other = Facts {
        release_env: Some("yes"),
        tagged: false,
        ..tagged()
    };
    assert_eq!(version(&other), "1.2.3+abc1234");
}

#[test]
fn channel_rule_a_given_version_cannot_make_a_build_released() {
    for given in ["1.2.3", "9.9.9", "", "garbage"] {
        let facts = Facts {
            build_version: Some(given),
            tagged: false,
            ..tagged()
        };
        assert_eq!(version(&facts), "1.2.3+abc1234", "{given:?}");
    }
    let marked = Facts {
        build_version: Some("1.2.3+ci"),
        release_env: Some("1"),
        ..tagged()
    };
    assert_eq!(version(&marked), "1.2.3+ci");
}

#[test]
fn channel_rule_released_needs_optimized_plain_and_the_released_identifier() {
    let id = RELEASED_IDENTIFIER;
    assert_eq!(released(true, "1.2.3", id), Ok(true));
    let dev = format!("{id}.dev");
    assert_eq!(released(true, "1.2.3", &dev), Ok(false));
    assert_eq!(released(true, "1.2.3", ""), Ok(false));
    assert!(released(false, "1.2.3", id).is_err());
    assert!(released(true, "1.2.3+abc1234", id).is_err());
    assert!(released(true, "", id).is_err());
}

#[test]
fn channel_rule_the_configuration_files_keep_the_two_apart() {
    let read = |text: &str| serde_json::from_str::<serde_json::Value>(text).unwrap();
    let base = read(include_str!("../tauri.conf.json"));
    let overlay = read(include_str!("../tauri.released.conf.json"));
    assert_eq!(overlay["identifier"], RELEASED_IDENTIFIER);
    assert_eq!(overlay["productName"], "Atlas Learn");
    assert_eq!(overlay["mainBinaryName"], "Atlas Learn");
    for key in ["identifier", "productName", "mainBinaryName"] {
        assert_ne!(base[key], overlay[key], "{key}");
    }
}
