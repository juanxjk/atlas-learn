//! Import format v1: the contract every upload must follow.

use std::collections::{BTreeMap, HashSet};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use unicode_normalization::UnicodeNormalization;

// Provisional limits: the design has not fixed these values yet.
/// Characters of a text field. A note's body is counted as written, highlight markers included: the
/// `==`, color and id of `==text=={blue id=k7f2m9qa}` count toward it. A highlight's own note is
/// kept in the database, not in the text (see `highlights`).
pub const MAX_TEXT: usize = 20_000;
pub const MAX_ITEMS: usize = 500;
pub const MAX_DEPTH: usize = 16;
/// Problems listed for one payload; the rest are only counted.
pub const MAX_ERRORS: usize = 100;
/// The refusals that another reply cannot fix on its own, recognized by [`crate::prompt::fix_request`].
pub(crate) const TWO_IMPORTS: &str = "the text holds more than one import; paste only one";
pub(crate) const ITEM_COUNT: &str = "needs 1 to";
/// Bytes of a whole payload, refused before it is parsed.
pub const MAX_PAYLOAD_BYTES: usize = 5_000_000;

// Code items. Sizes are in bytes of UTF-8.
pub const MAX_FILES: usize = 20;
pub const MAX_FILE_NAME: usize = 100;
pub const MAX_FILE_BYTES: usize = 100_000;
pub const MAX_CODE_BYTES: usize = 500_000;

// Coding challenges.
pub const MAX_TITLE: usize = 120;
pub const MAX_FUNCTION: usize = 40;
pub const MAX_STARTER: usize = 5_000;
pub const MAX_TESTS: usize = 50;
pub const MAX_ARGS: usize = 6;
/// Arrays or objects inside one another in a test value.
pub const MAX_NESTING: usize = 6;
/// Bytes of the arguments and expected value of one test, as JSON.
pub const MAX_TEST_BYTES: usize = 4_000;
/// The import format version this build reads and writes.
const VERSION: u32 = 1;

/// The largest whole number both Lua and JavaScript hold exactly.
const MAX_NUMBER: u64 = (1 << 53) - 1;
/// Words that cannot name a function in Lua or in JavaScript.
const RESERVED: &str = "and arguments async await break case catch class const continue \
    debugger default delete do else elseif end enum eval export extends false finally for \
    function goto if implements import in instanceof interface let local new nil not null or \
    package private protected public repeat return static super switch then this throw true \
    try typeof undefined until var void while with yield Infinity NaN";

