//! A stand-alone runner, used by tests. The desktop app runs itself the same way.

// Not for tests: shipped code handles an error or says why it cannot happen, and every `unsafe` says why it is safe.
#![cfg_attr(
    not(test),
    warn(clippy::unwrap_used, clippy::undocumented_unsafe_blocks)
)]

fn main() {
    if std::env::args().nth(1).as_deref() == Some(atlas_runner::process::ARGUMENT) {
        atlas_runner::process::child_main();
    }
}
