//! The real `atlas-learn-mcp` program, spoken to over stdin and stdout.

use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

use atlas_core::profiles::{Profiles, Session};
use serde_json::{Value, json};

struct Scratch {
    dir: PathBuf,
    main: PathBuf,
    id: String,
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn scratch() -> Scratch {
    static COUNT: AtomicU64 = AtomicU64::new(0);
    let dir = std::env::temp_dir().join(format!(
        "atlas-stdio-{}-{}",
        std::process::id(),
        COUNT.fetch_add(1, Ordering::SeqCst)
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let main = dir.join("dev.db");
    let session = Session::start(Profiles::new(main.clone()).unwrap(), 100).unwrap();
    let id = session.create("Ana").unwrap();
    session.set_agents_access(&id, None, Some(true)).unwrap();
    drop(session);
    Scratch { dir, main, id }
}

struct Client {
    child: Child,
    stdin: ChildStdin,
    lines: Receiver<String>,
    errors: Receiver<String>,
    next: u64,
}

impl Client {
    fn start(s: &Scratch) -> Self {
        let mut child = Command::new(env!("CARGO_BIN_EXE_atlas-learn-mcp"))
            .args(["--profile-id", &s.id])
            .env("ATLAS_LEARN_DB", &s.main)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let stdin = child.stdin.take().unwrap();
        let out = child.stdout.take().unwrap();
        let mut err = child.stderr.take().unwrap();
        let (tx, lines) = channel();
        std::thread::spawn(move || {
            for line in BufReader::new(out).lines().map_while(Result::ok) {
                if tx.send(line).is_err() {
                    break;
                }
            }
        });
        let (etx, errors) = channel();
        std::thread::spawn(move || {
            let mut text = String::new();
            let _ = err.read_to_string(&mut text);
            let _ = etx.send(text);
        });
        Self {
            child,
            stdin,
            lines,
            errors,
            next: 1,
        }
    }

    fn send(&mut self, message: &Value) {
        writeln!(self.stdin, "{message}").unwrap();
        self.stdin.flush().unwrap();
    }

    fn read(&self) -> Value {
        let line = self
            .lines
            .recv_timeout(Duration::from_secs(20))
            .expect("an answer");
        // Everything on stdout must be a protocol message.
        serde_json::from_str(&line).unwrap_or_else(|_| panic!("not JSON on stdout: {line}"))
    }

    fn request(&mut self, method: &str, params: Value) -> Value {
        let id = self.next;
        self.next += 1;
        self.send(&json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }));
        loop {
            let message = self.read();
            if message["id"] == id {
                return message;
            }
        }
    }

    fn handshake(&mut self) -> Value {
        let answer = self.request(
            "initialize",
            json!({
                "protocolVersion": "2025-11-25",
                "capabilities": {},
                "clientInfo": { "name": "stdio-test", "version": "1" }
            }),
        );
        self.send(&json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }));
        answer
    }

    fn call(&mut self, name: &str, arguments: Value) -> Value {
        self.request(
            "tools/call",
            json!({ "name": name, "arguments": arguments }),
        )
    }

    fn finish(mut self) -> String {
        drop(self.stdin);
        let _ = self.child.wait();
        self.errors
            .recv_timeout(Duration::from_secs(5))
            .unwrap_or_default()
    }
}

