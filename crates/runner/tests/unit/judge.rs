use super::*;
use serde_json::json;

#[test]
fn the_child_is_never_told_the_expected_values() {
    let task = Task {
        language: Language::Lua,
        source: "function f(x) return x end".into(),
        function: "f".into(),
        cases: vec![Case {
            args: vec![json!(1)],
            expected: json!("only-the-app-knows"),
            hidden: true,
        }],
        any_order: false,
    };
    let sent = String::from_utf8(request(&task).unwrap()).unwrap();
    assert!(!sent.contains("only-the-app-knows") && !sent.contains("expected"));
}
