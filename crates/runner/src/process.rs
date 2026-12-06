//! Runs each script in a child process that can always be killed.

use std::io::{Read, Write};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::{Language, MAX_SOURCE, Outcome, run_here};

/// The argument that turns the program into a script runner.
pub const ARGUMENT: &str = "--run-script";
pub const TIMEOUT: Duration = Duration::from_secs(5);
/// The child ends itself after this, in case the app dies and cannot kill it.
const CHILD_LIMIT: Duration = Duration::from_secs(10);
const MAX_REPLY: u64 = 2 * 1024 * 1024;

#[derive(Serialize, Deserialize)]
struct Request {
    language: Language,
    source: String,
}

/// The child side: one request on standard input, one outcome on standard output.
pub fn child_main() {
    thread::spawn(|| {
        thread::sleep(CHILD_LIMIT);
        std::process::exit(2);
    });
    let mut input = String::new();
    let limit = (MAX_SOURCE * 8) as u64;
    if std::io::stdin()
        .take(limit)
        .read_to_string(&mut input)
        .is_err()
    {
        std::process::exit(1);
    }
    let Ok(request) = serde_json::from_str::<Request>(&input) else {
        std::process::exit(1);
    };
    let outcome = run_here(request.language, &request.source);
    let reply = serde_json::to_vec(&outcome).unwrap_or_default();
    let _ = std::io::stdout().write_all(&reply);
}

fn failed(why: &str) -> Outcome {
    Outcome {
        error: Some(why.into()),
        ..Outcome::default()
    }
}

/// Starts `program --run-script` and waits until it ends, `timeout` passes or `stop` is set.
pub fn run(
    program: &Path,
    language: Language,
    source: &str,
    timeout: Duration,
    stop: &AtomicBool,
) -> Outcome {
    if source.len() > MAX_SOURCE {
        return failed("the script is too long");
    }
    let request = match serde_json::to_vec(&Request {
        language,
        source: source.into(),
    }) {
        Ok(request) => request,
        Err(e) => return failed(&e.to_string()),
    };
    let mut command = Command::new(program);
    command
        .arg(ARGUMENT)
        .env_clear()
        .current_dir(std::env::temp_dir())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    // Windows programs need this one to start.
    if let Some(root) = std::env::var_os("SystemRoot") {
        command.env("SystemRoot", root);
    }
    match command.spawn() {
        Ok(child) => supervise(child, request, timeout, stop),
        Err(e) => failed(&format!("could not start the script runner: {e}")),
    }
}

fn supervise(mut child: Child, request: Vec<u8>, timeout: Duration, stop: &AtomicBool) -> Outcome {
    // Both pipes are served from threads, so a full pipe cannot stall the clock.
    let mut input = child.stdin.take();
    let writer = thread::spawn(move || {
        if let Some(input) = input.as_mut() {
            let _ = input.write_all(&request);
        }
    });
    let output = child.stdout.take();
    let reader = thread::spawn(move || {
        let mut reply = Vec::new();
        if let Some(output) = output {
            let _ = output.take(MAX_REPLY).read_to_end(&mut reply);
        }
        reply
    });

    let started = Instant::now();
    let ended = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Ok(status.success()),
            Ok(None) if stop.load(Ordering::Relaxed) => break Err("stopped"),
            Ok(None) if started.elapsed() >= timeout => break Err("took too long and was stopped"),
            Ok(None) => thread::sleep(Duration::from_millis(10)),
            Err(_) => break Err("the script runner was lost"),
        }
    };
    if ended.is_err() {
        let _ = child.kill();
    }
    let _ = child.wait();
    let _ = writer.join();
    let reply = reader.join().unwrap_or_default();
    match ended {
        Err(why) => failed(why),
        Ok(true) => serde_json::from_slice(&reply)
            .unwrap_or_else(|_| failed("the script runner gave no result")),
        Ok(false) => failed("the script crashed or used too many resources"),
    }
}
