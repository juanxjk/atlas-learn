//! The link a user pastes, turned into a repository the app may download.
//!
//! Only `https://github.com/<owner>/<repo>` (also without the scheme or as `<owner>/<repo>`),
//! optionally with `/tree/<ref>`, is understood. The address that is downloaded is built from the
//! validated parts, never from the pasted text, and always names `codeload.github.com`.

/// The one host a download goes to.
pub const ARCHIVE_HOST: &str = "codeload.github.com";

const MAX_OWNER: usize = 39;
const MAX_REPO: usize = 100;
const MAX_REF: usize = 200;

/// Why a link was refused. `code` is a stable name for the interface to translate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkError {
    Empty,
    NotGithub,
    Owner,
    Repo,
    Ref,
    Extra,
}

impl LinkError {
    pub fn code(self) -> &'static str {
        match self {
            LinkError::Empty => "link_empty",
            LinkError::NotGithub => "link_not_github",
            LinkError::Owner => "link_owner",
            LinkError::Repo => "link_repo",
            LinkError::Ref => "link_ref",
            LinkError::Extra => "link_extra",
        }
    }
}

impl std::fmt::Display for LinkError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            LinkError::Empty => "the link is empty",
            LinkError::NotGithub => "only github.com links are supported",
            LinkError::Owner => "the owner in the link is not valid",
            LinkError::Repo => "the repository in the link is not valid",
            LinkError::Ref => "the branch or tag in the link is not valid",
            LinkError::Extra => "the link must point at a repository, or at /tree/<branch>",
        })
    }
}

impl std::error::Error for LinkError {}

/// A repository, and the branch or tag asked for (none means the default branch).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Repo {
    pub owner: String,
    pub name: String,
    pub git_ref: Option<String>,
}

impl Repo {
    pub fn parse(text: &str) -> Result<Repo, LinkError> {
        let text = text.trim();
        if text.is_empty() {
            return Err(LinkError::Empty);
        }
        let (rest, with_scheme) = match text.split_once("://") {
            Some((scheme, rest)) if scheme.eq_ignore_ascii_case("https") => (rest, true),
            Some(_) => return Err(LinkError::NotGithub),
            None => (text, false),
        };
        let (first, after) = rest.split_once('/').unwrap_or((rest, ""));
        // A first part that is not an owner name is a host: only github.com itself is allowed.
        let path = if first.eq_ignore_ascii_case("github.com") {
            after
        } else if with_scheme || first.contains(['.', ':', '@']) {
            // After `https://` comes a host, and only github.com is one.
            return Err(LinkError::NotGithub);
        } else {
            rest
        };
        let path = path.strip_suffix('/').unwrap_or(path);
        let parts: Vec<&str> = path.split('/').collect();
        let (owner, name, git_ref) = match parts.as_slice() {
            [owner, name] => (*owner, *name, None),
            [owner, name, "tree", rest @ ..] if !rest.is_empty() => {
                (*owner, *name, Some(rest.join("/")))
            }
            [_, _, ..] => return Err(LinkError::Extra),
            _ => return Err(LinkError::Repo),
        };
        let name = name.strip_suffix(".git").unwrap_or(name);
        if !valid_owner(owner) {
            return Err(LinkError::Owner);
        }
        if !valid_repo(name) {
            return Err(LinkError::Repo);
        }
        if git_ref.as_deref().is_some_and(|r| !valid_ref(r)) {
            return Err(LinkError::Ref);
        }
        Ok(Repo {
            owner: owner.to_string(),
            name: name.to_string(),
            git_ref,
        })
    }

    /// The address of the zip. Built only from the checked parts.
    pub fn archive_url(&self) -> String {
        let git_ref = self.git_ref.as_deref().unwrap_or("HEAD");
        format!(
            "https://{ARCHIVE_HOST}/{}/{}/zip/{git_ref}",
            self.owner, self.name
        )
    }

    /// `owner/repo`, rebuilt from the checked parts, for showing to the user.
    pub fn display(&self) -> String {
        format!("{}/{}", self.owner, self.name)
    }
}

fn valid_owner(owner: &str) -> bool {
    (1..=MAX_OWNER).contains(&owner.len())
        && owner
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        && !owner.starts_with('-')
        && !owner.ends_with('-')
}

fn valid_repo(name: &str) -> bool {
    (1..=MAX_REPO).contains(&name.len())
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
        && name != "."
        && name != ".."
}

fn valid_ref(git_ref: &str) -> bool {
    (1..=MAX_REF).contains(&git_ref.len())
        && git_ref
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-' | b'/'))
        && !git_ref.contains("..")
        && git_ref
            .split('/')
            .all(|segment| !segment.is_empty() && segment != ".")
}
