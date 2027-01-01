use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::hash::{BuildHasher, BuildHasherDefault, DefaultHasher};
use std::rc::Rc;

use rquickjs::allocator::{Allocator, RustAllocator};
use rquickjs::{
    CatchResultExt, CaughtError, Context, Ctx, Exception, Function, Persistent, Runtime, Value, qjs,
};

use crate::{MAX_MEMORY, MAX_OUTPUT, Shared};

const MAX_STACK: usize = 4 * 1024 * 1024;
/// Rejected promises waiting for a handler that are remembered; more than this is a failure.
const MAX_REJECTIONS: usize = 10_000;

/// Builds `console` inside the engine, so values are cut to size there, under its memory
/// limit, and Rust only ever receives a short line. Runs before the script, keeping the
/// original functions. Returns the value formatter, for thrown values.
///
/// It lives in JavaScript because a Rust closure holding an engine value is never freed.
const CONSOLE: &str = r#"(emit, limit) => {
  const text = String, stringify = JSON.stringify, call = Function.prototype.call.bind(Function.prototype.call);
  const slice = String.prototype.slice, wellFormed = String.prototype.toWellFormed;
  const show = (value, room) => {
    let out;
    if (typeof value === "string") out = value;
    else if (value !== null && typeof value === "object" && !(value instanceof Error)) out = stringify(value);
    if (out === undefined) out = text(value);
    const cut = call(slice, out, 0, room);
    return wellFormed ? call(wellFormed, cut) : cut;
  };
  const log = (...values) => {
    let line = "";
    for (let i = 0; i < values.length && line.length <= limit; i++) {
      if (i) line += " ";
      line += show(values[i], limit - line.length + 1);
    }
    emit(line);
  };
  globalThis.console = { log, info: log, warn: log, error: log, debug: log };
  return show;
}"#;

/// The interpreter's memory limit, kept here and not by the engine so that running out can be
/// seen afterwards. The engine's error usually cannot be caught by `try`, and it can turn into a
/// rejection that the script handles, or be lost when a promise reaction fails to queue, and the
/// engine does not tell that it ever refused.
struct Capped {
    used: usize,
    /// Set for good once a request is refused.
    ran_out: Rc<Cell<bool>>,
}

impl Capped {
    /// Whether `more` bytes fit, noting a refusal.
    fn fits(&self, more: usize) -> bool {
        let fits = more <= MAX_MEMORY.saturating_sub(self.used);
        if !fits {
            self.ran_out.set(true);
        }
        fits
    }

    fn count(&mut self, ptr: *mut u8) -> *mut u8 {
        if !ptr.is_null() {
            // SAFETY: just returned by `RustAllocator`.
            self.used += unsafe { RustAllocator::usable_size(ptr) };
        }
        ptr
    }
}

// SAFETY: every pointer comes from `RustAllocator` and goes back to it; this only counts, and
// answers null, as the trait allows, when the limit is reached.
unsafe impl Allocator for Capped {
    fn alloc(&mut self, size: usize) -> *mut u8 {
        if !self.fits(size) {
            return std::ptr::null_mut();
        }
        let ptr = RustAllocator.alloc(size);
        self.count(ptr)
    }

    fn calloc(&mut self, count: usize, size: usize) -> *mut u8 {
        if !self.fits(count.saturating_mul(size)) {
            return std::ptr::null_mut();
        }
        let ptr = RustAllocator.calloc(count, size);
        self.count(ptr)
    }

    unsafe fn dealloc(&mut self, ptr: *mut u8) {
        // SAFETY: the engine gives back only what this allocator gave it.
        unsafe {
            self.used -= RustAllocator::usable_size(ptr);
            RustAllocator.dealloc(ptr);
        }
    }

    unsafe fn realloc(&mut self, ptr: *mut u8, new_size: usize) -> *mut u8 {
        if ptr.is_null() {
            return self.alloc(new_size);
        }
        // SAFETY: as in `dealloc`.
        let old = unsafe { RustAllocator::usable_size(ptr) };
        if new_size > old && !self.fits(new_size - old) {
            return std::ptr::null_mut();
        }
        // SAFETY: as above. On failure the old block stays, and so does its count.
        let moved = unsafe { RustAllocator.realloc(ptr, new_size) };
        if !moved.is_null() {
            self.used -= old;
        }
        self.count(moved)
    }

    unsafe fn usable_size(ptr: *mut u8) -> usize {
        // SAFETY: as in `dealloc`.
        unsafe { RustAllocator::usable_size(ptr) }
    }
}

/// A bare runtime: no module loader, and QuickJS's std and os modules are not added.
pub(crate) fn engine() -> Result<(Runtime, Context), String> {
    let runtime = Runtime::new().map_err(|e| e.to_string())?;
    runtime.set_memory_limit(MAX_MEMORY);
    bare(runtime)
}

