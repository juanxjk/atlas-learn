//! Calls a solution's function once, in a fresh interpreter, and reads what it returns.
//!
//! This runs inside the child process. It is never given an expected value.

use std::time::Instant;

use mlua::{Lua, MultiValue};
use rquickjs::function::Args;
use rquickjs::{CatchResultExt, Ctx, Function};
use serde_json::{Map, Number, Value};

use crate::{Language, Shared, js, lua, shorten};

/// Limits on a returned value. Reading it happens outside the interpreter's memory limit.
const MAX_RESULT: usize = 20_000;
const MAX_VALUES: usize = 10_000;
const MAX_NESTING: usize = 16;

/// The function ran, or failed while running.
pub(crate) struct Call {
    /// Time inside the function alone.
    pub(crate) ms: f64,
    /// The returned value as JSON, or why there is none.
    pub(crate) result: Result<String, String>,
}

/// `Err` means the source could not be loaded or does not define the function, or that
/// the name is a built-in, which would then be called in place of a solution.
pub(crate) fn call(
    language: Language,
    source: &str,
    function: &str,
    args: &[Value],
    sink: &Shared,
) -> Result<Call, String> {
    // The name is written into code below, so it is checked here as well.
    if !function
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '_')
    {
        return Err("the function name is not valid".into());
    }
    let call = match language {
        Language::Lua => call_lua(source, function, args, sink),
        Language::Javascript => call_js(source, function, args, sink),
    };
    match call {
        Ok(call) => Ok(Call {
            result: call.result.map_err(shorten),
            ..call
        }),
        Err(e) => Err(shorten(e)),
    }
}

fn milliseconds(since: Instant) -> f64 {
    since.elapsed().as_secs_f64() * 1000.0
}

fn missing(function: &str) -> String {
    format!("define a global function named {function}")
}

fn taken(function: &str) -> String {
    format!("{function} is a built-in name, so no solution can use it")
}

fn call_lua(source: &str, function: &str, args: &[Value], sink: &Shared) -> Result<Call, String> {
    let text = |e: mlua::Error| e.to_string();
    let lua = lua::sandbox(sink).map_err(text)?;
    if lua.globals().contains_key(function).map_err(text)? {
        return Err(taken(function));
    }
    lua::load(&lua, source).map_err(text)?;
    let mlua::Value::Function(solution) = lua.globals().get(function).map_err(text)? else {
        return Err(missing(function));
    };
    let args = args
        .iter()
        .map(|a| to_lua(&lua, a))
        .collect::<mlua::Result<MultiValue>>()
        .map_err(text)?;

    let started = Instant::now();
    let returned = solution.call::<MultiValue>(args);
    let ms = milliseconds(started);

    let result = returned.map_err(text).and_then(|values| {
        let first = values.into_iter().next().unwrap_or(mlua::Value::Nil);
        let json = from_lua(&first, 0, &mut Budget::default())?.to_string();
        if json.len() > MAX_RESULT {
            return Err(TOO_LARGE.into());
        }
        Ok(json)
    });
    Ok(Call { ms, result })
}

fn to_lua(lua: &Lua, value: &Value) -> mlua::Result<mlua::Value> {
    Ok(match value {
        Value::Null => mlua::Value::Nil,
        Value::Bool(b) => mlua::Value::Boolean(*b),
        Value::Number(n) => match n.as_i64() {
            Some(n) => mlua::Value::Integer(n),
            None => mlua::Value::Number(n.as_f64().unwrap_or(0.0)),
        },
        Value::String(s) => mlua::Value::String(lua.create_string(s)?),
        Value::Array(list) => {
            let table = lua.create_table()?;
            for (i, item) in list.iter().enumerate() {
                table.raw_set(i + 1, to_lua(lua, item)?)?;
            }
            mlua::Value::Table(table)
        }
        Value::Object(map) => {
            let table = lua.create_table()?;
            for (name, item) in map {
                table.raw_set(name.as_str(), to_lua(lua, item)?)?;
            }
            mlua::Value::Table(table)
        }
    })
}

const TOO_LARGE: &str = "the returned value is too large";

#[derive(Default)]
struct Budget {
    values: usize,
    bytes: usize,
}

impl Budget {
    fn take(&mut self, bytes: usize) -> Result<(), String> {
        self.values += 1;
        self.bytes = self.bytes.saturating_add(bytes);
        if self.values > MAX_VALUES || self.bytes > MAX_RESULT {
            return Err(TOO_LARGE.into());
        }
        Ok(())
    }
}

