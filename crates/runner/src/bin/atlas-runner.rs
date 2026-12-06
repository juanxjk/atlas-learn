//! A stand-alone runner, used by tests. The desktop app runs itself the same way.

fn main() {
    if std::env::args().nth(1).as_deref() == Some(atlas_runner::process::ARGUMENT) {
        atlas_runner::process::child_main();
    }
}
