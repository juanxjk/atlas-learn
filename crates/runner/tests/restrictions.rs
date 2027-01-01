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

fn js(source: &str) -> atlas_runner::Outcome {
    run_here(Language::Javascript, source)
}

#[test]
fn javascript_runs_and_reports_errors() {
    let out = js(
        "const a = [1,2,3]; console.log('sum', a.reduce((x, y) => x + y)); console.log({a}, null, undefined)",
    );
    assert_eq!(out.output, "sum 6\n{\"a\":[1,2,3]} null undefined\n");
    assert_eq!(out.error, None);
    assert!(
        js("throw new Error('boom')")
            .error
            .unwrap()
            .contains("boom")
    );
    assert_eq!(
        js("Promise.resolve(1).then(v => console.log(v))").output,
        "1\n"
    );
}

#[test]
fn javascript_has_no_way_out() {
    for name in [
        "require",
        "process",
        "fetch",
        "XMLHttpRequest",
        "std",
        "os",
        "Deno",
        "window",
    ] {
        assert_eq!(
            js(&format!("console.log(typeof {name})")).output,
            "undefined\n",
            "{name}"
        );
    }
    for source in [
        "import * as os from 'os'",
        "import('os').then(() => console.log('loaded'))",
    ] {
        let out = js(source);
        assert!(!out.output.contains("loaded"), "{source}");
    }
}

#[test]
fn javascript_is_limited() {
    let memory = js("const t = []; while (true) t.push('x'.repeat(1000000) + t.length)");
    assert!(memory.error.is_some());
    let flood = js("while (true) console.log('é'.repeat(1000))");
    assert!(flood.truncated && flood.output.len() <= MAX_OUTPUT);
    assert!(
        js("function f() { return f() } f()").error.is_some(),
        "deep recursion"
    );
}