fn utf8(text: &mlua::LuaString, budget: &mut Budget) -> Result<String, String> {
    let bytes = text.as_bytes();
    // Checked before copying: the copy is outside Lua's memory limit.
    budget.take(bytes.len())?;
    std::str::from_utf8(&bytes)
        .map(str::to_string)
        .map_err(|_| "the returned text is not valid UTF-8".into())
}

/// Reads a table raw, so no metamethod of the solution runs. A list is a table with
/// the keys 1 to n; an empty table is read as an empty list.
fn from_lua(value: &mlua::Value, depth: usize, budget: &mut Budget) -> Result<Value, String> {
    Ok(match value {
        mlua::Value::String(s) => Value::String(utf8(s, budget)?),
        mlua::Value::Table(table) => {
            if depth >= MAX_NESTING {
                return Err("the returned table is nested too deeply (or holds itself)".into());
            }
            budget.take(0)?;
            let mut list = Vec::new();
            let mut map = Map::new();
            for pair in table.pairs::<mlua::Value, mlua::Value>() {
                let (key, item) = pair.map_err(|e| e.to_string())?;
                let item = from_lua(&item, depth + 1, budget)?;
                match key {
                    mlua::Value::Integer(i) if i >= 1 => list.push((i, item)),
                    mlua::Value::String(s) => {
                        map.insert(utf8(&s, budget)?, item);
                    }
                    _ => {
                        return Err("a returned table has a key that is not 1, 2, 3 or text".into());
                    }
                }
            }
            if !map.is_empty() && !list.is_empty() {
                return Err("a returned table mixes list positions and text keys".into());
            }
            if map.is_empty() {
                list.sort_by_key(|(i, _)| *i);
                if list
                    .iter()
                    .enumerate()
                    .any(|(at, (i, _))| *i != at as i64 + 1)
                {
                    return Err("a returned list has gaps (a nil inside it?)".into());
                }
                Value::Array(list.into_iter().map(|(_, item)| item).collect())
            } else {
                Value::Object(map)
            }
        }
        other => {
            budget.take(8)?;
            match other {
                mlua::Value::Nil => Value::Null,
                mlua::Value::Boolean(b) => Value::Bool(*b),
                mlua::Value::Integer(i) => Value::from(*i),
                mlua::Value::Number(n) => Number::from_f64(*n)
                    .map(Value::Number)
                    .ok_or("returned NaN or infinity")?,
                other => return Err(format!("returned a {}, not data", other.type_name())),
            }
        }
    })
}

/// Turns a result into JSON. Built before the solution loads, so it holds the original
/// functions. A reply starting with `!` says why there is no JSON.
const READ: &str = r#"(() => {
  const isArray = Array.isArray, keys = Object.keys, parent = Object.getPrototypeOf;
  const plain = Object.prototype, finite = Number.isFinite, quote = JSON.stringify;
  return (result, maxSize, maxValues, maxNesting) => {
    let values = 0, size = 0, problem = "";
    const stop = (why) => { problem = why; throw why; };
    const put = (text) => {
      size += text.length;
      if (size > maxSize) stop("the returned value is too large");
      return text;
    };
    const walk = (v, depth) => {
      if (++values > maxValues) stop("the returned value is too large");
      if (v === null || v === undefined) return put("null");
      if (typeof v === "boolean") return put(v ? "true" : "false");
      if (typeof v === "number") return finite(v) ? put("" + v) : stop("returned NaN or infinity");
      if (typeof v === "string") {
        if (v.length > maxSize) stop("the returned value is too large");
        return put(quote(v));
      }
      if (typeof v !== "object") stop("returned a " + typeof v + ", not data");
      if (depth >= maxNesting) stop("the returned value is nested too deeply (or holds itself)");
      if (isArray(v)) {
        let out = put("[");
        const length = v.length;
        for (let i = 0; i < length; i++) {
          if (i) out += put(",");
          out += walk(v[i], depth + 1);
        }
        return out + put("]");
      }
      const from = parent(v);
      if (from !== plain && from !== null) stop("returned something that is not plain data, such as a promise, Map, Set or class instance");
      let out = put("{");
      const names = keys(v);
      for (let i = 0; i < names.length; i++) {
        if (i) out += put(",");
        out += put(quote(names[i])) + put(":");
        out += walk(v[names[i]], depth + 1);
      }
      return out + put("}");
    };
    try {
      return walk(result, 0);
    } catch (e) {
      return "!" + (problem || "the returned value could not be read");
    }
  };
})()"#;

