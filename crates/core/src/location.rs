//! Where a build keeps its files. Only a released build uses the system's folders under the app's
//! own name. A development build run from a checkout keeps everything in `<checkout>/.dev-data/`,
//! laid out as under the home folder; one without a checkout uses `atlas-learn-dev`.
//!
//! Only debug builds look for a checkout, and only they have its path compiled in, so an optimized
//! build, which is what installers are made of, carries none.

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

/// The checkout this debug build runs from, if any. A copy of the program on another computer finds
/// none, and must not create the folders. Always `None` in an optimized build.
pub fn checkout() -> Option<PathBuf> {
    #[cfg(debug_assertions)]
    {
        find_checkout(
            std::env::var_os("CARGO_MANIFEST_DIR").map(PathBuf::from),
            std::env::current_exe().ok(),
            Path::new(env!("CARGO_MANIFEST_DIR")),
        )
    }
    #[cfg(not(debug_assertions))]
    None
}

/// The path compiled in can be another checkout's, because Cargo reuses code between checkouts that
/// share a target directory. So it comes last, for a target directory outside the checkout: first
/// the package folder Cargo names at run time (`cargo run`, `cargo test`), then where the program
/// is (started directly from `target/`).
#[cfg(debug_assertions)]
fn find_checkout(
    package: Option<PathBuf>,
    program: Option<PathBuf>,
    compiled: &Path,
) -> Option<PathBuf> {
    let is_checkout = |root: &&Path| {
        root.join("Cargo.toml").is_file() && root.join("crates/core/Cargo.toml").is_file()
    };
    [package, program]
        .iter()
        .flatten()
        .find_map(|path| path.ancestors().find(is_checkout))
        // Exactly the checkout it names: above a removed worktree is the main checkout.
        .or_else(|| compiled.parent()?.parent().filter(is_checkout))
        .map(Path::to_path_buf)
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
#[path = "../tests/unit/location.rs"]
mod tests;
