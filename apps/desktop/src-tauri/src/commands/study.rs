//! Drills and exams.

use atlas_core::exam::{Exam, ExamResult};
use atlas_core::study::{Feedback, Pool, Prompt};
use tauri::State;

use crate::{App, Reply, now};

#[tauri::command(async)]
pub fn drill(
    app: State<App>,
    profile: String,
    topic: i64,
    include_learned: bool,
) -> Reply<Vec<Prompt>> {
    app.with(&profile, |db| db.drill_with(topic, include_learned, now()))
}

#[tauri::command(async)]
pub fn drill_pool(app: State<App>, profile: String, topic: i64) -> Reply<Pool> {
    app.with(&profile, |db| db.drill_pool(topic, now()))
}

#[tauri::command(async)]
pub fn answer_card(
    app: State<App>,
    profile: String,
    id: i64,
    remembered: bool,
    ms: i64,
) -> Reply<()> {
    app.with(&profile, |db| db.answer_card(id, remembered, ms, now()))
}

#[tauri::command(async)]
pub fn answer_choice(
    app: State<App>,
    profile: String,
    id: i64,
    chosen: usize,
    guessed: bool,
    ms: i64,
) -> Reply<Feedback> {
    app.with(&profile, |db| {
        db.answer_choice(id, chosen, guessed, ms, now())
    })
}

#[tauri::command(async)]
pub fn start_exam(
    app: State<App>,
    profile: String,
    topics: Vec<i64>,
    count: usize,
    include_learned: bool,
) -> Reply<Exam> {
    app.with(&profile, |db| {
        db.start_exam_with(&topics, count, include_learned, now())
    })
}

#[tauri::command(async)]
pub fn exam_pool(app: State<App>, profile: String, topics: Vec<i64>) -> Reply<Pool> {
    app.with(&profile, |db| db.exam_pool(&topics))
}

#[tauri::command(async)]
pub fn submit_exam(
    app: State<App>,
    profile: String,
    exam: i64,
    answers: Vec<Option<usize>>,
) -> Reply<ExamResult> {
    app.with(&profile, |db| db.submit_exam(exam, &answers, now()))
}