fn call_js(source: &str, function: &str, args: &[Value], sink: &Shared) -> Result<Call, String> {
    let (_runtime, context) = js::engine()?;
    context.with(|ctx| {
        let text = |e: rquickjs::Error| e.to_string();
        let show = js::console(&ctx, sink).map_err(text)?;
        let read: Function = ctx.eval(READ).map_err(text)?;
        let thrown = |e| js::describe(e, &show);
        // Inherited names such as `toString` count too.
        if ctx.globals().contains_key(function).map_err(text)? {
            return Err(taken(function));
        }
        ctx.eval::<rquickjs::Value, _>(source)
            .catch(&ctx)
            .map_err(thrown)?;
        let solution = ctx
            .eval::<rquickjs::Value, _>(function)
            .catch(&ctx)
            .ok()
            .and_then(rquickjs::Value::into_function)
            .ok_or_else(|| missing(function))?;
        let args = arguments(&ctx, args).map_err(text)?;

        let started = Instant::now();
        let returned = args.apply::<rquickjs::Value>(&solution).catch(&ctx);
        let ms = milliseconds(started);

        let result = returned.map_err(thrown).and_then(|value| {
            let json: String = read
                .call((value, MAX_RESULT, MAX_VALUES, MAX_NESTING))
                .catch(&ctx)
                .map_err(thrown)?;
            match json.strip_prefix('!') {
                Some(why) => Err(why.to_string()),
                None => Ok(json),
            }
        });
        Ok(Call { ms, result })
    })
}

/// Fresh values for one call, parsed by the engine itself rather than by `JSON.parse`.
fn arguments<'js>(ctx: &Ctx<'js>, args: &[Value]) -> rquickjs::Result<Args<'js>> {
    let mut list = Args::new(ctx.clone(), args.len());
    for arg in args {
        list.push_arg(ctx.json_parse(arg.to_string())?)?;
    }
    Ok(list)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every global a challenge could name before its source loads.
    fn builtins() -> Vec<String> {
        let sink = Shared::default();
        let lua = lua::sandbox(&sink).unwrap();
        let mut names: Vec<String> = lua
            .globals()
            .pairs::<String, mlua::Value>()
            .map(|pair| pair.unwrap().0)
            .collect();
        let (_runtime, context) = js::engine().unwrap();
        context.with(|ctx| {
            js::console(&ctx, &sink).unwrap();
            let all: Vec<String> = ctx
                .eval(
                    "[globalThis, Object.getPrototypeOf(globalThis), Object.prototype]
                     .flatMap(o => Object.getOwnPropertyNames(o))",
                )
                .unwrap();
            names.extend(all);
        });
        // Only names the import format could otherwise accept.
        names.retain(|n| {
            n.starts_with(|c: char| c.is_ascii_alphabetic())
                && n.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        });
        names.sort();
        names.dedup();
        names
    }

    #[test]
    fn a_built_in_never_stands_in_for_a_solution() {
        let names = builtins();
        for (language, name) in [
            (Language::Lua, "pcall"),
            (Language::Lua, "print"),
            (Language::Javascript, "Function"),
            (Language::Javascript, "String"),
            (Language::Javascript, "toString"),
            (Language::Javascript, "console"),
        ] {
            assert!(names.iter().any(|n| n == name), "{name}");
            let error = call(language, "", name, &[Value::from(1)], &Shared::default()).err();
            assert_eq!(error, Some(taken(name)));
        }
    }

    #[test]
    fn the_import_format_refuses_every_built_in_name() {
        let accepted: Vec<String> = builtins()
            .into_iter()
            .filter(|name| {
                let json = serde_json::json!({ "version": 1, "topic": ["t"], "items": [{
                    "type": "challenge", "title": "t", "prompt": "p", "difficulty": "easy",
                    "function": name, "starter": { "lua": name },
                    "tests": [{ "args": [1], "expected": 1 }]
                }]});
                atlas_core::format::parse(&json.to_string()).is_ok()
            })
            .collect();
        assert!(accepted.is_empty(), "{}", accepted.join(" "));
    }
}
