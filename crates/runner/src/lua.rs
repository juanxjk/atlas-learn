use mlua::chunk::ChunkMode;
use mlua::{Function, Lua, LuaOptions, MultiValue, StdLib, Value};

use crate::{MAX_MEMORY, Shared};

pub(crate) fn run(source: &str, sink: &Shared) -> Result<(), String> {
    sandbox(sink)
        .and_then(|lua| load(&lua, source))
        .map_err(|e| e.to_string())
}

/// Runs the script's top level. Text only: bytecode is refused.
pub(crate) fn load(lua: &Lua, source: &str) -> mlua::Result<()> {
    lua.load(source)
        .set_name("=script")
        .set_mode(ChunkMode::Text)
        .exec()
}

/// A fresh interpreter with only what a script may use. `print` goes to `sink`.
pub(crate) fn sandbox(sink: &Shared) -> mlua::Result<Lua> {
    // No io, os, package or debug library.
    let libs = StdLib::TABLE | StdLib::STRING | StdLib::MATH | StdLib::UTF8 | StdLib::COROUTINE;
    let lua = Lua::new_with(libs, LuaOptions::default())?;
    lua.set_memory_limit(MAX_MEMORY)?;

    let globals = lua.globals();
    // The base library can still read files and compile code or bytecode.
    for name in [
        "load",
        "loadfile",
        "dofile",
        "require",
        "collectgarbage",
        "warn",
    ] {
        globals.set(name, Value::Nil)?;
    }
    globals
        .get::<mlua::Table>("string")?
        .set("dump", Value::Nil)?;

    let out = sink.clone();
    // Kept aside, so a script that replaces `tostring` does not change `print`.
    let tostring: Function = globals.get("tostring")?;
    globals.set(
        "print",
        lua.create_function(move |_, values: MultiValue| {
            let limit = || mlua::Error::runtime("output limit reached");
            let mut line = out.borrow().start('\t').ok_or_else(limit)?;
            for value in values {
                if line.full() {
                    break;
                }
                // Copies only what fits: these copies are outside Lua's memory limit.
                match value {
                    Value::String(text) => line.add(&text.as_bytes()),
                    other => line.add(&tostring.call::<mlua::LuaString>(other)?.as_bytes()),
                }
            }
            if out.borrow_mut().line(line.text()) {
                Ok(())
            } else {
                Err(limit())
            }
        })?,
    )?;
    drop(globals);
    Ok(lua)
}
