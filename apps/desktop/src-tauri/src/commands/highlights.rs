//! Highlights of notes: their notes, statuses and cards.

use atlas_core::highlight_cards::{HighlightCard, HighlightCards, WordsCursor, WordsPage};
use atlas_core::highlight_notes::{HighlightChange, HighlightNote};
use tauri::State;

use crate::{App, Reply, now};

/// The notes of a note's highlights, kept apart from its text.
#[tauri::command(async)]
pub fn highlight_notes(
    app: State<App>,
    profile: String,
    item_id: i64,
) -> Reply<Vec<HighlightNote>> {
    app.with(&profile, |db| db.highlight_notes(item_id))
}

/// Writes the notes and learning statuses of some highlights of a note (an absent field stays).
#[tauri::command(async)]
pub fn set_highlight_notes(
    app: State<App>,
    profile: String,
    item_id: i64,
    notes: Vec<HighlightChange>,
) -> Reply<()> {
    app.with(&profile, |db| db.set_highlight_notes(item_id, &notes))
}

/// Makes a card from each highlight given, once: a highlight whose card exists is skipped.
#[tauri::command(async)]
pub fn create_highlight_cards(
    app: State<App>,
    profile: String,
    item_id: i64,
    cards: Vec<HighlightCard>,
) -> Reply<HighlightCards> {
    app.with(&profile, |db| {
        db.create_highlight_cards(item_id, &cards, now())
    })
}

/// The highlights of a note's stored text whose card exists, by their number in the text.
#[tauri::command(async)]
pub fn highlight_cards_made(app: State<App>, profile: String, item_id: i64) -> Reply<Vec<usize>> {
    app.with(&profile, |db| db.highlight_cards_made(item_id))
}

/// A page of the highlights that carry a learning status or a note, across notes.
#[tauri::command(async)]
pub fn highlight_words(
    app: State<App>,
    profile: String,
    topic: Option<i64>,
    after: Option<WordsCursor>,
    limit: usize,
) -> Reply<WordsPage> {
    app.with(&profile, |db| db.highlight_words(topic, after, limit))
}
