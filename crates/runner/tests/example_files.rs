//! Every example the app ships in its editor picker really runs, and prints what its
//! sidecar `.out` file says. The files live with the interface; the picker loads them as text.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use atlas_runner::{Language, MAX_OUTPUT, MAX_SOURCE, process};

const LUA: &[&str] = &[
    "values-types",
    "numbers-math-bitwise",
    "strings-patterns",
    "tables",
    "functions-varargs",
    "control-flow-goto",
    "metatables",
    "objects-inheritance",
    "coroutines",
    "errors-pcall",
    "close-const",
    "utf8-text",
];

const JAVASCRIPT: &[&str] = &[
    "variables-types",
    "strings-templates",
    "functions-closures",
    "destructuring-operators",
    "control-flow-labels",
    "classes",
    "iterators-generators",
    "async-promises",
    "collections",
    "arrays-objects",
    "symbols-proxy-reflect",
    "bigint-typed-arrays",
    "regex",
    "json-date",
    "errors",
];

/// Names the sandbox does not have, or that would make the output change between runs.
const LUA_FORBIDDEN: &[&str] = &[
    "io.",
    "os.",
    "require",
    "load(",
    "loadstring",
    "dofile",
    "debug.",
    "collectgarbage",
];
const JS_FORBIDDEN: &[&str] = &[
    "import ",
    "require(",
    "setTimeout",
    "setInterval",
    "fetch(",
    "Date.now",
    "new Date()",
    "Math.random",
    "performance.",
    "process.",
];

fn root() -> PathBuf {
    let root =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../apps/desktop/src/lib/code/examples");
    assert!(
        root.is_dir(),
        "example folder not found: {}",
        root.display()
    );
    root
}

/// The file names (without extension) of one language folder with the given extension.
fn ids(folder: &Path, extension: &str) -> BTreeSet<String> {
    fs::read_dir(folder)
        .unwrap_or_else(|e| panic!("cannot read {}: {e}", folder.display()))
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|e| e == extension))
        .map(|path| path.file_stem().unwrap().to_string_lossy().into_owned())
        .collect()
}

fn check_language(
    folder: &str,
    extension: &str,
    language: Language,
    required: &[&str],
    forbidden: &[&str],
) {
    let dir = root().join(folder);
    let found = ids(&dir, extension);
    for id in required {
        assert!(
            found.contains(*id),
            "missing example {folder}/{id}.{extension}"
        );
    }
    // Only .out sidecars may sit next to the sources.
    let outs = ids(&dir, "out");
    assert_eq!(
        found, outs,
        "{folder}: every example needs exactly one .out file"
    );

    for id in &found {
        let name = format!("{folder}/{id}.{extension}");
        let source = fs::read_to_string(dir.join(format!("{id}.{extension}"))).unwrap();
        let expected = fs::read_to_string(dir.join(format!("{id}.out"))).unwrap();
        assert!(
            source.len() <= MAX_SOURCE,
            "{name} is over the source limit"
        );
        assert!(source.len() < 100_000, "{name} is over 100,000 bytes");
        for word in forbidden {
            assert!(
                !source.contains(word) || (*word == "os." && !has_os_call(&source)),
                "{name} uses `{word}`, which the sandbox lacks or which changes between runs"
            );
        }
        let outcome = process::run(
            Path::new(env!("CARGO_BIN_EXE_atlas-runner")),
            language,
            &source,
            Duration::from_secs(20),
            &AtomicBool::new(false),
        );
        assert_eq!(outcome.error, None, "{name} failed");
        assert!(
            !outcome.truncated && outcome.output.len() < MAX_OUTPUT,
            "{name} prints too much"
        );
        assert_eq!(
            outcome.output, expected,
            "{name} printed something else than {id}.out"
        );
        assert!(!expected.is_empty(), "{name} prints nothing");
    }
}

/// `os.` as a library call, not the end of a word such as `pos.`.
fn has_os_call(source: &str) -> bool {
    source.match_indices("os.").any(|(at, _)| {
        !source[..at]
            .chars()
            .next_back()
            .is_some_and(|c| c.is_alphanumeric() || c == '_')
    })
}

#[test]
fn lua_examples_run_and_match_their_output() {
    check_language("lua", "lua", Language::Lua, LUA, LUA_FORBIDDEN);
}

#[test]
fn javascript_examples_run_and_match_their_output() {
    check_language(
        "javascript",
        "js",
        Language::Javascript,
        JAVASCRIPT,
        JS_FORBIDDEN,
    );
}

#[test]
fn only_the_two_language_folders_exist() {
    let folders: BTreeSet<String> = fs::read_dir(root())
        .unwrap()
        .map(|e| e.unwrap())
        .filter(|e| e.path().is_dir())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(
        folders,
        BTreeSet::from(["javascript".to_string(), "lua".to_string()])
    );
}
