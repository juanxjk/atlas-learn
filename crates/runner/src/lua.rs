use mlua::chunk::ChunkMode;
use mlua::{Lua, LuaOptions, MultiValue, StdLib, Value};

use crate::{MAX_MEMORY, Shared};

pub(crate) fn run(source: &str, sink: &Shared) -> Result<(), String> {
    execute(source, sink).map_err(|e| e.to_string())
}

fn execute(source: &str, sink: &Shared) -> mlua::Result<()> {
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
    globals.set(
        "print",
        lua.create_function(move |_, values: MultiValue| {
            let mut parts = Vec::new();
            for value in values {
                parts.push(value.to_string()?);
            }
            if out.borrow_mut().line(&parts.join("\t")) {
                Ok(())
            } else {
                Err(mlua::Error::runtime("output limit reached"))
            }
        })?,
    )?;

    lua.load(source)
        .set_name("=script")
        .set_mode(ChunkMode::Text)
        .exec()
}
