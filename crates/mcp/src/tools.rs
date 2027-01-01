//! The five tools, as plain functions. They never touch the protocol, so they can be tested
//! without a client.
//!
//! Every call finds the profile again, opens its database, works and lets go. A long-lived
//! connection would keep writing to a file the app has since moved or migrated.

use std::time::{SystemTime, UNIX_EPOCH};

use atlas_core::agent::{self, MAX_LABEL, clean};
use atlas_core::db::{ImportOptions, check_agent_kinds};
use atlas_core::format::{self, MAX_ERRORS, MAX_PAYLOAD_BYTES};
use atlas_core::profiles::{Profiles, SharedProfile};
use atlas_core::{Db, Error};
use serde_json::{Map, Value, json};

use crate::Config;
use crate::format_info;

/// The tools this server offers, in the order they are listed. Nothing else is reachable.
pub const TOOLS: [&str; 5] = [
    "get_format",
    "list_topics",
    "search_items",
    "validate_content",
    "import_content",
];

/// Bytes of one answer, at most. Every list is capped well below this, so it is a last guard.
const MAX_RESPONSE_BYTES: usize = 400_000;
/// Characters of one problem line returned to the agent.
const MAX_PROBLEM: usize = 500;
/// Characters of the client's name kept in the batch source.
const MAX_CLIENT: usize = 64;

/// Why a tool did not do its work, in terms the agent can act on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolError {
    /// A stable name for the kind of problem (see `atlas_core::Error::code`).
    pub code: String,
    pub message: String,
    pub details: Vec<String>,
}

impl ToolError {
    pub(crate) fn rejected(message: impl Into<String>) -> Self {
        Self {
            code: "rejected".into(),
            message: message.into(),
            details: Vec::new(),
        }
    }

    /// Reading or writing is switched off for the profile, in the app.
    fn disabled(what: &str) -> Self {
        Self {
            code: "agents_disabled".into(),
            message: format!(
                "{what} by agents is switched off for this profile in Atlas Learn. Tell the user; do not try again"
            ),
            details: Vec::new(),
        }
    }

    pub fn to_json(&self) -> Value {
        json!({ "error": { "code": self.code, "message": self.message, "details": self.details } })
    }
}

impl From<Error> for ToolError {
    fn from(error: Error) -> Self {
        let mut details: Vec<String> = error
            .details()
            .iter()
            .take(MAX_ERRORS)
            .map(|d| clean(d, MAX_PROBLEM))
            .collect();
        if error.details().len() > MAX_ERRORS {
            details.push(format!(
                "{} more not listed",
                error.details().len() - MAX_ERRORS
            ));
        }
        Self {
            code: error.code().into(),
            message: clean(&error.to_string(), MAX_PROBLEM),
            details,
        }
    }
}

fn unix_now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
}

/// What a tool does with the profile, which the user can switch off for agents.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Need {
    Read,
    Write,
}

/// The profile as the app lists it, with the user's switches read now, so a change in the app
/// holds from the next call without restarting anything.
fn resolve(config: &Config) -> Result<SharedProfile, ToolError> {
    let store = Profiles::new(config.main_db.clone())?;
    Ok(store.resolve_shared(config.profile_id.as_deref())?)
}

fn open_with(profile: &SharedProfile, need: Need) -> Result<Db, ToolError> {
    match need {
        Need::Read if !profile.access.read => return Err(ToolError::disabled("reading")),
        Need::Write if !profile.access.write => return Err(ToolError::disabled("writing")),
        _ => {}
    }
    Ok(Db::open_shared(&profile.db)?)
}

fn open_profile(config: &Config, need: Need) -> Result<(SharedProfile, Db), ToolError> {
    let profile = resolve(config)?;
    let db = open_with(&profile, need)?;
    Ok((profile, db))
}

/// Checks that the profile can be served, for a clear message at start.
pub fn check_ready(config: &Config) -> Result<(), ToolError> {
    // The whole-file check costs as much as the database is large, so it is made once, here.
    // The switches do not matter here: a profile with agents switched off can still be served.
    let profile = resolve(config)?;
    Db::open_shared(&profile.db)?.check_integrity()?;
    Ok(())
}

/// The source recorded on an import batch: `mcp:` and the client's name on one line.
pub fn source_for(client: &str) -> String {
    let name = clean(client, MAX_CLIENT);
    if name.is_empty() {
        "mcp:unknown".into()
    } else {
        format!("mcp:{name}")
    }
}

/// The arguments of one call. Each is taken by name and with its type; anything left over, or of
/// the wrong type, refuses the call.
struct Args(Map<String, Value>);