/// [`engine`] for a script whose running out of memory must be seen, with the flag that says so.
fn watched_engine() -> Result<(Runtime, Context, Rc<Cell<bool>>), String> {
    let ran_out = Rc::new(Cell::new(false));
    let allocator = Capped {
        used: 0,
        ran_out: ran_out.clone(),
    };
    let runtime = Runtime::new_with_alloc(allocator).map_err(|e| e.to_string())?;
    let (runtime, context) = bare(runtime)?;
    Ok((runtime, context, ran_out))
}

fn bare(runtime: Runtime) -> Result<(Runtime, Context), String> {
    runtime.set_max_stack_size(MAX_STACK);
    let context = Context::full(&runtime).map_err(|e| e.to_string())?;
    Ok((runtime, context))
}

/// The rejected promises nothing handles. A promise that fails, running out of memory
/// included, throws nowhere: without this list the script would pass as a success.
#[derive(Default)]
struct Rejected {
    /// By promise: when it was rejected, the promise (held, so no other takes its place)
    /// and why.
    open: HashMap<
        u64,
        (
            usize,
            Persistent<Value<'static>>,
            Persistent<Value<'static>>,
        ),
    >,
    seen: usize,
    /// Rejections past the limit that nothing has handled yet.
    over: usize,
}

pub(crate) fn run(source: &str, sink: &Shared) -> Result<(), String> {
    let (runtime, context, ran_out) = watched_engine()?;
    let rejected = Rc::new(RefCell::new(Rejected::default()));
    let list = Rc::clone(&rejected);
    runtime.set_host_promise_rejection_tracker(Some(Box::new(
        move |ctx, promise, reason, handled| {
            let key = BuildHasherDefault::<DefaultHasher>::default().hash_one(&promise);
            let mut list = list.borrow_mut();
            if handled {
                if list.open.remove(&key).is_none() {
                    list.over = list.over.saturating_sub(1);
                }
            } else if list.open.len() < MAX_REJECTIONS {
                list.seen += 1;
                let entry = (
                    list.seen,
                    Persistent::save(&ctx, promise),
                    Persistent::save(&ctx, reason),
                );
                list.open.insert(key, entry);
            } else {
                list.over += 1;
            }
        },
    )));

    context.with(|ctx| {
        let show = console(&ctx, sink).map_err(|e| e.to_string())?;
        let ran = ctx
            .eval::<Value, _>(source)
            .catch(&ctx)
            .map(drop)
            .map_err(|e| describe(e, &show))
            // Settle promises. The process time limit bounds a chain that never ends.
            .and_then(|()| settle(&ctx));
        // Taken out before the reason is shown, which runs script code that may reject again.
        let Rejected { open, over, .. } = std::mem::take(&mut *rejected.borrow_mut());
        let first = open.into_values().min_by_key(|(at, ..)| *at);
        ran?;
        match first {
            Some((_, _, reason)) => {
                let why = reason.restore(&ctx).map_err(|e| e.to_string())?;
                let why = show
                    .call::<_, String>((why, 1000))
                    .catch(&ctx)
                    .unwrap_or_else(|_| "unknown reason".into());
                Err(format!("a promise failed and nothing caught it: {why}"))
            }
            None if over > 0 => Err("too many promises failed".into()),
            None if ran_out.get() => Err("the script ran out of memory".into()),
            None => Ok(()),
        }
    })
}

/// Runs the pending jobs one at a time. Memory that runs out between two steps of an async
/// function rejects nothing: the engine reports the job as done and only leaves its error
/// pending, where the next job that catches anything would clear it.
fn settle(ctx: &Ctx<'_>) -> Result<(), String> {
    // SAFETY: the context is alive and its runtime is locked while `ctx` exists.
    let runtime = unsafe { qjs::JS_GetRuntime(ctx.as_raw().as_ptr()) };
    loop {
        if ctx.has_exception() {
            drop(ctx.catch());
            return Err("the script ran out of memory inside a promise".into());
        }
        let mut job = std::ptr::null_mut();
        // SAFETY: as above; `job` only receives a borrowed pointer, which is not used.
        match unsafe { qjs::JS_ExecutePendingJob(runtime, &raw mut job) } {
            0 if ctx.has_exception() => continue,
            0 => return Ok(()),
            1 => {}
            _ => {
                drop(ctx.catch());
                return Err("an error was thrown inside a promise".into());
            }
        }
    }
}

pub(crate) fn describe<'js>(error: CaughtError<'js>, show: &Function<'js>) -> String {
    match error {
        CaughtError::Value(value) => show.call::<_, String>((value, 1000)).map_or_else(
            |_| "the script threw a value".into(),
            |v| format!("thrown: {v}"),
        ),
        other => other.to_string(),
    }
}

pub(crate) fn console<'js>(ctx: &Ctx<'js>, sink: &Shared) -> rquickjs::Result<Function<'js>> {
    let out = sink.clone();
    let emit = Function::new(ctx.clone(), move |ctx: Ctx<'js>, line: String| {
        if out.borrow_mut().line(&line) {
            Ok(())
        } else {
            Err(Exception::throw_message(&ctx, "output limit reached"))
        }
    })?;
    let build: Function = ctx.eval(CONSOLE)?;
    build.call((emit, MAX_OUTPUT))
}
