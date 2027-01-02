---
name: add-tauri-command
description: Add or change a Tauri command between the Atlas Learn interface and the Rust core. Use when the interface needs a new backend action or query, when a command's arguments or return type change, or when touching apps/desktop/src-tauri/src/commands or apps/desktop/src/lib/api.ts.
---

# Add a Tauri command

Read `docs/architecture.md` and `docs/security.md` first, and update them if the command changes what they say.

Commands are thin: the logic and validation live in `crates/core`, where they can be tested and reused by the planned MCP server. Plan the change first (`create-plan`); the security review has a row for commands and capabilities.

## 1. Core function

- Add a method on `Db` in the right module of `crates/core/src` (`study.rs`, `study/exam.rs`, `items.rs`, `db.rs`). Take `now: i64` as an argument instead of reading the clock.
- Return `crate::Result<T>`. Use the existing `Error` variants in `lib.rs` (`Invalid` with a list for validation, `Rejected` for a refused action); add one only if the interface must treat it differently.
- Validate all input there, with parameterized SQL and a transaction for writes. User content goes through `format::parse` (see `items.rs`).
- Test it in `crates/core/tests/` (`create-test`), including bad input.

## 2. Command in `apps/desktop/src-tauri/src/commands/<area>.rs`

Shape only (`rename_topic` is an example name), following the existing commands:

```rust
#[tauri::command(async)]
pub fn rename_topic(app: State<App>, profile: String, id: i64, name: String) -> Reply<()> {
    app.with(&profile, |db| db.rename_topic(id, &name))
}
```

- Return `Reply<T>` (`Result<T, Failure>`). The `?` turns `atlas_core::Error` into `Failure { message, details }`, which the interface reads with `failure(e)`. Never `unwrap` or `expect` inside a command. A new `Error` variant also needs a stable code in `Error::code()` (and `params()` for variable parts) in `lib.rs`, and an entry in `errors.ts` with an `errors.<code>` text in all three dictionaries; `errors.test.ts` fails if one is missing. The English `message` stays as the fallback.
- Return types must be `Serialize`; arguments `Deserialize`.
- Add the function, as `commands::<area>::<name>`, to `tauri::generate_handler![...]` in `main()` (`main.rs`). The interface calls it by its name alone, so names are unique across areas. Without it the interface call fails at runtime, so do not rely on the build to catch it.

## 3. `apps/desktop/src/lib/api.ts`

- Add the result type and a method on `api`: `renameTopic: (topic: number, name: string) => invoke<void>("rename_topic", { topic, name })`.
- The command name stays snake_case. **Argument names are camelCased by Tauri**: a Rust argument `create_topics: bool` is sent as `{ createTopics }`. Fields inside a struct argument keep their serde names (see `import_content`, whose `options` object uses `create_topics`).
- Types must match what serde produces (field names, `Option` as `| null`, enums tagged as in Rust).

## 4. Capabilities stay as they are

`apps/desktop/src-tauri/capabilities/default.json` grants only `core:default`. App commands defined with `generate_handler!` need no new permission. Do not add plugins (shell, filesystem, http) or widen the CSP for a command. If a change seems to need it, stop and justify it in the plan for approval.

## 5. Check

- `cargo clippy --all-targets --locked -- -D warnings`, `cargo test --locked`, `pnpm format:check`, `pnpm lint`, `pnpm check`.
- In the real app (`run-app`), call it from the interface, once with good input and once with bad input that shows the error. A mocked `invoke` in a browser does not test the wiring (`verify-ui`).
