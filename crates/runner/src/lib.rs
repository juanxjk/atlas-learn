//! Runs short user scripts with no file, system or network functions.
//!
//! This limits what a script can ask for. It is not an operating-system sandbox.

// Not for tests: shipped code handles an error or says why it cannot happen, and every `unsafe` says why it is safe.
#![cfg_attr(
    not(test),
    warn(clippy::unwrap_used, clippy::undocumented_unsafe_blocks)
)]

mod evaluate;
mod js;
pub mod judge;
mod lua;
pub mod process;

use std::cell::RefCell;
use std::rc::Rc;

use serde::{Deserialize, Serialize};

pub const MAX_SOURCE: usize = 100 * 1024;
pub const MAX_OUTPUT: usize = 100 * 1024;
pub const MAX_MEMORY: usize = 64 * 1024 * 1024;
const MAX_ERROR: usize = 4 * 1024;
const STACK: usize = 16 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    Lua,
    Javascript,
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Outcome {
    pub output: String,
    pub error: Option<String>,
    /// The output passed its limit and was cut.
    pub truncated: bool,
}

/// Collects printed text up to the limit.
#[derive(Default)]
pub(crate) struct Sink {
    text: String,
    truncated: bool,
}

pub(crate) type Shared = Rc<RefCell<Sink>>;

/// Joins one printed line, never holding much more than there is room for.
pub(crate) struct Line {
    text: String,
    room: usize,
    separator: char,
}

impl Line {
    pub(crate) fn full(&self) -> bool {
        self.text.len() > self.room
    }

    pub(crate) fn add(&mut self, part: &[u8]) {
        if self.full() {
            return;
        }
        if !self.text.is_empty() {
            self.text.push(self.separator);
        }
        // One byte past the room is enough for the sink to see it was cut.
        let take = part
            .len()
            .min((self.room + 1).saturating_sub(self.text.len()));
        self.text.push_str(&String::from_utf8_lossy(&part[..take]));
    }

    pub(crate) fn text(&self) -> &str {
        &self.text
    }
}

impl Sink {
    /// A new line, or nothing once the limit was reached.
    pub(crate) fn start(&self, separator: char) -> Option<Line> {
        (!self.truncated).then(|| Line {
            text: String::new(),
            room: MAX_OUTPUT - self.text.len(),
            separator,
        })
    }

    /// Adds a line. Returns false once the limit is reached.
    pub(crate) fn line(&mut self, line: &str) -> bool {
        if !self.truncated {
            let room = MAX_OUTPUT - self.text.len();
            if line.len() < room {
                self.text.push_str(line);
                self.text.push('\n');
            } else {
                self.text.push_str(&line[..floor(line, room)]);
                self.truncated = true;
            }
        }
        !self.truncated
    }
}

fn floor(text: &str, mut at: usize) -> usize {
    at = at.min(text.len());
    while !text.is_char_boundary(at) {
        at -= 1;
    }
    at
}

/// Runs a script in this process. Memory and output are limited here, time is not:
/// use [`process::run`] for anything the user can type.
pub fn run_here(language: Language, source: &str) -> Outcome {
    on_roomy_stack(|| interpret(language, source)).unwrap_or_else(|| Outcome {
        error: Some("the script runner failed".into()),
        ..Outcome::default()
    })
}

/// Runs on a thread with a roomy stack of its own, so deep recursion raises the
/// interpreter's error on every system and from every caller, instead of overflowing
/// the real stack.
pub(crate) fn on_roomy_stack<T: Send>(work: impl FnOnce() -> T + Send) -> Option<T> {
    std::thread::scope(|scope| {
        std::thread::Builder::new()
            .stack_size(STACK)
            .spawn_scoped(scope, work)
            .ok()
            .and_then(|thread| thread.join().ok())
    })
}

/// Cuts an error message to its limit.
pub(crate) fn shorten(mut message: String) -> String {
    message.truncate(floor(&message, MAX_ERROR));
    message
}

fn interpret(language: Language, source: &str) -> Outcome {
    if source.len() > MAX_SOURCE {
        return Outcome {
            error: Some("the script is too long".into()),
            ..Outcome::default()
        };
    }
    let sink = Shared::default();
    let error = match language {
        Language::Lua => lua::run(source, &sink),
        Language::Javascript => js::run(source, &sink),
    }
    .err()
    .map(shorten);
    let sink = sink.borrow();
    Outcome {
        output: sink.text.clone(),
        error,
        truncated: sink.truncated,
    }
}
