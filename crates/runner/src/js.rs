use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::{BuildHasher, BuildHasherDefault, DefaultHasher};
use std::rc::Rc;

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

/// A bare runtime: no module loader, and QuickJS's std and os modules are not added.
pub(crate) fn engine() -> Result<(Runtime, Context), String> {
    let runtime = Runtime::new().map_err(|e| e.to_string())?;
    runtime.set_memory_limit(MAX_MEMORY);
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
    let (runtime, context) = engine()?;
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
