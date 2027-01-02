use super::*;

/// Every global a challenge could name before its source loads.
fn builtins() -> Vec<String> {
    let sink = Shared::default();
    let lua = lua::sandbox(&sink).unwrap();
    let mut names: Vec<String> = lua
        .globals()
        .pairs::<String, mlua::Value>()
        .map(|pair| pair.unwrap().0)
        .collect();
    let (_runtime, context) = js::engine().unwrap();
    context.with(|ctx| {
        js::console(&ctx, &sink).unwrap();
        let all: Vec<String> = ctx
            .eval(
                "[globalThis, Object.getPrototypeOf(globalThis), Object.prototype]
                     .flatMap(o => Object.getOwnPropertyNames(o))",
            )
            .unwrap();
        names.extend(all);
    });
    // Only names the import format could otherwise accept.
    names.retain(|n| {
        n.starts_with(|c: char| c.is_ascii_alphabetic())
            && n.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
    });
    names.sort();
    names.dedup();
    names
}

#[test]
fn a_built_in_never_stands_in_for_a_solution() {
    let names = builtins();
    for (language, name) in [
        (Language::Lua, "pcall"),
        (Language::Lua, "print"),
        (Language::Javascript, "Function"),
        (Language::Javascript, "String"),
        (Language::Javascript, "toString"),
        (Language::Javascript, "console"),
    ] {
        assert!(names.iter().any(|n| n == name), "{name}");
        let error = call(language, "", name, &[Value::from(1)], &Shared::default()).err();
        assert_eq!(error, Some(taken(name)));
    }
}

#[test]
fn the_import_format_refuses_every_built_in_name() {
    let accepted: Vec<String> = builtins()
        .into_iter()
        .filter(|name| {
            let json = serde_json::json!({ "version": 1, "topic": ["t"], "items": [{
                "type": "challenge", "title": "t", "prompt": "p", "difficulty": "easy",
                "function": name, "starter": { "lua": name },
                "tests": [{ "args": [1], "expected": 1 }]
            }]});
            atlas_core::format::parse(&json.to_string()).is_ok()
        })
        .collect();
    assert!(accepted.is_empty(), "{}", accepted.join(" "));
}
