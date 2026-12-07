use rquickjs::{CatchResultExt, CaughtError, Context, Ctx, Exception, Function, Runtime, Value};

use crate::{MAX_MEMORY, MAX_OUTPUT, Shared};

const MAX_STACK: usize = 4 * 1024 * 1024;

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

pub(crate) fn run(source: &str, sink: &Shared) -> Result<(), String> {
    let (_runtime, context) = engine()?;

    context.with(|ctx| {
        let show = console(&ctx, sink).map_err(|e| e.to_string())?;
        ctx.eval::<Value, _>(source)
            .catch(&ctx)
            .map(drop)
            .map_err(|e| describe(e, &show))?;
        // Settle promises. The process time limit bounds a chain that never ends.
        ctx.drain_jobs()
            .map_err(|_| "an error was thrown inside a promise".to_string())
    })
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
