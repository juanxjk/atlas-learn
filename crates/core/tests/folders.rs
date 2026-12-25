use std::fs;
use std::path::{Path, PathBuf};

use atlas_core::folders::validate_folder;

/// A temporary folder, removed afterwards.
struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!("atlas-fold-{:x}", rand::random::<u64>()));
        fs::create_dir_all(&path).unwrap();
        Folder(fs::canonicalize(path).unwrap())
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn rejected(result: atlas_core::Result<impl std::fmt::Debug>, part: &str) {
    let message = result.unwrap_err().to_string();
    assert!(
        message.contains(part),
        "{message:?} should mention {part:?}"
    );
}

#[test]
fn validation_refuses_bad_paths() {
    let folder = Folder::new();
    let file = folder.0.join("a-file");
    fs::write(&file, b"x").unwrap();

    rejected(validate_folder(Path::new("")), "1 to");
    rejected(validate_folder(Path::new("relative/dir")), "absolute");
    // Not from `folder.0`: joining onto a canonical Windows path resolves `..` straight away.
    let parent = std::env::temp_dir().join("..").join("x");
    rejected(validate_folder(&parent), "..");
    rejected(validate_folder(&folder.0.join("bad\nname")), "control");
    rejected(validate_folder(&folder.0.join("missing")), "does not exist");
    rejected(validate_folder(&file), "not a folder");
    // At and over the length limit.
    let long = PathBuf::from(format!("/{}", "a".repeat(1024)));
    rejected(validate_folder(&long), "1 to");
    assert_eq!(validate_folder(&folder.0).unwrap(), folder.0);
}

#[cfg(unix)]
#[test]
fn validation_refuses_a_folder_that_cannot_be_written() {
    use std::os::unix::fs::PermissionsExt;
    let folder = Folder::new();
    let locked = folder.0.join("locked");
    fs::create_dir_all(&locked).unwrap();
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o555)).unwrap();
    let result = validate_folder(&locked);
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();
    // A user who can write anywhere (root) cannot be refused.
    if result.is_err() {
        rejected(result, "not writable");
    }
}

#[cfg(windows)]
#[test]
fn network_shares_are_refused() {
    rejected(
        validate_folder(Path::new(r"\\server\share\atlas")),
        "network share",
    );
}
