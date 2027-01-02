//! Coding challenges.

use std::sync::atomic::Ordering;

use atlas_core::challenges::{ChallengeSummary, ChallengeTests, ChallengeView};
use atlas_core::seed::ExampleChallenge;
use atlas_runner::Language;
use atlas_runner::judge::{self, Case, Limits, Report, Task};
use serde::Serialize;
use tauri::State;

use crate::{App, Failure, Reply, Runner, now};

#[tauri::command(async)]
pub fn challenges(app: State<App>, profile: String) -> Reply<Vec<ChallengeSummary>> {
    app.with(&profile, |db| db.challenges())
}

#[tauri::command(async)]
pub fn challenge(app: State<App>, profile: String, id: i64) -> Reply<ChallengeView> {
    app.with(&profile, |db| db.challenge(id))
}

#[tauri::command(async)]
pub fn example_challenges(app: State<App>, profile: String) -> Reply<Vec<ExampleChallenge>> {
    app.with(&profile, |db| db.example_challenges())
}

#[tauri::command(async)]
pub fn add_example_challenges(app: State<App>, profile: String, keys: Vec<String>) -> Reply<usize> {
    app.with(&profile, |db| db.add_example_challenges(&keys, now()))
}

#[derive(Serialize)]
pub struct ChallengeRun {
    #[serde(flatten)]
    report: Report,
    /// Why a submitted attempt could not be saved.
    unsaved: Option<String>,
}

/// Checks a solution, only when the user presses Run or Submit. Run tries the examples;
/// Submit tries every test and records the attempt. The database is not locked while
/// the code runs.
#[allow(clippy::too_many_arguments)]
#[tauri::command]
pub async fn run_challenge(
    app: State<'_, App>,
    runner: State<'_, Runner>,
    profile: String,
    id: i64,
    revision: i64,
    language: Language,
    source: String,
    submit: bool,
) -> Result<ChallengeRun, Failure> {
    let ChallengeTests {
        function,
        any_order,
        tests,
        ..
    } = app.with(&profile, |db| db.challenge_tests(id, revision))?;
    let task = Task {
        language,
        source,
        function,
        any_order,
        cases: tests
            .into_iter()
            .filter(|t| submit || !t.hidden)
            .map(|t| Case {
                args: t.args,
                expected: t.expected,
                hidden: t.hidden,
            })
            .collect(),
    };
    let (report, stopped) = runner
        .run(move |program, stop| {
            let report = judge::judge(program, &task, Limits::default(), stop);
            (report, stop.load(Ordering::Relaxed))
        })
        .await?;
    let mut unsaved = None;
    if submit && !stopped {
        let passed = report.all_passed();
        let ms = report.total_ms.round() as i64;
        unsaved = app
            .with(&profile, |db| {
                db.record_attempt(id, revision, passed, ms, now())
            })
            .err()
            .map(|e| e.message);
    }
    Ok(ChallengeRun { report, unsaved })
}
