use super::*;

fn folder(label: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!(
        "atlas-folder-{label}-{:016x}",
        rand::random::<u64>()
    ));
    fs::create_dir_all(folder.join(FILES_DIR)).unwrap();
    folder
}

/// A linked `files/` or file is not followed, and a copied file is not left read-only.
#[cfg(unix)]
#[test]
fn a_linked_files_folder_or_file_is_not_followed() {
    use std::os::unix::fs::{PermissionsExt, symlink};
    let (from, to, outside) = (folder("from"), folder("to"), folder("outside"));
    fs::write(outside.join("secret"), "s").unwrap();
    fs::write(from.join("files/plain"), "p").unwrap();
    fs::set_permissions(from.join("files/plain"), fs::Permissions::from_mode(0o444)).unwrap();
    symlink(outside.join("secret"), from.join("files/link")).unwrap();
    let mut made = Vec::new();
    copy_files(&from.join(FILES_DIR), &to.join(FILES_DIR), &mut made).unwrap();
    assert!(!to.join("files/link").exists());
    let copied = fs::metadata(to.join("files/plain")).unwrap();
    assert!(!copied.permissions().readonly());

    fs::remove_dir_all(from.join(FILES_DIR)).unwrap();
    symlink(&outside, from.join(FILES_DIR)).unwrap();
    let again = folder("again");
    assert!(copy_files(&from.join(FILES_DIR), &again.join(FILES_DIR), &mut made).is_err());
    assert!(!again.join("files/secret").exists());
    for folder in [from, to, outside, again] {
        fs::remove_dir_all(folder).unwrap();
    }
}

/// A manifest that is a link or a FIFO is refused at once.
#[cfg(unix)]
#[test]
fn a_manifest_that_is_not_a_small_plain_file_is_refused_without_waiting() {
    let target = folder("manifest");
    let manifest = target.join(MANIFEST_FILE);
    let made = std::process::Command::new("mkfifo")
        .arg(&manifest)
        .status()
        .unwrap();
    assert!(made.success());
    assert!(read_manifest(&target).is_err());
    fs::remove_file(&manifest).unwrap();
    let real = target.join("real.json");
    fs::write(&real, br#"{"version":1,"id":"default","name":"A"}"#).unwrap();
    std::os::unix::fs::symlink(&real, &manifest).unwrap();
    assert!(read_manifest(&target).is_err());
    fs::remove_dir_all(target).unwrap();
}

#[test]
fn a_manifest_that_is_too_large_is_refused() {
    let target = folder("large-manifest");
    let manifest = target.join(MANIFEST_FILE);
    // Trailing spaces are still valid JSON, so only the size can refuse it.
    let mut bytes = br#"{"version":1,"id":"default","name":"A"}"#.to_vec();
    bytes.resize(MAX_MANIFEST as usize, b' ');
    fs::write(&manifest, &bytes).unwrap();
    assert!(read_manifest(&target).unwrap().is_some());
    bytes.push(b' ');
    fs::write(&manifest, &bytes).unwrap();
    assert!(read_manifest(&target).is_err());
    fs::remove_dir_all(target).unwrap();
}