impl Args {
    fn new(arguments: Option<Map<String, Value>>) -> Self {
        Self(arguments.unwrap_or_default())
    }

    fn string(&mut self, name: &str) -> Result<Option<String>, ToolError> {
        match self.0.remove(name) {
            None | Some(Value::Null) => Ok(None),
            Some(Value::String(text)) => Ok(Some(text)),
            Some(_) => Err(ToolError::rejected(format!("{name} must be text"))),
        }
    }

    fn boolean(&mut self, name: &str) -> Result<bool, ToolError> {
        match self.0.remove(name) {
            None | Some(Value::Null) => Ok(false),
            Some(Value::Bool(b)) => Ok(b),
            Some(_) => Err(ToolError::rejected(format!("{name} must be true or false"))),
        }
    }

    fn number(&mut self, name: &str, min: u64, max: u64) -> Result<Option<usize>, ToolError> {
        match self.0.remove(name) {
            None | Some(Value::Null) => Ok(None),
            Some(Value::Number(n)) => match n.as_u64() {
                Some(v) if (min..=max).contains(&v) => Ok(Some(v as usize)),
                _ => Err(ToolError::rejected(format!(
                    "{name} must be a whole number from {min} to {max}"
                ))),
            },
            Some(_) => Err(ToolError::rejected(format!("{name} must be a number"))),
        }
    }

    fn path(&mut self, name: &str) -> Result<Option<Vec<String>>, ToolError> {
        match self.0.remove(name) {
            None | Some(Value::Null) => Ok(None),
            Some(Value::Array(list)) if !list.is_empty() && list.len() <= format::MAX_DEPTH => list
                .into_iter()
                .map(|v| match v {
                    Value::String(s) if !s.is_empty() => Ok(s),
                    _ => Err(ToolError::rejected(format!(
                        "{name} must be a list of non-empty names"
                    ))),
                })
                .collect::<Result<Vec<_>, _>>()
                .map(Some),
            Some(_) => Err(ToolError::rejected(format!(
                "{name} must be a list of 1 to {} names",
                format::MAX_DEPTH
            ))),
        }
    }

    fn content(&mut self) -> Result<format::Payload, ToolError> {
        let value = match self.0.remove("content") {
            Some(v @ Value::Object(_)) => v,
            _ => return Err(ToolError::rejected("content must be a JSON object")),
        };
        // The line was already bounded by the transport; this is the same limit a file gets.
        let text = serde_json::to_string(&value)
            .map_err(|_| ToolError::rejected("content cannot be read"))?;
        if text.len() > MAX_PAYLOAD_BYTES {
            return Err(ToolError::rejected(format!(
                "content is over {MAX_PAYLOAD_BYTES} bytes"
            )));
        }
        Ok(format::parse(&text)?)
    }

    fn finish(self) -> Result<(), ToolError> {
        match self.0.keys().next() {
            None => Ok(()),
            Some(name) => Err(ToolError::rejected(format!(
                "unknown argument: {}",
                clean(name, 40)
            ))),
        }
    }
}

fn with_profile(profile: &SharedProfile, mut body: Map<String, Value>) -> Value {
    body.insert(
        "profile".into(),
        json!({ "id": profile.id, "name": clean(&profile.name, MAX_LABEL) }),
    );
    Value::Object(body)
}

fn object(value: Value) -> Map<String, Value> {
    match value {
        Value::Object(map) => map,
        _ => Map::new(),
    }
}

