//! Runs each script in a child process that can always be killed.

use std::io::{BufRead, Read, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::judge::{self, Job};
use crate::{Language, MAX_SOURCE, Outcome, run_here};

/// The argument that turns the program into a script runner.
pub const ARGUMENT: &str = "--run-script";
pub const TIMEOUT: Duration = Duration::from_secs(5);
/// The child ends itself after this, whatever happens to the app.
const CHILD_LIMIT: Duration = Duration::from_secs(6);
/// The child ends itself above this much memory for the whole process (Unix only).
#[cfg(unix)]
const CHILD_MEMORY: u64 = 256 * 1024 * 1024;
const MAX_REPLY: u64 = 2 * 1024 * 1024;
/// Source and test arguments, with room for JSON escapes.
const MAX_REQUEST: usize = MAX_SOURCE * 8 + 1024 * 1024;

#[derive(Serialize, Deserialize)]
pub(crate) struct Request {
    pub(crate) language: Language,
    pub(crate) source: String,
    /// Present when the source is a solution to check, not a script to run.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) job: Option<Job>,
}

/// The child side: a length line and a request on standard input, one outcome on output.
pub fn child_main() {
    let limit = Arc::new(AtomicU64::new(CHILD_LIMIT.as_millis() as u64));
    let watched = limit.clone();
    thread::spawn(move || watch_limits(&watched));
    let Some(request) = read_request() else {
        std::process::exit(1);
    };
    // The app keeps the pipe open while it waits. If it closes, the app is gone.
    thread::spawn(|| {
        let mut rest = [0; 64];
        while matches!(std::io::stdin().read(&mut rest), Ok(n) if n > 0) {}
        std::process::exit(2);
    });
    match request.job {
        Some(job) => {
            let longest = judge::TOTAL_TIMEOUT + Duration::from_secs(1);
            limit.store(longest.as_millis() as u64, Ordering::Relaxed);
            judge::child(request.language, &request.source, &job);
        }
        None => {
            let outcome = run_here(request.language, &request.source);
            let reply = serde_json::to_vec(&outcome).unwrap_or_default();
            let _ = std::io::stdout().write_all(&reply);
            let _ = std::io::stdout().flush();
        }
    }
    std::process::exit(0);
}

fn read_request() -> Option<Request> {
    let mut input = std::io::stdin().lock();
    let mut length = String::new();
    input.read_line(&mut length).ok()?;
    let length: usize = length.trim().parse().ok()?;
    if length > MAX_REQUEST {
        return None;
    }
    let mut body = vec![0; length];
    input.read_exact(&mut body).ok()?;
    serde_json::from_slice(&body).ok()
}

fn watch_limits(limit: &AtomicU64) {
    let started = Instant::now();
    while started.elapsed() < Duration::from_millis(limit.load(Ordering::Relaxed)) {
        #[cfg(unix)]
        if peak_memory() > CHILD_MEMORY {
            std::process::exit(3);
        }
        thread::sleep(Duration::from_millis(10));
    }
    std::process::exit(2);
}

#[cfg(unix)]
fn peak_memory() -> u64 {
    // SAFETY: getrusage only writes into the zeroed struct it is given.
    let usage = unsafe {
        let mut usage: libc::rusage = std::mem::zeroed();
        if libc::getrusage(libc::RUSAGE_SELF, &mut usage) != 0 {
            return 0;
        }
        usage
    };
    // Bytes on macOS, kilobytes elsewhere.
    let unit = if cfg!(target_os = "macos") { 1 } else { 1024 };
    usage.ru_maxrss as u64 * unit
}

/// Keeps every file and socket the app has open out of the child.
#[cfg(unix)]
fn close_on_exec(command: &mut Command) {
    use std::os::unix::process::CommandExt;
    // SAFETY: only fcntl runs between fork and exec, which is async-signal-safe.
    unsafe {
        command.pre_exec(|| {
            for fd in 3..4096 {
                libc::fcntl(fd, libc::F_SETFD, libc::FD_CLOEXEC);
            }
            Ok(())
        });
    }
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
        job: None,
    }) {
        Ok(request) => request,
        Err(e) => return failed(&e.to_string()),
    };
    match spawn(program) {
        Ok(child) => supervise(child, request, timeout, stop),
        Err(e) => failed(&e),
    }
}

/// Starts the child with nothing of ours: no environment, no open files.
pub(crate) fn spawn(program: &Path) -> Result<Child, String> {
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
    #[cfg(unix)]
    close_on_exec(&mut command);
    command
        .spawn()
        .map_err(|e| format!("could not start the script runner: {e}"))
}

/// Sends the request from a thread, so a full pipe cannot stall the clock.
pub(crate) fn send(child: &mut Child, request: Vec<u8>) -> thread::JoinHandle<Option<ChildStdin>> {
    let mut input = child.stdin.take();
    thread::spawn(move || {
        if let Some(input) = input.as_mut() {
            let _ = writeln!(input, "{}", request.len()).and_then(|()| input.write_all(&request));
        }
        // Returned, not dropped: closing it tells the child the app has gone.
        input
    })
}

fn supervise(mut child: Child, request: Vec<u8>, timeout: Duration, stop: &AtomicBool) -> Outcome {
    // Both pipes are served from threads, so a full pipe cannot stall the clock.
    let writer = send(&mut child, request);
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
