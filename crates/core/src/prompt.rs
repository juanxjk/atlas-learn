//! The instructions an AI agent follows to write content for the import format.
//!
//! The text lives in `prompts/`: one fragment per item type and a shared part,
//! put together here for the category the user wants. The scope `All` gives the
//! same text the app always showed (a test compares it with a copy).

use serde::Deserialize;

const HEAD: &str = include_str!("../../../prompts/agent/head.txt");
const COMMON: &str = include_str!("../../../prompts/agent/common.txt");
const NOTE: &str = include_str!("../../../prompts/agent/note.txt");
const CARD: &str = include_str!("../../../prompts/agent/card.txt");
const CHOICE: &str = include_str!("../../../prompts/agent/multiple_choice.txt");
const CHALLENGE: &str = include_str!("../../../prompts/challenge.txt");

/// A fragment with several parts is cut at lines that hold only `===`.
const PARTS: &str = "===\n";

/// Which kind of content the instructions are for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Scope {
    /// Notes, cards and multiple-choice questions.
    All,
    Notes,
    Cards,
    MultipleChoice,
    Challenges,
}

/// The instructions for one scope.
pub fn build(scope: Scope) -> String {
    let (note, card, choice) = match scope {
        Scope::Challenges => return CHALLENGE.to_string(),
        Scope::All => (true, true, true),
        Scope::Notes => (true, false, false),
        Scope::Cards => (false, true, false),
        Scope::MultipleChoice => (false, false, true),
    };
    let [shape, definition, choice_rules] = parts::<3>(CHOICE);
    let [fields, rules, closing] = parts::<3>(COMMON);

    let mut out = String::from(HEAD);
    out.push_str(if scope == Scope::All {
        "Each item is one of:\n"
    } else {
        "Each item is:\n"
    });
    if note {
        out.push_str(NOTE);
    }
    if card {
        out.push_str(CARD);
    }
    if choice {
        out.push_str(shape);
    }
    out.push('\n');
    out.push_str(fields);
    if choice {
        out.push_str(definition);
    }
    out.push_str("Rules:\n");
    if choice {
        out.push_str(choice_rules);
    }
    out.push_str(&rules.replace("{titles}", if note { "titles, " } else { "" }));
    match (card, choice) {
        (true, true) => out.push_str("- Test one idea per card or question.\n"),
        (true, false) => out.push_str("- Test one idea per card.\n"),
        (false, true) => out.push_str("- Test one idea per question.\n"),
        (false, false) => {}
    }
    out.push_str(closing);
    out
}

/// Cuts a fragment into the parts a file holds.
fn parts<const N: usize>(text: &'static str) -> [&'static str; N] {
    let mut found = text.split(PARTS);
    std::array::from_fn(|_| found.next().expect("a prompt fragment has all its parts"))
}
