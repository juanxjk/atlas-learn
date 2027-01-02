use super::*;

fn payload(starter: &str) -> String {
    serde_json::json!({"version":1,"topic":["T"],"items":[{
            "type":"challenge","key":"sum","title":"Sum","difficulty":"easy","prompt":"Add.",
            "function":"sum","starter":{"lua":starter},
            "tests":[{"args":[1],"expected":1}]}]})
    .to_string()
}

const FIRST: &str = "function sum(n)\nend\n";
const OTHER: &str = "function sum(n)\n  return 0\nend\n";

fn options() -> crate::ImportOptions {
    crate::ImportOptions {
        create_topics: true,
        update_existing: true,
    }
}

#[test]
fn a_challenge_from_an_agent_never_counts_as_shipped_whatever_its_name() {
    for source in ["mcp:test", "mcp:seed", "app", "github"] {
        let mut db = Db::in_memory().unwrap();
        db.import(&payload(FIRST), source, options(), 1).unwrap();
        assert!(!db.challenges().unwrap()[0].shipped, "{source}");
    }
}

#[test]
fn an_agent_replacing_a_shipped_challenge_loses_its_mark_until_undone() {
    let mut db = Db::in_memory().unwrap();
    db.import(&payload(FIRST), SHIPPED, options(), 1).unwrap();
    let id = db.challenges().unwrap()[0].id;
    db.record_attempt(id, 1, true, 5, 2).unwrap();
    db.import(&payload(OTHER), "mcp:test", options(), 3)
        .unwrap();
    let after = &db.challenges().unwrap()[0];
    assert!(!after.shipped && !after.solved);
    let batch = db.agent_batches().unwrap()[0].id;
    db.undo_batch(batch).unwrap();
    let back = &db.challenges().unwrap()[0];
    assert!(back.shipped && back.solved);
}

#[test]
fn undo_names_the_items_it_removed() {
    let mut db = Db::in_memory().unwrap();
    db.import(&payload(FIRST), "mcp:test", options(), 1)
        .unwrap();
    let id = db.challenges().unwrap()[0].id;
    let batch = db.agent_batches().unwrap()[0].id;
    assert_eq!(db.undo_batch(batch).unwrap().removed_items, [id]);
}

#[test]
fn undo_keeps_an_agent_challenge_the_user_submitted() {
    let mut db = Db::in_memory().unwrap();
    db.import(&payload(FIRST), "mcp:test", options(), 1)
        .unwrap();
    let id = db.challenges().unwrap()[0].id;
    db.record_attempt(id, 1, false, 5, 2).unwrap();
    let batch = db.agent_batches().unwrap()[0].id;
    let report = db.undo_batch(batch).unwrap();
    assert_eq!((report.removed, report.kept), (0, 1));
    assert!(report.removed_items.is_empty());
    assert_eq!(db.challenges().unwrap().len(), 1);
}
