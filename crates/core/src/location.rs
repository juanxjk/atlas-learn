//! Where a build keeps its files. Only a released build uses the system's folders under the app's
//! own name. A development build run from a checkout keeps everything in `<checkout>/.dev-data/`,
//! laid out as under the home folder; one without a checkout uses `atlas-learn-dev`.
//!
//! The path of the checkout is compiled into debug builds only, so an optimized build, which is what
//! installers are made of, carries none.

use std::path::{Component, Path, PathBuf};

use crate::{Error, Result};

const FOLDER: &str = "atlas-learn";
const DEVELOPMENT_FOLDER: &str = "atlas-learn-dev";
/// In the root of a checkout, ignored by git.
const CHECKOUT_DATA: &str = ".dev-data";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Channel {
    Released,
    /// Anything else, and whatever is unsure.
    Development,
}

impl Channel {
    /// A debug build is a development build whatever it says.
    pub fn effective(self) -> Self {
        if cfg!(debug_assertions) {
            Channel::Development
        } else {
            self
        }
    }

    /// The folder of the databases and profiles.
    pub fn data_folder(self) -> Option<PathBuf> {
        let system = dirs::data_dir()?;
        Some(data_folder_in(
            self.effective(),
            &system,
            checkout().as_deref(),
            dirs::home_dir().as_deref(),
        ))
    }

    /// Where to keep what would go in `system`, a folder of the system that is already named after
    /// this build: a development build in a checkout keeps it in the checkout.
    pub fn place(self, system: PathBuf) -> PathBuf {
        match (self.effective(), checkout()) {
            (Channel::Development, Some(checkout)) => {
                mirrored(&checkout, dirs::home_dir().as_deref(), &system)
            }
            _ => system,
        }
    }

    /// Refuses a chosen folder that holds the data of the other kind of build. `folder` is in its
    /// canonical form.
    pub fn refuse_other(self, folder: &Path) -> Result<()> {
        match dirs::data_dir() {
            Some(system) => refuse_other_in(self.effective(), &system, folder),
            None => Ok(()),
        }
    }
}

/// The checkout this debug build was made from, while it is still there. A copy of the program on
/// another computer finds none, and must not create the folders.
fn checkout() -> Option<PathBuf> {
    #[cfg(debug_assertions)]
    {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent()?.parent()?;
        (root.join("Cargo.toml").is_file() && root.join("crates/core/Cargo.toml").is_file())
            .then(|| root.to_path_buf())
    }
    #[cfg(not(debug_assertions))]
    None
}

/// `system` as it would be if the checkout's `.dev-data` were the home folder. A system folder
/// outside the home folder keeps its whole path below it.
fn mirrored(checkout: &Path, home: Option<&Path>, system: &Path) -> PathBuf {
    let relative = home
        .and_then(|home| system.strip_prefix(home).ok())
        .unwrap_or(system);
    let mut out = checkout.join(CHECKOUT_DATA);
    out.extend(
        relative
            .components()
            .filter(|c| matches!(c, Component::Normal(_))),
    );
    out
}

fn data_folder_in(
    channel: Channel,
    system: &Path,
    checkout: Option<&Path>,
    home: Option<&Path>,
) -> PathBuf {
    match (channel, checkout) {
        (Channel::Released, _) => system.join(FOLDER),
        (Channel::Development, Some(checkout)) => mirrored(checkout, home, system).join(FOLDER),
        (Channel::Development, None) => system.join(DEVELOPMENT_FOLDER),
    }
}

/// `path` is `base` or inside it. Case is ignored: on some systems two spellings are one folder.
fn within(path: &Path, base: &Path) -> bool {
    let lower = |p: &Path| -> Vec<String> {
        p.components()
            .map(|c| c.as_os_str().to_string_lossy().to_lowercase())
            .collect()
    };
    lower(path).starts_with(&lower(base))
}

/// `path` or a folder above it is `base` itself under another spelling, such as the second path
/// macOS has to the same files. Only their identities are asked; nothing is read.
fn same_place(path: &Path, base: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let id = |p: &Path| std::fs::metadata(p).ok().map(|m| (m.dev(), m.ino()));
        id(base).is_some_and(|base| path.ancestors().any(|a| id(a) == Some(base)))
    }
    #[cfg(not(unix))]
    {
        let _ = (path, base);
        false
    }
}

fn refuse_other_in(channel: Channel, system: &Path, folder: &Path) -> Result<()> {
    // Both spellings of a folder that may sit behind a link; nothing in it is read.
    let holds = |name: &str| {
        let plain = system.join(name);
        std::fs::canonicalize(&plain).is_ok_and(|real| within(folder, &real))
            || within(folder, &plain)
            || same_place(folder, &plain)
    };
    let refused = match channel {
        Channel::Released => {
            holds(DEVELOPMENT_FOLDER)
                || folder
                    .components()
                    .any(|c| c.as_os_str().eq_ignore_ascii_case(CHECKOUT_DATA))
        }
        Channel::Development => holds(FOLDER),
    };
    if !refused {
        return Ok(());
    }
    Err(Error::Rejected(
        match channel {
            Channel::Released => "that folder holds the data of a development version",
            Channel::Development => "that folder holds the data of the released app",
        }
        .into(),
    ))
}

#[cfg(test)]
mod tests {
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
}
