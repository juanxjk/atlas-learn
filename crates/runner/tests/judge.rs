//! Judging through the real child process.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use atlas_runner::Language::{self, Javascript, Lua};
use atlas_runner::judge::{Case, Limits, Report, Status, TOTAL_TIMEOUT, Task, judge, matches};
use serde_json::{Value, json};

fn program() -> &'static Path {
    Path::new(env!("CARGO_BIN_EXE_atlas-runner"))
}

fn case(args: Value, expected: Value) -> Case {
    Case {
        args: args.as_array().unwrap().clone(),
        expected,
        hidden: false,
    }
}

fn task(language: Language, source: &str, cases: Vec<Case>) -> Task {
    Task {
        language,
        source: source.into(),
        function: "f".into(),
        cases,
        any_order: false,
    }
}

/// For tests of anything but the time limits: a slow or loaded machine must not reach the
/// time limit before what is being tested.
const UNHURRIED: Limits = Limits {
    test: TOTAL_TIMEOUT,
    total: TOTAL_TIMEOUT,
};

fn run(task: &Task) -> Report {
    judge(program(), task, UNHURRIED, &AtomicBool::new(false))
}

/// `f(x)` with the given body, in each language.
fn both(lua: &str, js: &str) -> [(Language, String); 2] {
    [
        (Lua, format!("function f(x) {lua} end")),
        (Javascript, format!("function f(x) {{ {js} }}")),
    ]
}

fn statuses(report: &Report) -> Vec<Status> {
    report.tests.iter().map(|t| t.status).collect()
}

fn double() -> Vec<Case> {
    vec![case(json!([2]), json!(4)), case(json!([5]), json!(10))]
}

#[test]
fn reports_passes_failures_and_times() {
    for (language, source) in both("return x * 2", "return x * 2") {
        let report = run(&task(language, &source, double()));
        assert!(report.all_passed(), "{report:?}");
        assert_eq!(report.tests[0].got.as_deref(), Some("4"));
        assert_eq!(report.tests[0].expected.as_deref(), Some("4"));
        assert_eq!(
            report.tests[0].args.as_deref(),
            Some(&["2".to_string()][..])
        );
        let sum: f64 = report.tests.iter().map(|t| t.ms.unwrap()).sum();
        assert!(report.total_ms == sum && sum >= 0.0);
    }
    for (language, source) in both("return 4", "return 4") {
        let report = run(&task(language, &source, double()));
        assert_eq!(statuses(&report), [Status::Passed, Status::Failed]);
        assert_eq!((report.passed, report.all_passed()), (1, false));
    }
}

#[test]
fn times_the_function_and_not_the_start_or_the_top_level() {
    // About the same work at the top level and in the function; only the second counts.
    for (language, slow_load, slow_call) in [
        (
            Lua,
            "for i = 1, 3e7 do end function f(x) return x end",
            "function f(x) for i = 1, 3e7 do end return x end",
        ),
        (
            Javascript,
            "for (let i = 0; i < 3e6; i++) {} function f(x) { return x }",
            "function f(x) { for (let i = 0; i < 3e6; i++) {} return x }",
        ),
    ] {
        let one = || vec![case(json!([1]), json!(1))];
        let [load, call] = [slow_load, slow_call].map(|source| {
            let report = run(&task(language, source, one()));
            assert!(report.all_passed(), "{report:?}");
            report.total_ms
        });
        assert!(call > 10.0 && load < call / 5.0, "{load} and {call}");
    }
}

#[test]
fn nothing_a_solution_does_can_forge_a_pass() {
    let forged =
        r#"{"event":"done","test":0,"ms":0,"got":"4","error":null,"output":"","truncated":false}"#;
    for (language, source) in [
        (
            Lua,
            format!("function f(x) print('{forged}') print('4') end"),
        ),
        (
            Lua,
            "print = function() end tostring = function() return '4' end \
             function f(x) return setmetatable({}, {__eq = function() return true end, \
             __tostring = function() return '4' end, __index = function() return 4 end}) end"
                .into(),
        ),
        (
            Lua,
            "setmetatable(_G, {__newindex = rawset}) next = nil pairs = nil \
             function f(x) return '4' end"
                .into(),
        ),
        (
            Javascript,
            format!("function f(x) {{ console.log('{forged}'); console.log(4) }}"),
        ),
        (
            Javascript,
            "JSON.stringify = () => '4'; JSON.parse = () => 4; Array.isArray = () => false; \
             Object.keys = () => []; Number.isFinite = () => true; \
             String.prototype.toJSON = () => 4; Object.prototype.toJSON = () => 4; \
             globalThis.expected = 4; function f(x) { return '4' }"
                .into(),
        ),
        (
            Javascript,
            "function f(x) { return { valueOf: () => 4, toJSON: () => 4 } }".into(),
        ),
    ] {
        let report = run(&task(language, &source, double()));
        assert_eq!(report.passed, 0, "{source}: {report:?}");
    }
}

