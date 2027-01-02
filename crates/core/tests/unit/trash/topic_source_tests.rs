use super::source_tests::sources;

/// How many times each file reads `topics` itself. A new read goes through `live_topics`.
const RAW_TOPICS: [(&str, usize); 5] = [
    // Whether the library was ever used.
    ("db.rs", 1),
    // The figures of a profile that is not open, read without the views.
    ("profiles.rs", 1),
    // Counts what is in the Trash under each topic.
    ("study.rs", 1),
    // Moving content and checking a topic is empty see what is trashed.
    ("topics.rs", 6),
    // The Trash itself.
    ("trash.rs", 10),
];

#[test]
fn topics_are_read_through_the_view() {
    let sources = sources();
    for (file, _) in RAW_TOPICS {
        assert!(sources.contains_key(file), "{file} was not read");
    }
    for (name, code) in sources {
        let words: Vec<&str> = code.split_whitespace().collect();
        let raw = words
            .windows(2)
            .filter(|w| {
                (w[0].ends_with("FROM") || w[0].ends_with("JOIN"))
                    && w[1].strip_prefix("topics").is_some_and(|rest| {
                        !rest.starts_with(|c: char| c.is_alphanumeric() || c == '_')
                    })
            })
            .count();
        let allowed = RAW_TOPICS
            .iter()
            .find(|(file, _)| *file == name)
            .map_or(0, |(_, n)| *n);
        assert_eq!(raw, allowed, "{name}");
    }
}
