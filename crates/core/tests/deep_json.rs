//! JSON crafted to get past serde_json's depth limit (RUSTSEC-2026-0650). A stack overflow aborts
//! the process, so the import runs in a child process: this test binary, started again.

use std::process::Command;
use std::thread;

use atlas_core::Error;
use atlas_core::format::{extract, parse};

const CASE: &str = "ATLAS_LEARN_DEEP_JSON_CASE";
const DONE: &str = "deep-json-child-returned";
/// The default for a Rust thread, set here so that all three systems test the same stack.
const STACK: usize = 2 * 1024 * 1024;
/// Each layer is 120 arrays inside a new JSON text.
const LAYERS: usize = 200;

/// The advisory's input. Only serde_json's `raw_value` feature reads the key this way.
fn nested() -> String {
    let token = std::any::type_name::<serde_json::value::RawValue>();
    assert!(token.ends_with("RawValue"));
    let mut nested = "1".to_string();
    for _ in 0..LAYERS {
        let text = format!("{}{nested}{}", "[".repeat(120), "]".repeat(120))
            .replace('\\', "\\u005c")
            .replace('"', "\\u0022");
        nested = format!(r#"{{"$serde_json::private::RawValue":"{text}"}}"#);
    }
    nested
}

/// The places of an import where a value of any shape is read.
fn payload(case: &str) -> String {
    match case {
        "version" => format!(r#"{{"version":{},"topic":["A"],"items":[]}}"#, nested()),
        "test value" => format!(
            r#"{{"version":1,"topic":["A"],"items":[{{"type":"challenge","title":"t","prompt":"p",
            "difficulty":"easy","function":"f","starter":{{"lua":"function f(x) end"}},
            "tests":[{{"args":[{}],"expected":1}}]}}]}}"#,
            nested()
        ),
        "ordinary" => {
            r#"{"version":1,"topic":["A"],"items":[{"type":"note","title":"t","body":"b"}]}"#.into()
        }
        other => panic!("unknown case {other}"),
    }
}

#[test]
fn deeply_nested_json_is_refused_without_overflowing_the_stack() {
    if let Ok(case) = std::env::var(CASE) {
        let text = format!("Here it is:\n```json\n{}\n```\n", payload(&case));
        // Says the nested value itself was refused, not something else around it.
        let reason = (case == "test value").then_some("nesting of RawValue");
        let refused = thread::Builder::new()
            .stack_size(STACK)
            .spawn(move || match extract(&text).and_then(parse) {
                Ok(_) => false,
                Err(Error::Invalid(list)) => {
                    let list = list.join("; ");
                    assert!(reason.is_none_or(|r| list.contains(r)), "{list}");
                    true
                }
                Err(other) => panic!("unexpected error: {other:?}"),
            })
            .unwrap()
            .join()
            .unwrap();
        assert_eq!(refused, case != "ordinary");
        println!("{DONE}");
        return;
    }
    // "ordinary" shows that the small stack is enough for an import that is fine.
    for case in ["ordinary", "version", "test value"] {
        let out = Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "deeply_nested_json_is_refused_without_overflowing_the_stack",
                "--nocapture",
            ])
            .env(CASE, case)
            .output()
            .unwrap();
        let stdout = String::from_utf8_lossy(&out.stdout);
        assert!(
            out.status.success() && stdout.contains(DONE),
            "{case}: the child ended with {}\n{stdout}\n{}",
            out.status,
            String::from_utf8_lossy(&out.stderr)
        );
    }
}
