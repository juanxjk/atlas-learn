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
            "const f = () => Promise.resolve().then(f); f()",
        ),
    ] {
        let started = Instant::now();
        let error = run(language, source, 500).error.unwrap_or_default();
        assert!(error.contains("too long"), "{source}: {error}");
        assert!(started.elapsed() < Duration::from_secs(3), "{source}");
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
