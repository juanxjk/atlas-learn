use atlas_core::study::Topic;
use atlas_core::{Db, Error};

const NOW: i64 = 1_800_000_000;

fn find<'a>(topics: &'a [Topic], name: &str) -> Option<&'a Topic> {
    topics.iter().find_map(|t| {
        if t.name == name {
            Some(t)
        } else {
            find(&t.children, name)
        }
    })
}

#[test]
fn creates_and_renames() {
    let mut db = Db::in_memory().unwrap();
    let math = db.create_topic(None, " Math ").unwrap();
    let algebra = db.create_topic(Some(math), "Algebra").unwrap();
    assert!(
        db.create_topic(None, "math").is_err(),
        "same name, ignoring case"
    );
    assert!(matches!(
        db.create_topic(None, "  "),
        Err(Error::Invalid(_))
    ));
    assert!(db.create_topic(Some(999), "x").is_err());

    db.rename_topic(math, "MATH").unwrap();
    db.create_topic(Some(math), "Geometry").unwrap();
    assert!(db.rename_topic(algebra, "geometry").is_err());
    assert!(find(&db.topics(NOW).unwrap(), "MATH").is_some());

    let mut parent = math;
    for level in 2..=16 {
        parent = db
            .create_topic(Some(parent), &format!("level {level}"))
            .unwrap();
    }
    assert!(db.create_topic(Some(parent), "too deep").is_err());
}
