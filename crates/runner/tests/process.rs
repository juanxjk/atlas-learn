use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use atlas_runner::{Language, Outcome, process};

fn program() -> &'static Path {
    Path::new(env!("CARGO_BIN_EXE_atlas-runner"))
}

fn run(language: Language, source: &str, millis: u64) -> Outcome {
    let timeout = Duration::from_millis(millis);
    process::run(
        program(),
        language,
        source,
        timeout,
        &AtomicBool::new(false),
    )
}

#[test]
fn runs_in_a_child() {
    let out = run(Language::Lua, "print(1 + 1)", 5_000);
    assert_eq!((out.output.as_str(), out.error), ("2\n", None));
    assert_eq!(
        run(Language::Javascript, "console.log(2 * 3)", 5_000).output,
        "6\n"
    );
}

#[test]
fn kills_what_never_ends() {
    for (language, source) in [
        (Language::Lua, "while true do end"),
        (
            Language::Lua,
            "while true do pcall(function() while true do end end) end",
        ),
        // A single library call that backtracks for ages: no interpreter hook would interrupt it.
        (
            Language::Lua,
            "string.find(string.rep('a', 100000), '.-.-.-.-b$')",
        ),
        (Language::Javascript, "for (;;) {}"),
        (Language::Javascript, "/(a+)+$/.test('a'.repeat(40) + 'b')"),
        (
            Language::Javascript,
            // The callback returns nothing, so no promise holds the one before it: a chain
            // that did would hit the memory limit, sooner or later by the machine's speed.
            "const f = () => { Promise.resolve().then(() => { f(); }); }; f()",
        ),
    ] {
        let started = Instant::now();
        let error = run(language, source, 500).error.unwrap_or_default();
        assert!(error.contains("too long"), "{source}: {error}");
        assert!(started.elapsed() < Duration::from_secs(5), "{source}");
    }
}

#[test]
fn stops_on_request_and_survives_crashes() {
    let stop = AtomicBool::new(false);
    thread::scope(|scope| {
        let handle = scope.spawn(|| {
            process::run(
                program(),
                Language::Lua,
                "while true do end",
                Duration::from_secs(30),
                &stop,
            )
        });
        thread::sleep(Duration::from_millis(200));
        stop.store(true, Ordering::Relaxed);
        assert_eq!(handle.join().unwrap().error.as_deref(), Some("stopped"));
    });
    let deep = run(
        Language::Lua,
        "local function f() return 1 + f() end f()",
        5_000,
    );
    assert!(deep.error.is_some());
}

#[test]
fn printing_cannot_use_memory_past_the_limits() {
    // Each of these would copy about a gigabyte outside the interpreter's limit, if copied whole.
    for (language, source) in [
        (
            Language::Lua,
            "local s = string.rep('x', 10485760) local t = {} for i = 1, 100 do t[i] = s end print(table.unpack(t))",
        ),
        (
            Language::Lua,
            "local o = setmetatable({}, {__tostring = function() return string.rep('y', 10485760) end}) print(o, o, o, o, o, o, o, o)",
        ),
        (
            Language::Javascript,
            "console.log(...Array(100).fill('x'.repeat(10485760)))",
        ),
    ] {
        let out = run(language, source, 5_000);
        assert!(out.truncated, "{source}: {:?}", out.error);
        assert!(out.output.len() <= atlas_runner::MAX_OUTPUT);
    }
}

#[test]
fn odd_values_print_and_throw_readably() {
    assert_eq!(run(Language::Lua, "print('a\\255b')", 5_000).error, None);
    assert_eq!(
        run(Language::Javascript, "console.log('\\uD800')", 5_000).error,
        None
    );
    let thrown = run(Language::Javascript, "throw { code: 7 }", 5_000)
        .error
        .unwrap();
    assert!(
        thrown.contains("\"code\":7") && !thrown.contains("0x"),
        "{thrown}"
    );
    let deep = run(
        Language::Javascript,
        "function f() { return f() } f()",
        5_000,
    )
    .error
    .unwrap();
    assert!(deep.contains("stack"), "{deep}");
}

#[test]
fn the_child_leaves_when_the_app_does() {
    use std::io::Write;
    use std::process::{Command, Stdio};

    let mut child = Command::new(program())
        .arg(process::ARGUMENT)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .spawn()
        .unwrap();
    let request = br#"{"language":"lua","source":"while true do end"}"#;
    let mut input = child.stdin.take().unwrap();
    writeln!(input, "{}", request.len()).unwrap();
    input.write_all(request).unwrap();
    thread::sleep(Duration::from_millis(300));
    assert!(child.try_wait().unwrap().is_none(), "still running");

    let closed = Instant::now();
    drop(input);
    child.wait().unwrap();
    // Well before the child's own time limit would end it.
    assert!(closed.elapsed() < Duration::from_secs(3));
}

#[test]
fn a_failed_promise_is_reported() {
    for source in [
        "Promise.resolve().then(() => { throw new Error('x') })",
        "async function main() { throw new Error('x') } main()",
        // Out of memory: in a callback, and between the steps of an async function. Where
        // the steps are slow, each also keeps a block, to run out well within the time limit.
        "const a = []; Promise.resolve().then(() => { for (;;) a.push({}) })",
        "const a = []; async function main() { for (;;) { await 0; a.push({ x: a.length }, new Uint8Array(100)) } } main()",
        "const f = (n) => Promise.resolve().then(() => f(n + 1)); f(0).then(() => console.log('done'))",
        // A second task that catches errors must not hide the one that ran out of memory.
        "async function main() { const a = []; for (;;) { await 0; a.push(new Uint8Array(4000)) } } main();
         (async () => { for (let i = 0; i < 600000; i++) { await 0; try { throw 1 } catch {} } })()",
    ] {
        let out = run(Language::Javascript, source, 10_000);
        // Its own failure, not the process being stopped for its time or memory.
        let error = out.error.clone().unwrap_or_default();
        assert!(
            error.contains("memory") || error.contains("promise"),
            "{source}: {out:?}"
        );
        assert!(!out.output.contains("done"), "{source}");
    }
}

#[test]
fn a_promise_failure_something_handles_is_not_an_error() {
    let source = "const p = Promise.reject(new Error('a')); p.catch((e) => console.log(e.message));
        async function main() { try { await Promise.reject(new Error('b')) } catch (e) { console.log(e.message) } }
        main()";
    let out = run(Language::Javascript, source, 5_000);
    assert_eq!(out.error, None);
    assert_eq!(out.output, "a\nb\n");
}

#[test]
fn many_rejections_that_are_all_handled_are_not_an_error() {
    let source = "const all = Array.from({ length: 30000 }, (_, i) => Promise.reject(i));
        Promise.allSettled(all).then((r) => console.log(r.length))";
    let out = run(Language::Javascript, source, 10_000);
    assert_eq!(out.error, None);
    assert_eq!(out.output, "30000\n");
}

#[test]
fn running_out_of_memory_is_an_error_even_when_a_promise_handles_it() {
    let fill = "const a = []; for (;;) a.push({ n: a.length })";
    for source in [
        format!("new Promise(() => {{ {fill} }}).catch(() => {{}}); console.log('end')"),
        format!("async function f() {{ {fill} }} f().catch(() => {{}})"),
    ] {
        let out = run(Language::Javascript, &source, 10_000);
        let error = out.error.clone().unwrap_or_default();
        assert!(error.contains("out of memory"), "{source}: {out:?}");
    }
}
