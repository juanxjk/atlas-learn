//! What `get_format` returns: the import format as an agent needs it, from the same sources the
//! app's own import prompt uses, so there is one place to change.

use atlas_core::db::AGENT_KINDS;
use atlas_core::format::{
    MAX_ARGS, MAX_DEPTH, MAX_ERRORS, MAX_FUNCTION, MAX_ITEMS, MAX_PAYLOAD_BYTES, MAX_STARTER,
    MAX_TESTS, MAX_TEXT, MAX_TITLE,
};
use atlas_core::prompt::{self, Scope};
use serde_json::{Value, json};

/// The shared instructions were written for a reply pasted into the app. Here the payload goes in
/// a tool call, so the opening line says that instead; the rest is the same text.
fn for_tools(text: &str) -> String {
    text.replace(
        "Reply with a single JSON object and nothing else:",
        "Build a single JSON object and pass it as `content` to validate_content, then import_content. Do not print it in the chat. The object is:",
    )
}

/// The payload an agent sends, as a JSON Schema. Written by hand, and tested against the example
/// and against the real validation.
pub fn schema() -> Value {
    let text = json!({ "type": "string", "minLength": 1, "maxLength": MAX_TEXT });
    let key = json!({ "type": "string", "minLength": 1, "description": "Stable name, unique within the topic. Importing it again with update_existing replaces the item." });
    let tags = json!({ "type": "array", "items": { "type": "string", "minLength": 1 } });
    let starter = json!({ "type": "string", "minLength": 1, "maxLength": MAX_STARTER });
    let challenge = json!({
        "type": "object", "additionalProperties": false,
        "required": ["type", "title", "prompt", "difficulty", "function", "starter", "tests"],
        "properties": {
            "type": { "const": "challenge" }, "key": key, "tags": tags,
            "title": { "type": "string", "minLength": 1, "maxLength": MAX_TITLE },
            "prompt": text,
            "difficulty": { "enum": ["easy", "medium", "hard"] },
            "function": { "type": "string", "pattern": "^[A-Za-z][A-Za-z0-9_]*$", "maxLength": MAX_FUNCTION },
            "starter": {
                "type": "object", "additionalProperties": false, "minProperties": 1,
                "description": "A skeleton only, never a solution. The user reads it before it can run.",
                "properties": { "lua": starter, "javascript": starter }
            },
            "compare": { "enum": ["exact", "any_order"] },
            "tests": {
                "type": "array", "minItems": 1, "maxItems": MAX_TESTS,
                "description": "JSON values, never code. At least one test is not hidden.",
                "items": {
                    "type": "object", "additionalProperties": false, "required": ["args", "expected"],
                    "properties": {
                        "args": { "type": "array", "minItems": 1, "maxItems": MAX_ARGS },
                        "expected": {},
                        "hidden": { "type": "boolean" }
                    }
                }
            }
        }
    });
    json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "type": "object",
        "additionalProperties": false,
        "required": ["version", "topic", "items"],
        "properties": {
            "version": { "const": 1 },
            "topic": {
                "type": "array", "minItems": 1, "maxItems": MAX_DEPTH,
                "items": { "type": "string", "minLength": 1 },
                "description": "Path from the broadest group to the most specific. All items go to this one topic."
            },
            "items": {
                "type": "array", "minItems": 1, "maxItems": MAX_ITEMS,
                "items": { "oneOf": [
                    {
                        "type": "object", "additionalProperties": false,
                        "required": ["type", "title", "body"],
                        "properties": { "type": { "const": "note" }, "key": key, "tags": tags, "title": text, "body": text }
                    },
                    {
                        "type": "object", "additionalProperties": false,
                        "required": ["type", "front", "back"],
                        "properties": { "type": { "const": "card" }, "key": key, "tags": tags, "front": text, "back": text }
                    },
                    {
                        "type": "object", "additionalProperties": false,
                        "required": ["type", "prompt", "options"],
                        "properties": {
                            "type": { "const": "multiple_choice" }, "key": key, "tags": tags, "prompt": text,
                            "options": {
                                "type": "array", "minItems": 2, "maxItems": 6,
                                "description": "Exactly one option has correct true. Every wrong option needs an explanation.",
                                "items": {
                                    "type": "object", "additionalProperties": false,
                                    "required": ["text", "correct"],
                                    "properties": { "text": text, "correct": { "type": "boolean" }, "explanation": text }
                                }
                            }
                        }
                    },
                    challenge
                ] }
            }
        }
    })
}

/// A payload that passes validation.
pub fn example() -> Value {
    json!({
        "version": 1,
        "topic": ["Programming", "Rust", "Ownership"],
        "items": [
            { "type": "note", "title": "Borrowing", "body": "A reference borrows a value without taking ownership." },
            { "type": "card", "key": "mutable-reference-limit",
              "front": "How many mutable references to a value can be live at once?", "back": "One." },
            { "type": "multiple_choice", "prompt": "What happens to a `String` after it is moved?",
              "options": [
                { "text": "The original binding can no longer be used", "correct": true },
                { "text": "It is deep-copied", "correct": false, "explanation": "Deep copies need an explicit `clone()`." },
                { "text": "Both bindings share it", "correct": false, "explanation": "A `String` has a single owner." }
              ] }
        ]
    })
}

/// A challenge payload that passes validation. Challenges have their own rules and example, so
/// the ones for notes, cards and questions stay as short as the app's prompt for them.
pub fn challenge_example() -> Value {
    json!({
        "version": 1,
        "topic": ["Programming", "Challenges", "Arrays"],
        "items": [{
            "type": "challenge",
            "key": "sum-of-list",
            "title": "Sum of a list",
            "difficulty": "easy",
            "prompt": "Return the sum of all numbers in `numbers`. An empty list sums to 0.",
            "function": "sum_list",
            "starter": {
                "lua": "function sum_list(numbers)\n    -- write your solution here\nend\n",
                "javascript": "function sum_list(numbers) {\n    // write your solution here\n}\n"
            },
            "tests": [
                { "args": [[1, 2, 3]], "expected": 6 },
                { "args": [[]], "expected": 0, "hidden": true }
            ]
        }]
    })
}

pub fn get_format() -> Value {
    json!({
        "version": 1,
        "limits": {
            "max_characters_per_text": MAX_TEXT,
            "max_items_per_import": MAX_ITEMS,
            "max_topic_levels": MAX_DEPTH,
            "max_payload_bytes": MAX_PAYLOAD_BYTES,
            "max_problems_listed": MAX_ERRORS,
        },
        "item_types": AGENT_KINDS,
        "instructions": for_tools(&prompt::text(Scope::All)),
        "schema": schema(),
        "example": example(),
        "challenge_instructions": for_tools(&prompt::text(Scope::Challenges)),
        "challenge_example": challenge_example(),
    })
}
