#[test]
fn a_refused_check_is_one_flat_object() {
    let refusal = super::Refusal {
        fix: Some("please fix".into()),
        failure: atlas_core::Error::Changed.into(),
    };
    let sent = serde_json::to_value(refusal).unwrap();
    assert_eq!(sent["code"], "changed_since_check");
    assert_eq!(sent["fix"], "please fix");
    assert!(sent["message"].is_string() && sent["details"].is_array());
}