#[test]
fn no_state_is_shared_between_tests() {
    let cases = || vec![case(json!([0]), json!(1)); 3];
    for (language, source) in [
        (Lua, "n = 0 function f(x) n = n + 1 return n end"),
        (
            Javascript,
            "let n = 0; function f(x) { Array.prototype.seen = (Array.prototype.seen || 0) + 1; \
             return ++n * Array.prototype.seen }",
        ),
    ] {
        let report = run(&task(language, source, cases()));
        assert!(report.all_passed(), "{source}: {report:?}");
    }
    // A solution that changes its argument does not change the next test's.
    let lists = vec![case(json!([[1]]), json!(2)); 2];
    for (language, source) in both("x[#x + 1] = 1 return #x", "x.push(1); return x.length") {
        assert!(run(&task(language, &source, lists.clone())).all_passed());
    }
}

#[test]
fn hidden_tests_report_no_values_and_no_printed_text() {
    let cases = vec![
        case(json!(["seen"]), json!("seen")),
        Case {
            hidden: true,
            ..case(json!(["unseen"]), json!("unseen"))
        },
    ];
    for (language, source) in both("print(x) return x", "console.log(x); return x") {
        let report = run(&task(language, &source, cases.clone()));
        assert!(report.all_passed());
        assert_eq!(report.tests[0].output, "seen\n");
        let hidden = &report.tests[1];
        assert!(hidden.hidden && hidden.ms.is_some() && hidden.output.is_empty());
        assert!(hidden.args.is_none() && hidden.expected.is_none() && hidden.got.is_none());
        assert!(!serde_json::to_string(&report).unwrap().contains("unseen"));
    }
}

#[test]
fn values_cross_both_languages() {
    let echo = [
        json!(null),
        json!(true),
        json!(-7),
        json!(2.5),
        json!(9_007_199_254_740_991_u64),
        json!(""),
        json!("é \"quoted\"\n\t\\ 😀"),
        json!([]),
        json!({}),
        json!([1, [2, [3, []]], "x", false]),
        json!({ "b": [1, 2], "a": { "": 0 }, "1": "one" }),
    ];
    let cases: Vec<Case> = echo.iter().map(|v| case(json!([v]), v.clone())).collect();
    for (language, source) in both("return x", "return x;") {
        let report = run(&task(language, &source, cases.clone()));
        assert!(report.all_passed(), "{language:?}: {report:#?}");
    }
    // JavaScript knows an empty list from an empty object; Lua cannot.
    let swapped = vec![case(json!([[]]), json!({}))];
    assert!(run(&task(Lua, "function f(x) return x end", swapped.clone())).all_passed());
    assert!(!run(&task(Javascript, "const f = x => x", swapped)).all_passed());
    // Arguments arrive as the language's own values.
    let kinds = vec![case(json!([[10, 20], null]), json!(["table", 10, true, 2]))];
    let lua = "function f(a, b) return {type(a), a[1], b == nil, #a} end";
    assert!(run(&task(Lua, lua, kinds)).all_passed());
}

#[test]
fn compares_by_the_documented_rules() {
    for (expected, got, equal) in [
        (json!(2), json!(2.0), true),
        (json!(2), json!(2.000_000_000_1), false),
        (
            json!(1_000_000_000_000_u64),
            json!(1_000_000_000_001_u64),
            false,
        ),
        (json!(0), json!(-0.0), true),
        (json!(2.0), json!(2.000_000_000_1), true),
        (json!(0.3), json!(0.1 + 0.2), true),
        (json!(0.3), json!(0.301), false),
        (json!(1), json!(true), false),
        (json!(1), json!("1"), false),
        (json!(null), json!(false), false),
        (json!(null), json!(0), false),
        (json!("a"), json!("A"), false),
        (json!([1, 2]), json!([2, 1]), false),
        (json!([1, 2]), json!([1, 2, 3]), false),
        (json!({"a": 1}), json!({"a": 1, "b": 2}), false),
        (json!({"a": 1}), json!([]), false),
    ] {
        assert_eq!(
            matches(&expected, &got, false, false),
            equal,
            "{expected} and {got}"
        );
    }
    let any = |e: Value, g: Value| matches(&e, &g, true, false);
    assert!(any(json!([1, 2, 2]), json!([2, 1, 2])));
    assert!(!any(json!([1, 2, 2]), json!([1, 1, 2])));
    assert!(!any(json!([1, 2]), json!([1, 2, 2])));
    assert!(any(json!([[1, 2], [3]]), json!([[3], [1, 2]])));
    assert!(
        !any(json!([[1, 2]]), json!([[2, 1]])),
        "only the outer list"
    );
    assert!(matches(&json!({}), &json!([]), false, true));
    assert!(!matches(&json!({}), &json!([]), false, false));
}

