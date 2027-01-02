//! The names a script can use, written to a file the editor reads for completion. The test fails when the
//! file no longer matches the real sandbox. To refresh it: `UPDATE_SANDBOX_GLOBALS=1 cargo test sandbox_globals`.

use atlas_runner::{Language, run_here};
use serde_json::{Map, Value, json};

const LUA: &str = r#"
local names = {}
for name in pairs(_G) do names[#names + 1] = name end
table.sort(names)
for _, name in ipairs(names) do
  local value = _G[name]
  local members = {}
  if type(value) == "table" and name ~= "_G" then
    for member in pairs(value) do members[#members + 1] = tostring(member) end
    table.sort(members)
  end
  print(name .. "|" .. type(value) .. "|" .. table.concat(members, ","))
end
"#;

const JS: &str = r#"
const skip = ["prototype", "length", "name", "caller", "arguments"];
for (const name of Object.getOwnPropertyNames(globalThis).sort()) {
  const value = globalThis[name];
  const kind = typeof value;
  let members = [];
  if ((kind === "object" || kind === "function") && value !== null && name !== "globalThis") {
    members = Object.getOwnPropertyNames(value).filter((m) => !skip.includes(m)).sort();
  }
  console.log(name + "|" + kind + "|" + members.join(","));
}
"#;

fn collect(language: Language, source: &str) -> Value {
    let out = run_here(language, source);
    assert_eq!(out.error, None);
    assert!(!out.truncated, "the listing was cut at the output limit");
    let mut globals = Vec::new();
    let mut members = Map::new();
    for line in out.output.lines() {
        let mut parts = line.splitn(3, '|');
        let (name, kind, list) = (
            parts.next().unwrap(),
            parts.next().unwrap(),
            parts.next().unwrap(),
        );
        globals.push(json!({ "name": name, "kind": kind }));
        if !list.is_empty() {
            members.insert(name.into(), json!(list.split(',').collect::<Vec<_>>()));
        }
    }
    json!({ "globals": globals, "members": members })
}

#[test]
fn sandbox_globals_match_the_editor_file() {
    let fresh =
        json!({ "lua": collect(Language::Lua, LUA), "js": collect(Language::Javascript, JS) });
    let mut text = serde_json::to_string_pretty(&fresh).unwrap();
    text.push('\n');

    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../apps/desktop/src/lib/code/sandboxGlobals.json"
    );
    if std::env::var_os("UPDATE_SANDBOX_GLOBALS").is_some() {
        std::fs::write(path, &text).unwrap();
    }
    let stored = std::fs::read_to_string(path).unwrap_or_default();
    assert!(
        stored == text,
        "sandboxGlobals.json is out of date: run UPDATE_SANDBOX_GLOBALS=1 cargo test sandbox_globals"
    );

    // What the sandbox removes must never be offered.
    let lua = &fresh["lua"]["globals"];
    for gone in [
        "load",
        "loadfile",
        "dofile",
        "require",
        "collectgarbage",
        "warn",
        "io",
        "os",
        "debug",
        "package",
    ] {
        assert!(
            !lua.as_array().unwrap().iter().any(|g| g["name"] == gone),
            "{gone}"
        );
    }
    assert!(
        !fresh["lua"]["members"]["string"]
            .as_array()
            .unwrap()
            .contains(&json!("dump"))
    );
}
