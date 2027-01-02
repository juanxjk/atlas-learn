use super::*;

#[test]
fn a_table_in_the_file_named_like_a_view_is_not_read() {
    let conn = Connection::open_in_memory().unwrap();
    conn.execute_batch(&format!(
            "{} INSERT INTO topics (id, name, name_fold) VALUES (1, 'Rust', 'rust');
             INSERT INTO items (id, topic_id, kind, content, revision) VALUES (7, 1, 'note', '{{}}', 1);
             CREATE TABLE live_items (id INTEGER); INSERT INTO live_items VALUES (99);",
            crate::db::SCHEMA
        ))
        .unwrap();
    create_views(&conn).unwrap();
    let id: i64 = conn
        .query_row("SELECT id FROM live_items", [], |r| r.get(0))
        .unwrap();
    assert_eq!(id, 7);
}