#[test]
fn results_that_are_not_data_are_errors() {
    for (language, source) in [
        (Lua, "function f() return print end"),
        (Lua, "function f() return 0/0 end"),
        (Lua, "function f() return math.huge end"),
        (Lua, "function f() return {1, nil, 3} end"),
        (Lua, "function f() return {1, a = 2} end"),
        (Lua, "function f() return {[1.5] = 2} end"),
        (Lua, "function f() local t = {} t[1] = t return t end"),
        (Lua, "function f() return '\\255' end"),
        (
            Lua,
            "function f() return string.rep(string.rep('x', 1000), 30000) end",
        ),
        (
            Lua,
            "function f() local t = {} for i = 1, 100000 do t[i] = i end return t end",
        ),
        // Shared branches: small in memory, enormous when written out.
        (
            Lua,
            "function f() local t = {1} for i = 1, 14 do t = {t, t, t} end return t end",
        ),
        (Javascript, "function f() { return () => 1 }"),
        (Javascript, "function f() { return NaN }"),
        (Javascript, "function f() { return 1n }"),
        (Javascript, "async function f() { return 4 }"),
        (Javascript, "function f() { return new Map() }"),
        (
            Javascript,
            "function f() { const a = []; a.push(a); return a }",
        ),
        (
            Javascript,
            "function f() { return 'x'.repeat(1000).repeat(30000) }",
        ),
        (Javascript, "function f() { return new Array(4e9) }"),
        (Javascript, "function f() { return '\\uD800' }"),
        (
            Javascript,
            "function f() { return { get a() { throw 1 } } }",
        ),
    ] {
        let report = run(&task(language, source, vec![case(json!([1]), json!(4))]));
        let test = &report.tests[0];
        assert_eq!(test.status, Status::Error, "{source}: {report:?}");
        assert!(
            test.error.as_ref().is_some_and(|e| !e.is_empty()),
            "{source}"
        );
    }
}

#[test]
fn errors_say_what_went_wrong() {
    // Nothing loads: said once, and no test is counted as run.
    for (language, source, expected) in [
        (Lua, "function f( return end", "expected"),
        (Lua, "x = 1", "define a global function named f"),
        (
            Lua,
            "local function f() end",
            "define a global function named f",
        ),
        (Lua, "io.open('x')", "io"),
        (Javascript, "function f( {", "invalid"),
        (
            Javascript,
            "const g = 1;",
            "define a global function named f",
        ),
        (
            Javascript,
            "const f = 3;",
            "define a global function named f",
        ),
    ] {
        let report = run(&task(language, source, double()));
        let error = report.error.clone().unwrap_or_default();
        assert!(error.contains(expected), "{source}: {error}");
        assert_eq!(statuses(&report), [Status::NotRun, Status::NotRun]);
    }
    // An error inside one call does not stop the others.
    for (language, source) in both(
        "if x == 2 then error('boom') end return x * 2",
        "if (x === 2) throw new Error('boom'); return x * 2",
    ) {
        let report = run(&task(language, &source, double()));
        assert_eq!(statuses(&report), [Status::Error, Status::Passed]);
        assert!(report.tests[0].error.as_ref().unwrap().contains("boom"));
    }
    // Arrow functions and constants work.
    let arrow = run(&task(Javascript, "const f = (x) => x * 2;", double()));
    assert!(arrow.all_passed(), "{arrow:?}");
}