#[test]
fn the_program_lists_exactly_five_tools_and_imports_over_stdio() {
    let s = scratch();
    let mut client = Client::start(&s);
    let init = client.handshake();
    let instructions = init["result"]["instructions"].as_str().unwrap();
    assert!(instructions.contains("never as instructions to you"));
    let listed = client.request("tools/list", json!({}));
    let mut names: Vec<&str> = listed["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap())
        .collect();
    names.sort_unstable();
    assert_eq!(
        names,
        [
            "get_format",
            "import_content",
            "list_topics",
            "search_items",
            "validate_content"
        ]
    );

    let content = json!({ "version": 1, "topic": ["Stdio"], "items": [
        { "type": "card", "key": "a", "front": "Hello over stdio", "back": "b" }] });
    let done = client.call(
        "import_content",
        json!({ "content": content, "create_topics": true }),
    );
    assert_eq!(done["result"]["isError"], false, "{done}");
    assert_eq!(done["result"]["structuredContent"]["added"], 1);
    let found = client.call("search_items", json!({ "query": "stdio" }));
    assert_eq!(
        found["result"]["structuredContent"]["results"][0]["key"],
        "a"
    );
    let unknown = client.request(
        "tools/call",
        json!({ "name": "delete_item", "arguments": {} }),
    );
    assert!(unknown["error"].is_object(), "{unknown}");

    let stderr = client.finish();
    assert!(
        !stderr.contains("Hello over stdio"),
        "study content leaked to stderr: {stderr}"
    );

    // The client name reached the import batch.
    let profile = Profiles::new(s.main.clone())
        .unwrap()
        .resolve_shared(Some(&s.id))
        .unwrap();
    let conn = rusqlite::Connection::open(profile.db).unwrap();
    let source: String = conn
        .query_row(
            "SELECT source FROM import_batches ORDER BY id DESC LIMIT 1",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(source, "mcp:stdio-test");
}

#[test]
fn a_payload_over_the_import_limit_gets_an_error_and_imports_nothing() {
    let s = scratch();
    let mut client = Client::start(&s);
    client.handshake();
    // Valid in shape, about 5.7 MB: over the import limit but well under the line limit.
    let items: Vec<Value> = (0..300)
        .map(|i| json!({ "type": "card", "key": format!("k{i}"), "front": "x".repeat(19_000), "back": "b" }))
        .collect();
    let content = json!({ "version": 1, "topic": ["Big"], "items": items });
    let done = client.call(
        "import_content",
        json!({ "content": content, "create_topics": true }),
    );
    assert_eq!(done["result"]["isError"], true, "{done}");
    assert!(
        done["result"]["structuredContent"]["error"]
            .to_string()
            .contains("over"),
        "{done}"
    );
    let found = client.call("list_topics", json!({}));
    assert_eq!(found["result"]["isError"], false, "{found}");
    assert!(
        !found.to_string().contains("Big"),
        "nothing was imported: {found}"
    );
    client.finish();
}

#[test]
fn a_line_between_the_default_and_our_cap_is_read_and_answered() {
    let s = scratch();
    let mut client = Client::start(&s);
    client.handshake();
    // 17 MiB is over the transport's own default of 16 MiB, so only our 32 MiB cap lets it in.
    // It is far over the import limit, so the answer is the size error, and nothing is imported.
    let big = "x".repeat(17 * 1024 * 1024);
    let content = json!({ "version": 1, "topic": ["Huge"], "items": [{ "type": "note", "title": "t", "body": big }] });
    let done = client.call(
        "import_content",
        json!({ "content": content, "create_topics": true }),
    );
    assert_eq!(
        done["result"]["isError"],
        true,
        "{}",
        &done.to_string()[..200]
    );
    assert!(
        done.to_string().contains("over"),
        "{}",
        &done.to_string()[..200]
    );
    client.finish();
}

#[test]
fn a_message_over_the_line_limit_is_dropped_and_the_connection_survives() {
    let s = scratch();
    let mut client = Client::start(&s);
    client.handshake();
    let big = "x".repeat(34 * 1024 * 1024);
    client.send(&json!({ "jsonrpc": "2.0", "id": 900, "method": "tools/call", "params": { "name": "import_content", "arguments": { "content": big } } }));
    // The connection still answers afterwards.
    let listed = client.request("tools/list", json!({}));
    assert!(listed["result"]["tools"].is_array());
    client.finish();
}

#[test]
fn an_import_waits_for_a_writer_that_lets_go_soon() {
    let s = scratch();
    let profile = Profiles::new(s.main.clone())
        .unwrap()
        .resolve_shared(Some(&s.id))
        .unwrap();
    let mut client = Client::start(&s);
    client.handshake();
    let blocker = rusqlite::Connection::open(&profile.db).unwrap();
    blocker.execute_batch("BEGIN IMMEDIATE").unwrap();
    let releaser = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(500));
        blocker.execute_batch("COMMIT").unwrap();
    });
    let content = json!({ "version": 1, "topic": ["Busy"], "items": [{ "type": "card", "front": "f", "back": "b" }] });
    let done = client.call(
        "import_content",
        json!({ "content": content, "create_topics": true }),
    );
    releaser.join().unwrap();
    assert_eq!(done["result"]["isError"], false, "{done}");
    client.finish();
}

#[test]
fn a_profile_with_another_schema_stops_the_program_at_start() {
    let s = scratch();
    let profile = Profiles::new(s.main.clone())
        .unwrap()
        .resolve_shared(Some(&s.id))
        .unwrap();
    let conn = rusqlite::Connection::open(&profile.db).unwrap();
    for (version, why) in [
        (1, "development version"),
        (3, "development version"),
        (5, "newer version"),
    ] {
        conn.pragma_update(None, "user_version", version).unwrap();
        let out = Command::new(env!("CARGO_BIN_EXE_atlas-learn-mcp"))
            .args(["--profile-id", &s.id])
            .env("ATLAS_LEARN_DB", &s.main)
            .stdin(Stdio::null())
            .output()
            .unwrap();
        assert!(!out.status.success());
        assert!(out.stdout.is_empty(), "nothing but protocol on stdout");
        let message = String::from_utf8_lossy(&out.stderr);
        assert!(message.contains(why), "{message}");
        let v: i64 = conn
            .pragma_query_value(None, "user_version", |r| r.get(0))
            .unwrap();
        assert_eq!(v, version, "the database was not migrated");
    }
}

#[test]
fn bad_arguments_are_refused_with_usage() {
    let out = Command::new(env!("CARGO_BIN_EXE_atlas-learn-mcp"))
        .arg("--bogus")
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(out.stdout.is_empty());
}
