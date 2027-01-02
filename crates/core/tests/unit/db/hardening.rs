use super::*;

#[test]
fn a_profile_connection_never_trusts_its_schema_and_is_defensive() {
    let db = Db::in_memory().unwrap();
    let trusted: i64 = db
        .conn
        .pragma_query_value(None, "trusted_schema", |r| r.get(0))
        .unwrap();
    assert_eq!(trusted, 0);
    let defensive = db
        .conn
        .db_config(rusqlite::config::DbConfig::SQLITE_DBCONFIG_DEFENSIVE)
        .unwrap();
    assert!(defensive);
}