#[test]
fn limits_time_per_test_and_in_total() {
    // The first test must pass within the limit, however loaded the machine.
    let limits = Limits {
        test: Duration::from_secs(2),
        total: TOTAL_TIMEOUT,
    };
    let three = vec![
        case(json!([1]), json!(1)),
        case(json!([2]), json!(2)),
        case(json!([3]), json!(3)),
    ];
    for (language, source) in [
        (Lua, "function f(x) while x == 2 do end return x end"),
        (
            Lua,
            "function f(x) if x == 2 then string.find(string.rep('a', 100000), '.-.-.-.-b$') end return x end",
        ),
        (Javascript, "function f(x) { while (x === 2); return x }"),
    ] {
        let started = Instant::now();
        let report = judge(
            program(),
            &task(language, source, three.clone()),
            limits,
            &AtomicBool::new(false),
        );
        assert_eq!(
            statuses(&report),
            [Status::Passed, Status::TimedOut, Status::NotRun],
            "{source}"
        );
        let error = report.tests[1].error.as_deref().unwrap_or_default();
        assert!(error.contains("this test"), "{source}: {error}");
        assert!(started.elapsed() < Duration::from_secs(8), "{source}");
    }
    // Each test is quick enough on its own, but not all of them together. How many fit
    // depends on the machine.
    let limits = Limits {
        test: Duration::from_secs(5),
        total: Duration::from_secs(6),
    };
    let report = judge(
        program(),
        &task(
            Javascript,
            "function f(x) { const end = Date.now() + 1000; while (Date.now() < end); return x }",
            vec![case(json!([1]), json!(1)); 8],
        ),
        limits,
        &AtomicBool::new(false),
    );
    let passed = report.passed;
    assert!((1..8).contains(&passed), "{report:?}");
    let ran = statuses(&report);
    assert!(ran[..passed].iter().all(|s| *s == Status::Passed));
    // The time ends during a test, or now and then between two.
    let stopped = &report.tests[passed];
    let why = match stopped.status {
        Status::TimedOut => &stopped.error,
        _ => &report.error,
    };
    assert!(
        why.as_deref().is_some_and(|e| e.contains("whole run")),
        "{report:?}"
    );
    assert!(ran[passed + 1..].iter().all(|s| *s == Status::NotRun));
    // A top level that never ends is stopped too.
    let limits = Limits {
        test: Duration::from_millis(300),
        total: TOTAL_TIMEOUT,
    };
    let report = judge(
        program(),
        &task(Lua, "while true do end", three),
        limits,
        &AtomicBool::new(false),
    );
    assert_eq!(report.tests[0].status, Status::TimedOut);
}

#[test]
fn memory_output_and_stop_are_limited() {
    // Large blocks made from a long piece, so the memory limit is reached with little work.
    for (language, source) in both(
        "local s = string.rep('x', 100000) local t = {} \
         while true do t[#t + 1] = string.rep(s, 80) .. #t end",
        "const s = 'x'.repeat(100000), t = []; for (;;) t.push(s.repeat(80) + t.length)",
    ) {
        let report = run(&task(language, &source, double()));
        let test = &report.tests[0];
        assert_eq!(test.status, Status::Error, "{report:?}");
        // Not the guard on the whole process, which reports a crash.
        let error = test.error.as_deref().unwrap_or_default();
        assert!(error.contains("memory"), "{report:?}");
    }
    let flood = vec![case(json!([1]), json!(1)); 4];
    for (language, source) in both(
        "for i = 1, 40 do print(string.rep('y', 1000)) end return x",
        "for (let i = 0; i < 40; i++) console.log('y'.repeat(1000)); return x",
    ) {
        let report = run(&task(language, &source, flood.clone()));
        let printed: usize = report.tests.iter().map(|t| t.output.len()).sum();
        assert!(printed <= atlas_runner::MAX_OUTPUT && report.truncated);
        assert!(report.all_passed(), "cut text does not fail a test");
    }
    let stop = AtomicBool::new(false);
    thread::scope(|scope| {
        let endless = task(Lua, "function f() while true do end end", double());
        let stop = &stop;
        let handle = scope.spawn(move || judge(program(), &endless, UNHURRIED, stop));
        thread::sleep(Duration::from_millis(300));
        let asked = Instant::now();
        stop.store(true, Ordering::Relaxed);
        let report = handle.join().unwrap();
        assert!(asked.elapsed() < Duration::from_secs(5));
        assert_eq!(report.error.as_deref(), Some("stopped"));
        assert_eq!(report.passed, 0);
    });
    // Promises left behind do not upset the runner.
    let jobs = "function f(x) { const g = () => Promise.resolve().then(g); g(); return x * 2 }";
    assert!(run(&task(Javascript, jobs, double())).all_passed());
}

#[test]
fn hidden_tests_report_no_text_the_solution_wrote() {
    let hidden = vec![Case {
        hidden: true,
        ..case(json!(["unseen"]), json!("unseen"))
    }];
    for (language, source) in [
        (Lua, "function f(x) print(x) error(x) end"),
        (Lua, "function f(x) error({x}) end"),
        (Javascript, "function f(x) { console.log(x); throw x }"),
        (Javascript, "function f(x) { throw new Error(x) }"),
        (
            Javascript,
            "function f(x) { return { get a() { throw x } } }",
        ),
        (
            Lua,
            "function f(x) for i = 1, 200 do print(string.rep(x, 200)) end end",
        ),
    ] {
        let report = run(&task(language, source, hidden.clone()));
        assert_ne!(report.tests[0].status, Status::Passed);
        let text = serde_json::to_string(&report).unwrap();
        assert!(!text.contains("unseen"), "{source}: {text}");
        assert!(!report.truncated, "{source}");
    }
}
