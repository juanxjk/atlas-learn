use rquickjs::function::Rest;
use rquickjs::{CatchResultExt, Context, Ctx, Exception, Function, Object, Runtime, Value};

use crate::{MAX_MEMORY, Shared};

const MAX_STACK: usize = 1024 * 1024;

pub(crate) fn run(source: &str, sink: &Shared) -> Result<(), String> {
    // A bare runtime: no module loader, and QuickJS's std and os modules are not added.
    let runtime = Runtime::new().map_err(|e| e.to_string())?;
    runtime.set_memory_limit(MAX_MEMORY);
    runtime.set_max_stack_size(MAX_STACK);
    let context = Context::full(&runtime).map_err(|e| e.to_string())?;

    context.with(|ctx| {
        console(&ctx, sink).map_err(|e| e.to_string())?;
        ctx.eval::<Value, _>(source)
            .catch(&ctx)
            .map(drop)
            .map_err(|e| e.to_string())?;
        // Settle promises. The process time limit bounds a chain that never ends.
        ctx.drain_jobs()
            .map_err(|_| "an error was thrown inside a promise".to_string())
    })
}

fn console<'js>(ctx: &Ctx<'js>, sink: &Shared) -> rquickjs::Result<()> {
    let console = Object::new(ctx.clone())?;
    for name in ["log", "info", "warn", "error", "debug"] {
        let out = sink.clone();
        let print = Function::new(
            ctx.clone(),
            move |ctx: Ctx<'js>, values: Rest<Value<'js>>| {
                let mut parts = Vec::new();
                for value in values.0 {
                    parts.push(show(&ctx, value)?);
                }
                if out.borrow_mut().line(&parts.join(" ")) {
                    Ok(())
                } else {
                    Err(Exception::throw_message(&ctx, "output limit reached"))
                }
            },
        )?;
        console.set(name, print)?;
    }
    ctx.globals().set("console", console)
}

/// Strings as they are, objects and arrays as JSON, everything else as `String(value)`.
fn show<'js>(ctx: &Ctx<'js>, value: Value<'js>) -> rquickjs::Result<String> {
    if let Some(text) = value.as_string() {
        return text.to_string();
    }
    if value.is_object()
        && !value.is_function()
        && !value.is_error()
        && let Some(json) = ctx.json_stringify(value.clone())?
    {
        return json.to_string();
    }
    let string: Function = ctx.globals().get("String")?;
    string.call((value,))
}
