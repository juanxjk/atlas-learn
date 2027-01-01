//! Whether a build is a released one, which alone may use the released app's folders. Included by
//! `build.rs`, and by the app's tests. Whatever is unsure is a development build.
//! `scripts/version.mjs print` applies the same rule to the version: keep them in step.

/// The identifier of the released app. It must never change.
pub const RELEASED_IDENTIFIER: &str = "io.github.juanxjk.atlaslearn";

/// What is known when building.
#[derive(Default)]
pub struct Facts<'a> {
    /// The number in `VERSION`.
    pub version: &'a str,
    /// `ATLAS_RELEASE`. It stands in for git when git cannot answer, and on a tagged commit it
    /// forgives changed files (an install step of CI may touch one). It is ignored otherwise, so
    /// one left set in a shell releases nothing else.
    pub release_env: Option<&'a str>,
    /// `ATLAS_BUILD_VERSION`: it can mark a build as unreleased, never as released.
    pub build_version: Option<&'a str>,
    /// The short commit, when known.
    pub hash: Option<&'a str>,
    /// Git describes this source tree; not so for a source archive.
    pub repository: bool,
    /// Git said that no file differs from the commit.
    pub clean: bool,
    /// The commit is tagged `v<version>`.
    pub tagged: bool,
}

/// The version to show: plain `M.m.p` only for a published one.
pub fn version(facts: &Facts) -> String {
    let plain = facts.version;
    if let Some(given) = facts.build_version
        && given != plain
        && given.contains('+')
    {
        return given.to_string();
    }
    let forced = facts.release_env == Some("1") && (facts.tagged || !facts.repository);
    if forced || (facts.tagged && facts.clean && facts.hash.is_some()) {
        plain.to_string()
    } else {
        format!("{plain}+{}", facts.hash.unwrap_or("unknown"))
    }
}

/// Whether this build is the released app. `Err` when it was given the released identifier without
/// being one, which would install over the released app.
pub fn released(
    release_profile: bool,
    version: &str,
    identifier: &str,
) -> Result<bool, &'static str> {
    if identifier != RELEASED_IDENTIFIER {
        return Ok(false);
    }
    if !release_profile || version.is_empty() || version.contains('+') {
        return Err(
            "the released identifier is only for an optimized build of a published version",
        );
    }
    Ok(true)
}
