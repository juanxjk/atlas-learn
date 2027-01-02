use std::collections::BTreeMap;
use std::path::Path;

/// Every source file under `src`, by its path from there (with `/` on every system), up to its tests.
pub(super) fn sources() -> BTreeMap<String, String> {
    fn read(folder: &Path, below: &str, found: &mut BTreeMap<String, String>) {
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            let name = format!("{below}{}", path.file_name().unwrap().to_str().unwrap());
            if path.is_dir() {
                read(&path, &format!("{name}/"), found);
            } else if path.extension().is_some_and(|e| e == "rs") {
                let text = std::fs::read_to_string(&path).unwrap();
                let code = text.split("#[cfg(test)]").next().unwrap();
                found.insert(name, code.to_string());
            }
        }
    }
    let mut found = BTreeMap::new();
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    read(&src, "", &mut found);
    found
}

/// How many times each file reads `items` itself, trashed rows included. A new read goes
/// through `live_items`; if it must see the Trash, raise the number here and say why.
const RAW_ITEMS: [(&str, usize); 5] = [
    // The figures of a profile that is not open, read without the views.
    ("profiles.rs", 1),
    // Moving content carries what is trashed.
    ("topics.rs", 3),
    // An item the user trashed counts as kept.
    ("undo.rs", 5),
    // The Trash itself.
    ("trash.rs", 12),
    // Counts what is in the Trash under each topic.
    ("study.rs", 1),
];

#[test]
fn items_are_read_through_the_view() {
    let sources = sources();
    for (file, _) in RAW_ITEMS {
        assert!(sources.contains_key(file), "{file} was not read");
    }
    for (name, code) in sources {
        let words: Vec<&str> = code.split_whitespace().collect();
        let raw = words
            .windows(2)
            .filter(|w| {
                (w[0].ends_with("FROM") || w[0].ends_with("JOIN"))
                    && w[1].strip_prefix("items").is_some_and(|rest| {
                        !rest.starts_with(|c: char| c.is_alphanumeric() || c == '_')
                    })
            })
            .count();
        let allowed = RAW_ITEMS
            .iter()
            .find(|(file, _)| *file == name)
            .map_or(0, |(_, n)| *n);
        assert_eq!(raw, allowed, "{name}");
    }
}