/// Runs one tool. `client` is the name the client gave when it connected.
pub fn call(
    config: &Config,
    client: &str,
    name: &str,
    arguments: Option<Map<String, Value>>,
) -> Result<Value, ToolError> {
    let mut args = Args::new(arguments);
    let result = match name {
        "get_format" => {
            args.finish()?;
            format_info::get_format()
        }
        "list_topics" => {
            let depth = args.number("max_depth", 1, 16)?.unwrap_or(16);
            args.finish()?;
            let (profile, db) = open_profile(config, Need::Read)?;
            let found = db.topic_paths(depth)?;
            let topics: Vec<Value> = found
                .topics
                .iter()
                .map(|t| {
                    json!({ "path": t.path, "notes": t.notes, "cards": t.cards, "questions": t.questions, "altered": t.altered })
                })
                .collect();
            with_profile(
                &profile,
                object(json!({ "topics": topics, "truncated": found.truncated })),
            )
        }
        "search_items" => {
            let query = args
                .string("query")?
                .ok_or_else(|| ToolError::rejected("query is required"))?;
            let within = args.path("topic")?;
            let limit = args
                .number("limit", 1, agent::MAX_RESULTS as u64)?
                .unwrap_or(10);
            args.finish()?;
            let (profile, db) = open_profile(config, Need::Read)?;
            let found = db.search_items(&query, within.as_deref(), limit)?;
            let results: Vec<Value> = found
                .hits
                .iter()
                .map(|h| {
                    json!({ "topic": h.topic, "type": h.kind, "key": h.key, "snippet": h.snippet, "altered": h.altered })
                })
                .collect();
            with_profile(
                &profile,
                object(json!({ "results": results, "truncated": found.truncated })),
            )
        }
        "validate_content" => {
            let options = ImportOptions {
                create_topics: args.boolean("create_topics")?,
                update_existing: args.boolean("update_existing")?,
            };
            let parsed = args.content();
            args.finish()?;
            let profile = resolve(config)?;
            let payload = match parsed {
                Ok(payload) => payload,
                Err(error) if error.code == "invalid_format" => {
                    return Ok(with_profile(&profile, invalid(error.details)));
                }
                Err(error) if error.code == "newer_format" => {
                    let problem = "version: only version 1 is supported".to_string();
                    return Ok(with_profile(&profile, invalid(vec![problem])));
                }
                Err(error) => return Err(error),
            };
            if let Err(Error::Invalid(list)) = check_agent_kinds(&payload) {
                return Ok(with_profile(&profile, invalid(list)));
            }
            // The preview reads what the profile holds (topics and keys), so with reading switched
            // off only the format is checked.
            if !profile.access.read {
                return Ok(with_profile(
                    &profile,
                    object(json!({
                        "valid": true,
                        "problems": [],
                        "checked_against_profile": false,
                        "topic_exists": false,
                        "would_add": 0,
                        "would_update": 0,
                        "would_leave_unchanged": 0,
                    })),
                ));
            }
            let db = open_with(&profile, Need::Read)?;
            let preview = db.preview_import(&payload, options)?;
            with_profile(
                &profile,
                object(json!({
                    "valid": preview.problems.is_empty(),
                    "problems": preview.problems.iter().map(|p| clean(p, MAX_PROBLEM)).collect::<Vec<_>>(),
                    "checked_against_profile": true,
                    "topic_exists": preview.topic_exists,
                    "would_add": preview.would_add,
                    "would_update": preview.would_update,
                    "would_leave_unchanged": preview.would_leave_unchanged,
                })),
            )
        }
        "import_content" => {
            let options = ImportOptions {
                create_topics: args.boolean("create_topics")?,
                update_existing: args.boolean("update_existing")?,
            };
            let payload = args.content().map_err(|error| {
                if error.code == "newer_format" {
                    ToolError {
                        message: "only version 1 of the format is supported; a later version needs a newer version of the app".into(),
                        ..error
                    }
                } else {
                    error
                }
            })?;
            args.finish()?;
            check_agent_kinds(&payload)?;
            let (profile, mut db) = open_profile(config, Need::Write)?;
            let outcome = db.import_payload(&payload, &source_for(client), options, unix_now());
            // With reading switched off, an answer must not tell what the profile holds: not which
            // keys or topics exist, not the kind of a stored item, not how many items were the same.
            let blind = !profile.access.read;
            let report = match outcome {
                Ok(report) => report,
                Err(Error::Io(_) | Error::Sql(_)) if blind => {
                    return Err(ToolError::rejected("nothing was imported"));
                }
                Err(Error::Rejected(_) | Error::MissingTopic { .. } | Error::ExistingKeys(_))
                    if blind =>
                {
                    return Err(ToolError::rejected(
                        "nothing was imported. Reading is switched off for agents in this profile, so the reason is not given",
                    ));
                }
                Err(error) => return Err(error.into()),
            };
            let body = if blind {
                json!({ "added": report.added, "updated": report.updated })
            } else {
                json!({
                    "added": report.added,
                    "updated": report.updated,
                    "unchanged": report.unchanged,
                    "duplicates": report.duplicates,
                })
            };
            with_profile(&profile, object(body))
        }
        _ => return Err(ToolError::rejected("unknown tool")),
    };
    if result.to_string().len() > MAX_RESPONSE_BYTES {
        return Err(ToolError::rejected("the answer is too large to return"));
    }
    Ok(result)
}

fn invalid(problems: Vec<String>) -> Map<String, Value> {
    object(json!({
        "valid": false,
        "problems": problems,
        "checked_against_profile": false,
        "topic_exists": false,
        "would_add": 0,
        "would_update": 0,
        "would_leave_unchanged": 0,
    }))
}
