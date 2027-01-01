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
mod tests {
    use super::*;
    use serde::de::IntoDeserializer;
    use serde::de::value::Error;

    fn link(name: &str) -> Result<Link, Error> {
        Link::deserialize(name.into_deserializer())
    }

    #[test]
    fn link_names_map_to_the_two_addresses() {
        assert_eq!(link("author").unwrap().url(), "https://github.com/juanxjk");
        assert_eq!(
            link("repository").unwrap().url(),
            "https://github.com/juanxjk/atlas-learn"
        );
    }

    #[test]
    fn link_refuses_anything_else() {
        for name in ["", "Author", "https://github.com/juanxjk", "file:///etc"] {
            assert!(link(name).is_err(), "{name}");
        }
    }

    #[test]
    fn link_text_shown_in_the_window_is_what_opens() {
        let shown = include_str!("../../src/lib/links.ts");
        for link in [Link::Author, Link::Repository] {
            assert!(shown.contains(&format!("\"{}\"", link.url())));
        }
    }
}
