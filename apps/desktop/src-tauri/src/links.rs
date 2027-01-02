//! The only addresses the app opens. The window names one; it never sends an address.

use serde::Deserialize;

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Link {
    Author,
    Repository,
}

impl Link {
    pub fn url(self) -> &'static str {
        match self {
            Link::Author => "https://github.com/juanxjk",
            Link::Repository => "https://github.com/juanxjk/atlas-learn",
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/links.rs"]
mod tests;
