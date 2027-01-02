
#[test]
fn a_refused_check_is_one_flat_object() {
    let refusal = super::Refusal {
        fix: Some("please fix".into()),
        failure: atlas_core::Error::Changed.into(),
    };
    let sent = serde_json::to_value(refusal).unwrap();
    assert_eq!(sent["code"], "changed_since_check");
    assert_eq!(sent["fix"], "please fix");
    assert!(sent["message"].is_string() && sent["details"].is_array());
}

use super::*;

#[test]
fn the_entry_holds_a_path_with_spaces_and_quotes_unchanged() {
    let setup = agent_setup_for(
        super::Channel::Released,
        "/Apps/Atlas Learn/it's",
        None,
        "abc123",
        "Ana",
    );
    let config: serde_json::Value = serde_json::from_str(&setup.config).unwrap();
    let entry = &config["mcpServers"]["atlas-learn"];
    assert_eq!(entry["command"], "/Apps/Atlas Learn/it's");
    assert_eq!(
        entry["args"],
        serde_json::json!(["--mcp", "--profile-id", "abc123"])
    );
    assert!(entry.get("env").is_none());
}

#[test]
fn a_development_database_travels_with_the_entry() {
    let setup = agent_setup_for(
        super::Channel::Released,
        "/p",
        Some("/tmp/dev.db"),
        "default",
        "Default",
    );
    let config: serde_json::Value = serde_json::from_str(&setup.config).unwrap();
    assert_eq!(
        config["mcpServers"]["atlas-learn"]["env"]["ATLAS_LEARN_DB"],
        "/tmp/dev.db"
    );
}

#[test]
fn the_appimage_is_used_only_with_its_mount_and_a_real_file() {
    let dir = std::env::temp_dir().join(format!("atlas-appimage-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let image = dir.join("Atlas.AppImage");
    std::fs::write(&image, b"x").unwrap();
    let mount = std::ffi::OsString::from("/tmp/.mount_Atlas");
    let exe = std::path::Path::new("/tmp/.mount_Atlas/usr/bin/atlas");
    let some = |p: &std::path::Path| Some(p.as_os_str().to_owned());
    assert_eq!(
        appimage_file(some(&image), Some(mount.clone()), exe),
        Some(image.clone())
    );
    // Without the mount, or with an executable elsewhere, the variable is ignored.
    assert_eq!(appimage_file(some(&image), None, exe), None);
    assert_eq!(
        appimage_file(
            some(&image),
            Some(mount.clone()),
            std::path::Path::new("/usr/bin/atlas")
        ),
        None
    );
    // A path that is not a file, or is relative, is ignored.
    assert_eq!(
        appimage_file(Some("missing.AppImage".into()), Some(mount), exe),
        None
    );
    let _ = std::fs::remove_dir_all(&dir);
}
