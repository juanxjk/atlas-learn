use atlas_runner::{Language, MAX_OUTPUT, run_here};

fn lua(source: &str) -> atlas_runner::Outcome {
    run_here(Language::Lua, source)
}

#[test]
fn lua_runs_and_reports_errors() {
    let out = lua(
        "local t = {1,2,3}\nprint('sum', t[1] + t[2] + t[3])\nprint(string.upper('a'), math.floor(2.5))",
    );
    assert_eq!(out.output, "sum\t6\nA\t2\n");
    assert_eq!(out.error, None);
    assert!(lua("error('boom')").error.unwrap().contains("boom"));
}

#[test]
fn lua_has_no_way_out() {
    for name in [
        "io",
        "os",
        "package",
        "debug",
        "require",
        "load",
        "loadfile",
        "dofile",
        "string.dump",
    ] {
        let out = lua(&format!("print(type({name}))"));
        assert_eq!(out.output, "nil\n", "{name}");
    }
    assert!(
        lua("\u{1b}Lua binary chunk").error.is_some(),
        "bytecode refused"
    );
}

#[test]
fn lua_is_limited() {
    let memory = lua("local t = {} while true do t[#t+1] = string.rep('x', 1000000) .. #t end");
    assert!(memory.error.unwrap().contains("memory"));
    let flood = lua("while true do print(string.rep('é', 1000)) end");
    assert!(flood.truncated && flood.output.len() <= MAX_OUTPUT);
    assert!(
        lua(&" ".repeat(200_000))
            .error
            .unwrap()
            .contains("too long")
    );
}