/// Names the runner's interpreters already define. A test there keeps this complete.
const BUILTINS: &str = "AggregateError Array ArrayBuffer AsyncDisposableStack Atomics BigInt BigInt64Array \
    BigUint64Array Boolean DOMException DataView Date DisposableStack Error EvalError \
    FinalizationRegistry Float16Array Float32Array Float64Array Function Int16Array \
    Int32Array Int8Array InternalError Iterator JSON Map Math Number Object Promise Proxy \
    RangeError ReferenceError Reflect RegExp Set SharedArrayBuffer String SuppressedError \
    Symbol SyntaxError TypeError URIError Uint16Array Uint32Array Uint8Array \
    Uint8ClampedArray WeakMap WeakRef WeakSet assert atob btoa console constructor \
    coroutine decodeURI decodeURIComponent encodeURI encodeURIComponent error escape \
    getmetatable globalThis hasOwnProperty ipairs isFinite isNaN isPrototypeOf math next \
    pairs parseFloat parseInt pcall performance print propertyIsEnumerable queueMicrotask \
    rawequal rawget rawlen rawset select setmetatable string table toLocaleString toString \
    tonumber tostring type unescape utf8 valueOf xpcall";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Payload {
    pub version: u32,
    pub topic: Vec<String>,
    pub items: Vec<Item>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Item {
    Note {
        #[serde(skip_serializing_if = "Option::is_none")]
        key: Option<String>,
        #[serde(default)]
        tags: Vec<String>,
        title: String,
        body: String,
    },
    Card {
        #[serde(skip_serializing_if = "Option::is_none")]
        key: Option<String>,
        #[serde(default)]
        tags: Vec<String>,
        front: String,
        back: String,
    },
    MultipleChoice {
        #[serde(skip_serializing_if = "Option::is_none")]
        key: Option<String>,
        #[serde(default)]
        tags: Vec<String>,
        prompt: String,
        options: Vec<Choice>,
    },
    /// A function to write. Its tests are data, never code.
    Challenge {
        #[serde(skip_serializing_if = "Option::is_none")]
        key: Option<String>,
        #[serde(default)]
        tags: Vec<String>,
        title: String,
        prompt: String,
        difficulty: Difficulty,
        function: String,
        starter: Starter,
        #[serde(default)]
        compare: Compare,
        tests: Vec<TestCase>,
    },
    /// An Excalidraw drawing. `scene` is JSON text, checked and rewritten by [`crate::drawing`].
    Drawing {
        #[serde(skip_serializing_if = "Option::is_none")]
        key: Option<String>,
        #[serde(default)]
        tags: Vec<String>,
        title: String,
        scene: String,
    },
    /// Saved source files, to read and edit. Never drilled, and run only when the user asks: never on
    /// import or preview.
    Code {
        #[serde(skip_serializing_if = "Option::is_none")]
        key: Option<String>,
        #[serde(default)]
        tags: Vec<String>,
        title: String,
        #[serde(default)]
        description: String,
        files: Vec<CodeFile>,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CodeFile {
    /// A label, never a path: nothing is read or written on disk under it.
    pub name: String,
    pub content: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Difficulty {
    Easy,
    Medium,
    Hard,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Starter {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lua: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub javascript: Option<String>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Compare {
    #[default]
    Exact,
    /// The order of the outermost list does not matter.
    AnyOrder,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TestCase {
    pub args: Vec<Value>,
    pub expected: Value,
    /// Visible tests are the examples shown to the learner.
    #[serde(default)]
    pub hidden: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Choice {
    pub text: String,
    pub correct: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub explanation: Option<String>,
}

impl Item {
    pub fn kind(&self) -> &'static str {
        match self {
            Item::Note { .. } => "note",
            Item::Card { .. } => "card",
            Item::MultipleChoice { .. } => "multiple_choice",
            Item::Challenge { .. } => "challenge",
            Item::Drawing { .. } => "drawing",
            Item::Code { .. } => "code",
        }
    }

    pub fn key(&self) -> Option<&str> {
        match self {
            Item::Note { key, .. }
            | Item::Card { key, .. }
            | Item::MultipleChoice { key, .. }
            | Item::Challenge { key, .. }
            | Item::Drawing { key, .. }
            | Item::Code { key, .. } => key.as_deref(),
        }
    }
}

/// Most fenced blocks and top-level objects tried when looking for the JSON in a reply.
const MAX_CANDIDATES: usize = 16;

/// Finds the JSON of an import inside text pasted from a chat: the text itself, a fenced
/// code block, or an object with words around it. Only the surrounding text is dropped;
/// the result still goes through `parse`, like every import.
///
/// Candidates are tried in one pass over the text: the whole text if it starts with `{`,
/// fenced blocks (tagged `json` first), then top-level `{"...}` spans (found with a scan
/// that respects strings, so an inner `{` never restarts it). The one with a `"version"`
/// key wins; two of them are refused rather than guessed. The whole text or a fenced block
/// that is valid JSON without `"version"` is still returned when nothing better exists, so
/// `parse` can name the missing field. A span counts only when it is not followed by more
/// JSON (`,`, `]`, `}` or `"`), so a reply whose braces close too early is refused rather
/// than imported in part.
pub fn extract(text: &str) -> crate::Result<&str> {
    if text.len() > MAX_PAYLOAD_BYTES {
        return Err(crate::Error::Invalid(vec![format!(
            "the content is larger than {MAX_PAYLOAD_BYTES} bytes; split it into several imports"
        )]));
    }
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let whole = text.trim();
    let fences = fenced_blocks(text);
    let spans = object_spans(text);

    // (candidate, may be returned without a "version" key)
    let mut candidates: Vec<(&str, bool)> = Vec::new();
    if whole.starts_with('{') {
        candidates.push((whole, true));
    }
    candidates.extend(fences.iter().filter(|f| f.json).map(|f| (f.body, true)));
    candidates.extend(fences.iter().filter(|f| !f.json).map(|f| (f.body, true)));
    candidates.extend(spans.iter().map(|span| (*span, false)));

    let mut seen: Vec<&str> = Vec::new();
    let mut valid: Vec<&str> = Vec::new();
    let mut versioned: Vec<&str> = Vec::new();
    for (c, loose) in candidates.iter().map(|(c, loose)| (c.trim(), *loose)) {
        if c.is_empty() || seen.contains(&c) {
            continue;
        }
        seen.push(c);
        // Only the keys are read, so a huge array is checked without being built in memory.
        if let Ok(keys) = serde_json::from_str::<BTreeMap<String, serde::de::IgnoredAny>>(c) {
            if keys.contains_key("version") {
                versioned.push(c);
            } else if loose {
                valid.push(c);
            }
        }
    }
    match (versioned.as_slice(), valid.first()) {
        ([one], _) => Ok(one),
        ([], Some(first)) => Ok(first),
        ([], None) => {
            // Point at the most likely attempt: the text itself, a json block, a span.
            let at = (whole.starts_with('{').then_some(whole))
                .or_else(|| fences.iter().find(|f| f.json).map(|f| f.body))
                .or_else(|| spans.first().copied())
                .or_else(|| fences.first().map(|f| f.body))
                .unwrap_or(whole);
            Err(not_json(text, at))
        }
        _ => Err(crate::Error::Invalid(vec![TWO_IMPORTS.to_string()])),
    }
}

struct Fence<'a> {
    json: bool,
    body: &'a str,
}

/// Whether a note's text holds a fenced block, which may be code that can be run.
pub(crate) fn has_code(text: &str) -> bool {
    // The first reads fences as `extract` does; the second also finds them in quotes and lists.
    !fenced_blocks(text).is_empty() || crate::highlights::has_fence(text)
}

/// Fenced code blocks: a line of three or more backticks (or tildes) opens one and a line
/// of at least as many of the same mark closes it. A mark in the middle of a line is not a
/// fence, so backticks inside a JSON string never count. An unclosed block runs to the end.
fn fenced_blocks(text: &str) -> Vec<Fence<'_>> {
    let mut out = Vec::new();
    let mut open: Option<(char, usize, bool, usize)> = None; // mark, length, json, body start
    let mut at = 0;
    for line in text.split_inclusive('\n') {
        let start = at;
        at += line.len();
        let body = line.trim_end_matches(['\n', '\r']);
        let indent = body.len() - body.trim_start_matches(' ').len();
        let rest = &body[indent..];
        let Some(mark) = rest.chars().next().filter(|c| matches!(c, '`' | '~')) else {
            continue;
        };
        if indent > 3 {
            continue;
        }
        let run = rest.chars().take_while(|c| *c == mark).count();
        if run < 3 {
            continue;
        }
        let after = rest[run..].trim();
        match open {
            None => {
                if mark == '`' && after.contains('`') {
                    continue;
                }
                open = Some((mark, run, after.eq_ignore_ascii_case("json"), at));
            }
            Some((m, len, json, from)) => {
                if mark == m && run >= len && after.is_empty() {
                    out.push(Fence {
                        json,
                        body: &text[from..start],
                    });
                    open = None;
                    if out.len() == MAX_CANDIDATES {
                        return out;
                    }
                }
            }
        }
    }
    if let Some((_, _, json, from)) = open {
        out.push(Fence {
            json,
            body: &text[from..],
        });
    }
    out
}

/// Top-level `{"...}` spans, found in one pass that skips strings and escapes. A brace or
/// quote left open in the words around the JSON can swallow it; the error then points there.
/// Only a brace followed by a quote starts a span, so a placeholder such as `{topic}` is not
/// one, and a span followed by more JSON is dropped. An object that never closes runs to the
/// end of the text, so the error can point into it.
fn object_spans(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let (mut depth, mut from, mut in_string, mut escaped) = (0usize, 0, false, false);
    fn push<'a>(span: &'a str, rest: &str, out: &mut Vec<&'a str>) -> bool {
        let opens = span[1..].trim_start().starts_with('"');
        let more = rest.trim_start().starts_with([',', ']', '}', '"']);
        if opens && !more {
            out.push(span);
        }
        out.len() == MAX_CANDIDATES
    }
    for (i, c) in text.char_indices() {
        if in_string {
            match (escaped, c) {
                (true, _) => escaped = false,
                (false, '\\') => escaped = true,
                (false, '"') => in_string = false,
                _ => {}
            }
            continue;
        }
        match c {
            '"' if depth > 0 => in_string = true,
            '{' => {
                if depth == 0 {
                    from = i;
                }
                depth += 1;
            }
            '}' if depth > 0 => {
                depth -= 1;
                if depth == 0 && push(&text[from..=i], &text[i + 1..], &mut out) {
                    return out;
                }
            }
            _ => {}
        }
    }
    if depth > 0 {
        push(&text[from..], "", &mut out);
    }
    out
}

/// The error for text with no usable JSON. The position counts characters from the start
/// of the whole paste, not of the candidate.
fn not_json(text: &str, candidate: &str) -> crate::Error {
    let err = serde_json::from_str::<serde_json::Value>(candidate).err();
    let offset = (candidate.as_ptr() as usize).saturating_sub(text.as_ptr() as usize);
    let offset = if offset <= text.len() { offset } else { 0 };
    let inside = err.as_ref().map_or(0, |e| {
        let line_start: usize = candidate
            .split_inclusive('\n')
            .take(e.line().saturating_sub(1))
            .map(str::len)
            .sum();
        let line = &candidate[line_start..];
        let column_bytes = e.column().saturating_sub(1).min(line.len());
        line_start + column_bytes
    });
    let at = (offset + inside).min(text.len());
    let at = (0..=at)
        .rev()
        .find(|i| text.is_char_boundary(*i))
        .unwrap_or(0);
    let before = &text[..at];
    let line = before.matches('\n').count() + 1;
    let column = before.rsplit('\n').next().map_or(0, |l| l.chars().count()) + 1;
    let escape_error = err
        .as_ref()
        .is_some_and(|e| e.to_string().starts_with("invalid escape"));
    let copied_from_chat = candidate.contains("&#x20;")
        || candidate.contains("\\\n")
        || candidate.contains("\\\r\n")
        || (escape_error
            && ["\\*", "\\_", "\\[", "\\]", "\\#"]
                .iter()
                .any(|escape| candidate.contains(escape)));
    crate::Error::NotJson {
        line,
        column,
        copied_from_chat,
    }
}

/// Read before the strict types: a newer version may have fields and item types this one does not
/// know, and it has to be told apart from a mistake in this version's format.
fn refuse_newer(json: &str) -> crate::Result<()> {
    #[derive(Deserialize)]
    struct Probe {
        version: Option<serde_json::Value>,
    }
    // Anything that cannot be probed is left to the strict reading, which says what is wrong.
    let found = serde_json::from_str::<Probe>(json)
        .ok()
        .and_then(|p| p.version)
        .and_then(|v| v.as_u64());
    match found {
        Some(n) if n > u64::from(VERSION) => Err(crate::Error::NewerFormat(n)),
        _ => Ok(()),
    }
}

/// Parses and validates a payload, reporting every problem found.
pub fn parse(json: &str) -> crate::Result<Payload> {
    if json.len() > MAX_PAYLOAD_BYTES {
        return Err(crate::Error::Invalid(vec![format!(
            "the content is larger than {MAX_PAYLOAD_BYTES} bytes; split it into several imports"
        )]));
    }
    refuse_newer(json)?;
    let mut payload: Payload =
        serde_json::from_str(json).map_err(|e| crate::Error::Invalid(vec![e.to_string()]))?;
    let mut check = Check::default();

    if payload.version != VERSION {
        check.fail("version", "only version 1 is supported");
    }
    if payload.topic.is_empty() || payload.topic.len() > MAX_DEPTH {
        check.fail("topic", &format!("needs 1 to {MAX_DEPTH} names"));
    }
    for (i, name) in payload.topic.iter_mut().enumerate() {
        check.text(&format!("topic[{i}]"), name);
        *name = name.trim().to_string();
    }
    if payload.items.is_empty() || payload.items.len() > MAX_ITEMS {
        check.fail("items", &format!("{ITEM_COUNT} {MAX_ITEMS} items"));
    }

    let mut keys = HashSet::new();
    for (i, item) in payload.items.iter_mut().enumerate() {
        let at = format!("items[{i}]");
        let (key, tags) = match item {
            Item::Note {
                key,
                tags,
                title,
                body,
            } => {
                check.text(&format!("{at}.title"), title);
                check.text(&format!("{at}.body"), body);
                (key, tags)
            }
            Item::Card {
                key,
                tags,
                front,
                back,
            } => {
                check.text(&format!("{at}.front"), front);
                check.text(&format!("{at}.back"), back);
                (key, tags)
            }
            Item::MultipleChoice {
                key,
                tags,
                prompt,
                options,
            } => {
                check.text(&format!("{at}.prompt"), prompt);
                if !(2..=6).contains(&options.len()) {
                    check.fail(&format!("{at}.options"), "needs 2 to 6 options");
                }
                if options.iter().filter(|o| o.correct).count() != 1 {
                    check.fail(&format!("{at}.options"), "needs exactly one correct option");
                }
                for (j, option) in options.iter_mut().enumerate() {
                    let at = format!("{at}.options[{j}]");
                    check.text(&format!("{at}.text"), &mut option.text);
                    match &mut option.explanation {
                        Some(text) => check.text(&format!("{at}.explanation"), text),
                        None if !option.correct => {
                            check.fail(&at, "a wrong option needs an explanation")
                        }
                        None => {}
                    }
                }
                (key, tags)
            }
            Item::Challenge {
                key,
                tags,
                title,
                prompt,
                difficulty: _,
                function,
                starter,
                compare: _,
                tests,
            } => {
                check.text(&format!("{at}.title"), title);
                if title.chars().count() > MAX_TITLE {
                    check.fail(&format!("{at}.title"), "is too long");
                }
                check.text(&format!("{at}.prompt"), prompt);
                check.function(&format!("{at}.function"), function);
                check.starter(&format!("{at}.starter"), starter, function);
                check.tests(&format!("{at}.tests"), tests);
                (key, tags)
            }
            Item::Drawing {
                key,
                tags,
                title,
                scene,
            } => {
                check.text(&format!("{at}.title"), title);
                if title.chars().count() > MAX_TITLE {
                    check.fail(&format!("{at}.title"), "is too long");
                }
                check.scene(&format!("{at}.scene"), scene);
                (key, tags)
            }
            Item::Code {
                key,
                tags,
                title,
                description,
                files,
            } => {
                check.text(&format!("{at}.title"), title);
                if title.chars().count() > MAX_TITLE {
                    check.fail(&format!("{at}.title"), "is too long");
                }
                check.characters(&format!("{at}.description"), description);
                if description.chars().count() > MAX_TEXT {
                    check.fail(&format!("{at}.description"), "is too long");
                }
                check.files(&format!("{at}.files"), files);
                (key, tags)
            }
        };
        for (j, tag) in tags.iter_mut().enumerate() {
            check.text(&format!("{at}.tags[{j}]"), tag);
        }
        if let Some(key) = key {
            check.text(&format!("{at}.key"), key);
            if !keys.insert(key.clone()) {
                check.fail(
                    &format!("{at}.key"),
                    "repeats a key used earlier in this file",
                );
            }
        }
    }

    check.finish(payload)
}

/// A topic name under the same rules as in an import.
pub fn topic_name(name: &str) -> crate::Result<String> {
    let mut check = Check::default();
    let mut value = name.to_string();
    check.text("name", &mut value);
    let name = value.trim().to_string();
    check.finish(name)
}

/// Invisible formatting characters (Unicode category Cf): zero-width spaces and joiners, direction
/// marks and isolates, the byte order mark, soft hyphens, tags and the like.
pub fn invisible(c: char) -> bool {
    matches!(
        c,
        '\u{ad}'
            | '\u{600}'..='\u{605}'
            | '\u{61c}'
            | '\u{6dd}'
            | '\u{70f}'
            | '\u{890}'..='\u{891}'
            | '\u{8e2}'
            | '\u{180e}'
            | '\u{200b}'..='\u{200f}'
            | '\u{202a}'..='\u{202e}'
            | '\u{2060}'..='\u{2064}'
            | '\u{2066}'..='\u{206f}'
            | '\u{feff}'
            | '\u{fff9}'..='\u{fffb}'
            | '\u{110bd}'
            | '\u{110cd}'
            | '\u{13430}'..='\u{1343f}'
            | '\u{1bca0}'..='\u{1bca3}'
            | '\u{1d173}'..='\u{1d17a}'
            | '\u{e0001}'
            | '\u{e0020}'..='\u{e007f}'
    )
}

fn has_control(value: &str, allowed: &[char]) -> bool {
    value
        .chars()
        .any(|c| c.is_control() && !allowed.contains(&c))
}

#[derive(Default)]
struct Check {
    errors: Vec<String>,
    /// Problems found after the list was full.
    more: usize,
}

impl Check {
    fn fail(&mut self, at: &str, why: &str) {
        if self.errors.len() < MAX_ERRORS {
            self.errors.push(format!("{at}: {why}"));
        } else {
            self.more += 1;
        }
    }

    fn finish<T>(mut self, value: T) -> crate::Result<T> {
        if self.errors.is_empty() {
            return Ok(value);
        }
        if self.more > 0 {
            self.errors.push(format!("and {} more", self.more));
        }
        Err(crate::Error::Invalid(self.errors))
    }

    /// Normalizes to NFC and rejects empty, oversized or control-character text.
    fn text(&mut self, at: &str, value: &mut String) {
        self.characters(at, value);
        if value.trim().is_empty() {
            self.fail(at, "must not be empty");
        }
        if value.chars().count() > MAX_TEXT {
            self.fail(at, "is too long");
        }
    }

    /// Normalizes to NFC and rejects control characters.
    fn characters(&mut self, at: &str, value: &mut String) {
        *value = value.nfc().collect();
        if has_control(value, &['\n', '\r', '\t']) {
            self.fail(
                at,
                "contains a control character (double each backslash in formulas)",
            );
        }
    }

    /// Replaces the scene with its cleaned form, or reports what is wrong with it.
    fn scene(&mut self, at: &str, scene: &mut String) {
        match crate::drawing::clean(scene) {
            Ok(clean) => *scene = clean,
            Err(problems) => {
                for why in problems {
                    self.fail(at, &why);
                }
            }
        }
    }

    fn files(&mut self, at: &str, files: &mut [CodeFile]) {
        if files.is_empty() || files.len() > MAX_FILES {
            self.fail(at, &format!("needs 1 to {MAX_FILES} files"));
            return;
        }
        let mut names = HashSet::new();
        let mut total = 0;
        for (i, file) in files.iter_mut().enumerate() {
            let at = format!("{at}[{i}]");
            self.file_name(&format!("{at}.name"), &mut file.name);
            // Names that differ only in case would clash on some disks.
            if !names.insert(file.name.to_lowercase()) {
                self.fail(&format!("{at}.name"), "repeats the name of another file");
            }
            // Kept as written: normalizing would change what the code does.
            // Form feeds separate pages in some source files.
            if has_control(&file.content, &['\n', '\r', '\t', '\u{c}']) {
                self.fail(&format!("{at}.content"), "contains a control character");
            }
            if file.content.len() > MAX_FILE_BYTES {
                self.fail(
                    &format!("{at}.content"),
                    &format!("is larger than {MAX_FILE_BYTES} bytes"),
                );
            }
            total += file.content.len();
        }
        if total > MAX_CODE_BYTES {
            self.fail(
                at,
                &format!("hold more than {MAX_CODE_BYTES} bytes together"),
            );
        }
    }

    /// A plain label that cannot be read as a path or disguise itself.
    fn file_name(&mut self, at: &str, name: &mut String) {
        *name = name.nfc().collect();
        if name.is_empty() || name.trim() != name {
            self.fail(at, "must not be empty or start or end with a space");
        }
        if name.chars().count() > MAX_FILE_NAME {
            self.fail(at, "is too long");
        }
        // Without separators, only these two names mean a folder.
        if name.contains(['/', '\\']) || name == "." || name == ".." {
            self.fail(at, "must be a file name, without / or \\, and not . or ..");
        }
        // Line and direction controls can make a name look like another.
        if name
            .chars()
            .any(|c| c.is_control() || matches!(c, '\u{2028}' | '\u{2029}'))
        {
            self.fail(at, "contains a control character");
        }
        // So can characters that show nothing, such as a zero-width space.
        if name.chars().any(invisible) {
            self.fail(at, "contains an invisible formatting character");
        }
    }

    fn function(&mut self, at: &str, name: &str) {
        let shaped = name.starts_with(|c: char| c.is_ascii_alphabetic())
            && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
            && name.len() <= MAX_FUNCTION;
        if !shaped {
            self.fail(
                at,
                &format!("needs letters, digits or _, a letter first, {MAX_FUNCTION} at most"),
            );
        } else if RESERVED.split_whitespace().any(|word| word == name) {
            self.fail(at, "is a reserved word in Lua or JavaScript");
        } else if BUILTINS.split_whitespace().any(|word| word == name) {
            self.fail(at, "is a built-in name in Lua or JavaScript");
        }
    }

    fn starter(&mut self, at: &str, starter: &mut Starter, function: &str) {
        if starter.lua.is_none() && starter.javascript.is_none() {
            self.fail(at, "needs lua, javascript or both");
        }
        for (language, code) in [
            ("lua", &mut starter.lua),
            ("javascript", &mut starter.javascript),
        ] {
            let Some(code) = code else { continue };
            let at = format!("{at}.{language}");
            self.text(&at, code);
            if code.chars().count() > MAX_STARTER {
                self.fail(&at, "is too long");
            }
            if !code.contains(function) {
                self.fail(&at, "must define the function");
            }
        }
    }

    fn tests(&mut self, at: &str, tests: &mut [TestCase]) {
        if tests.is_empty() || tests.len() > MAX_TESTS {
            self.fail(at, &format!("needs 1 to {MAX_TESTS} tests"));
            return;
        }
        if tests.iter().all(|t| t.hidden) {
            self.fail(at, "needs at least one test that is not hidden");
        }
        let arity = tests[0].args.len();
        for (i, test) in tests.iter_mut().enumerate() {
            let at = format!("{at}[{i}]");
            if !(1..=MAX_ARGS).contains(&test.args.len()) {
                self.fail(
                    &format!("{at}.args"),
                    &format!("needs 1 to {MAX_ARGS} values"),
                );
                // Too many values are not walked: there may be millions.
                if test.args.len() > MAX_ARGS {
                    return;
                }
            } else if test.args.len() != arity {
                self.fail(
                    &format!("{at}.args"),
                    "every test needs the same number of values",
                );
            }
            for (j, value) in test.args.iter_mut().enumerate() {
                self.value(&format!("{at}.args[{j}]"), value, 0);
            }
            self.value(&format!("{at}.expected"), &mut test.expected, 0);
            let args: usize = test.args.iter().map(json_length).sum();
            if args + json_length(&test.expected) > MAX_TEST_BYTES {
                self.fail(&at, "is too large");
            }
        }
    }

    /// A test value that means the same in Lua and JavaScript. `depth` counts the
    /// arrays and objects around it.
    fn value(&mut self, at: &str, value: &mut Value, depth: usize) {
        match value {
            Value::Null if depth > 0 => self.fail(at, "null cannot be inside an array or object"),
            Value::Null | Value::Bool(_) => {}
            Value::Number(n) => {
                let fits = match (n.as_u64(), n.as_i64()) {
                    (Some(n), _) => n <= MAX_NUMBER,
                    (_, Some(n)) => n.unsigned_abs() <= MAX_NUMBER,
                    _ => n.as_f64().is_some_and(|n| n.abs() <= MAX_NUMBER as f64),
                };
                if !fits {
                    self.fail(at, "is a number too large to compare exactly");
                }
            }
            Value::String(text) => self.characters(at, text),
            Value::Array(_) | Value::Object(_) if depth >= MAX_NESTING => {
                self.fail(at, "is nested too deeply")
            }
            Value::Array(list) => {
                for item in list {
                    self.value(at, item, depth + 1);
                }
            }
            Value::Object(map) => {
                let mut clean = serde_json::Map::new();
                for (mut name, mut item) in std::mem::take(map) {
                    self.characters(at, &mut name);
                    if reserved_name(&name) {
                        self.fail(at, "uses a reserved name inside an object");
                    }
                    self.value(at, &mut item, depth + 1);
                    if clean.insert(name, item).is_some() {
                        self.fail(at, "repeats a name inside an object");
                    }
                }
                *map = clean;
            }
        }
    }
}

/// serde_json reads an object starting with such a name as something else. Stored names are
/// sorted, which puts it first, so what holds one could not be read again.
pub(crate) fn reserved_name(name: &str) -> bool {
    name.starts_with("$serde_json::private::")
}

fn json_length(value: &Value) -> usize {
    value.to_string().len()
}
