//! Checks a solution against test cases.
//!
//! The child process receives the source, the function name and the arguments of each
//! test. Expected values never leave this process: results are compared here.

use std::io::{BufRead, BufReader, Read, Write};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::process::{self, Request};
use crate::{Language, MAX_OUTPUT, MAX_SOURCE, Shared, evaluate, floor, on_roomy_stack};

/// Wall time for one test, including setting up its interpreter.
pub const TEST_TIMEOUT: Duration = Duration::from_secs(2);
/// Wall time for the whole run.
pub const TOTAL_TIMEOUT: Duration = Duration::from_secs(10);
/// How far apart two decimal numbers may be, relative to the expected one.
const TOLERANCE: f64 = 1e-9;
const MAX_REPLY: u64 = 8 * 1024 * 1024;
/// All a hidden case says about an error: the solution writes the message, and could
/// put the test's input in it.
const HIDDEN_ERROR: &str = "the solution raised an error or returned an invalid value";

#[derive(Debug, Clone)]
pub struct Case {
    pub args: Vec<Value>,
    pub expected: Value,
    /// Only pass or fail, time and a generic error are reported for hidden cases.
    pub hidden: bool,
}

#[derive(Debug, Clone)]
pub struct Task {
    pub language: Language,
    pub source: String,
    pub function: String,
    pub cases: Vec<Case>,
    /// The order of the outermost list does not matter.
    pub any_order: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct Limits {
    pub test: Duration,
    pub total: Duration,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            test: TEST_TIMEOUT,
            total: TOTAL_TIMEOUT,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Passed,
    Failed,
    Error,
    TimedOut,
    NotRun,
}

#[derive(Debug, Serialize)]
pub struct TestReport {
    pub status: Status,
    pub hidden: bool,
    /// Time inside the solution's function.
    pub ms: Option<f64>,
    /// Arguments, expected and returned values as JSON text. Never set for hidden cases.
    pub args: Option<Vec<String>>,
    pub expected: Option<String>,
    pub got: Option<String>,
    /// Printed text. Empty for hidden cases.
    pub output: String,
    /// For hidden cases, never text the solution wrote.
    pub error: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct Report {
    pub tests: Vec<TestReport>,
    pub passed: usize,
    /// The sum of the times of the tests that finished.
    pub total_ms: f64,
    /// Why no or not every test ran: the code did not load, or it was stopped.
    pub error: Option<String>,
    /// Some printed text of a visible case was dropped.
    pub truncated: bool,
}

impl Report {
    pub fn all_passed(&self) -> bool {
        !self.tests.is_empty() && self.passed == self.tests.len()
    }
}

/// What the child needs: no expected values.
#[derive(Serialize, Deserialize)]
pub(crate) struct Job {
    function: String,
    args: Vec<Vec<Value>>,
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "snake_case")]
enum Event {
    Start {
        test: usize,
    },
    Done {
        test: usize,
        ms: f64,
        got: Option<String>,
        error: Option<String>,
        output: String,
        truncated: bool,
    },
    /// The source did not load.
    Broken {
        test: usize,
        error: String,
        output: String,
    },
    End,
}

/// The child side: one line per event on standard output, which scripts cannot reach.
pub(crate) fn child(language: Language, source: &str, job: &Job) {
    let send = |event: &Event| {
        let mut out = std::io::stdout().lock();
        if let Ok(line) = serde_json::to_string(event) {
            let _ = writeln!(out, "{line}").and_then(|()| out.flush());
        }
    };
    on_roomy_stack(|| {
        let mut room = MAX_OUTPUT;
        for (test, args) in job.args.iter().enumerate() {
            send(&Event::Start { test });
            let sink = Shared::default();
            let call = evaluate::call(language, source, &job.function, args, &sink);
            let (mut output, mut truncated) = {
                let sink = sink.borrow();
                (sink.text.clone(), sink.truncated)
            };
            // All tests share one allowance of printed text.
            if output.len() > room {
                output.truncate(floor(&output, room));
                truncated = true;
            }
            room -= output.len();
            match call {
                Ok(call) => {
                    let (got, error) = match call.result {
                        Ok(got) => (Some(got), None),
                        Err(error) => (None, Some(error)),
                    };
                    send(&Event::Done {
                        test,
                        ms: call.ms,
                        got,
                        error,
                        output,
                        truncated,
                    });
                }
                Err(error) => {
                    send(&Event::Broken {
                        test,
                        error,
                        output,
                    });
                    return;
                }
            }
        }
        send(&Event::End);
    });
}

fn request(task: &Task) -> serde_json::Result<Vec<u8>> {
    serde_json::to_vec(&Request {
        language: task.language,
        source: task.source.clone(),
        job: Some(Job {
            function: task.function.clone(),
            args: task.cases.iter().map(|c| c.args.clone()).collect(),
        }),
    })
}

/// Runs the tests in a child process, which is killed if a limit passes or `stop` is set.
pub fn judge(program: &Path, task: &Task, limits: Limits, stop: &AtomicBool) -> Report {
    let mut report = Report {
        tests: task.cases.iter().map(blank).collect(),
        passed: 0,
        total_ms: 0.0,
        error: None,
        truncated: false,
    };
    if task.source.len() > MAX_SOURCE {
        report.error = Some("the script is too long".into());
        return report;
    }
    let child = request(task)
        .map_err(|e| e.to_string())
        .and_then(|request| Ok((process::spawn(program)?, request)));
    let (mut child, request) = match child {
        Ok(started) => started,
        Err(error) => {
            report.error = Some(error);
            return report;
        }
    };
    let writer = process::send(&mut child, request);
    let (lines, events) = mpsc::channel();
    let output = child.stdout.take();
    let reader = thread::spawn(move || {
        let Some(output) = output else { return };
        for line in BufReader::new(output.take(MAX_REPLY)).lines() {
            let Ok(line) = line else { return };
            if lines.send(line).is_err() {
                return;
            }
        }
    });

    let started = Instant::now();
    // The test now running, and since when.
    let mut running: Option<(usize, Instant)> = None;
    loop {
        if stop.load(Ordering::Relaxed) {
            report.error = Some("stopped".into());
            break;
        }
        let over_total = started.elapsed() >= limits.total;
        if over_total || running.is_some_and(|(_, since)| since.elapsed() >= limits.test) {
            let (what, limit) = if over_total {
                ("the whole run", limits.total)
            } else {
                ("this test", limits.test)
            };
            let message = format!("{what} took longer than {} s", limit.as_secs_f64());
            match running {
                Some((test, _)) => {
                    report.tests[test].status = Status::TimedOut;
                    report.tests[test].error = Some(message);
                }
                None => report.error = Some(message),
            }
            break;
        }
        let line = match events.recv_timeout(Duration::from_millis(10)) {
            Ok(line) => line,
            Err(RecvTimeoutError::Timeout) => continue,
            Err(RecvTimeoutError::Disconnected) => {
                crashed(&mut report, running);
                break;
            }
        };
        match serde_json::from_str(&line) {
            Ok(Event::Start { test }) if test < task.cases.len() => {
                running = Some((test, Instant::now()));
            }
            Ok(Event::Done {
                test,
                ms,
                got,
                error,
                output,
                truncated,
            }) if test < task.cases.len() => {
                running = None;
                report.truncated |= truncated && !task.cases[test].hidden;
                report.total_ms += ms;
                settle(&mut report.tests[test], task, test, ms, got, error, output);
            }
            Ok(Event::Broken {
                test,
                error,
                output,
            }) if test < task.cases.len() => {
                // Nothing loads, so say it once. Later on it is that test's own failure.
                if test == 0 {
                    report.error = Some(error);
                } else {
                    report.tests[test].status = Status::Error;
                    report.tests[test].error = Some(if task.cases[test].hidden {
                        HIDDEN_ERROR.into()
                    } else {
                        error
                    });
                }
                if !task.cases[test].hidden {
                    report.tests[test].output = output;
                }
                break;
            }
            Ok(Event::End) => break,
            _ => {
                crashed(&mut report, running);
                break;
            }
        }
    }
    let _ = child.kill();
    let _ = child.wait();
    let _ = writer.join();
    drop(events);
    let _ = reader.join();
    report.passed = report
        .tests
        .iter()
        .filter(|t| t.status == Status::Passed)
        .count();
    report
}

fn blank(case: &Case) -> TestReport {
    let shown = !case.hidden;
    TestReport {
        status: Status::NotRun,
        hidden: case.hidden,
        ms: None,
        args: shown.then(|| case.args.iter().map(Value::to_string).collect()),
        expected: shown.then(|| case.expected.to_string()),
        got: None,
        output: String::new(),
        error: None,
    }
}

fn crashed(report: &mut Report, running: Option<(usize, Instant)>) {
    let message = "the script crashed or used too many resources".to_string();
    match running {
        Some((test, _)) => {
            report.tests[test].status = Status::Error;
            report.tests[test].error = Some(message);
        }
        None => report.error = Some(message),
    }
}

fn settle(
    result: &mut TestReport,
    task: &Task,
    test: usize,
    ms: f64,
    got: Option<String>,
    error: Option<String>,
    output: String,
) {
    let case = &task.cases[test];
    result.ms = Some(ms);
    result.error = error;
    if let Some(got) = &got {
        match serde_json::from_str::<Value>(got) {
            Ok(value) => {
                let lua = task.language == Language::Lua;
                result.status = if matches(&case.expected, &value, task.any_order, lua) {
                    Status::Passed
                } else {
                    Status::Failed
                };
            }
            Err(_) => result.error = Some("the returned text is not valid".into()),
        }
    }
    if result.error.is_some() {
        result.status = Status::Error;
    }
    if case.hidden {
        result.error = result.error.take().map(|_| HIDDEN_ERROR.into());
    } else {
        result.got = got;
        result.output = output;
    }
}

/// Whether a returned value is the expected one. `lua` allows an empty table to stand
/// for an empty object, which Lua cannot tell from an empty list.
pub fn matches(expected: &Value, got: &Value, any_order: bool, lua: bool) -> bool {
    match (expected, got) {
        (Value::Array(wanted), Value::Array(found)) if any_order => {
            if wanted.len() != found.len() {
                return false;
            }
            let mut used = vec![false; found.len()];
            wanted.iter().all(|w| {
                let free = (0..found.len()).find(|&i| !used[i] && same(w, &found[i], lua));
                free.map(|i| used[i] = true).is_some()
            })
        }
        _ => same(expected, got, lua),
    }
}

fn same(expected: &Value, got: &Value, lua: bool) -> bool {
    match (expected, got) {
        (Value::Number(e), Value::Number(g)) => {
            let whole = |n: &serde_json::Number| {
                n.as_i64()
                    .map(i128::from)
                    .or_else(|| n.as_u64().map(i128::from))
            };
            let (Some(a), Some(b)) = (e.as_f64(), g.as_f64()) else {
                return false;
            };
            match (whole(e), whole(g)) {
                (Some(e), Some(g)) => e == g,
                // Written as a whole number: exactly that value, even if returned as 2.0.
                (Some(_), None) => a == b,
                (None, _) => (a - b).abs() <= TOLERANCE * a.abs().max(1.0),
            }
        }
        (Value::Array(e), Value::Array(g)) => {
            e.len() == g.len() && e.iter().zip(g).all(|(e, g)| same(e, g, lua))
        }
        (Value::Object(e), Value::Object(g)) => {
            e.len() == g.len()
                && e.iter()
                    .all(|(name, e)| g.get(name).is_some_and(|g| same(e, g, lua)))
        }
        (Value::Object(e), Value::Array(g)) => lua && e.is_empty() && g.is_empty(),
        _ => expected == got,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_child_is_never_told_the_expected_values() {
        let task = Task {
            language: Language::Lua,
            source: "function f(x) return x end".into(),
            function: "f".into(),
            cases: vec![Case {
                args: vec![json!(1)],
                expected: json!("only-the-app-knows"),
                hidden: true,
            }],
            any_order: false,
        };
        let sent = String::from_utf8(request(&task).unwrap()).unwrap();
        assert!(!sent.contains("only-the-app-knows") && !sent.contains("expected"));
    }
}
