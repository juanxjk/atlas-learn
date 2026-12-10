//! Excalidraw scenes: checked, cleaned and re-written the same way for every entry point.
//!
//! A scene is data for a canvas. Nothing here (or in the app) runs it, loads anything it names,
//! or opens a link in it. Images, embedded pages, links and files are refused.

use serde_json::{Map, Value};
use unicode_normalization::UnicodeNormalization;

/// Bytes of one scene as text.
pub const MAX_SCENE_BYTES: usize = 1_000_000;
/// Elements kept in one scene. Deleted ones are dropped first.
pub const MAX_ELEMENTS: usize = 5_000;
/// Points of one freehand stroke, and of all strokes together.
pub const MAX_POINTS: usize = 10_000;
pub const MAX_TOTAL_POINTS: usize = 100_000;
/// Largest absolute coordinate or size.
pub const MAX_COORDINATE: f64 = 1_000_000.0;
/// Characters of one text in a scene.
pub const MAX_ELEMENT_TEXT: usize = 20_000;
/// Range of `strokeWidth`. The editor offers 1, 2 and 4.
pub const STROKE_WIDTH: (f64, f64) = (0.5, 32.0);
/// Range of `fontSize`.
pub const FONT_SIZE: (f64, f64) = (1.0, 1000.0);
/// Range of `roughness`. The editor offers 0, 1 and 2.
pub const ROUGHNESS: (f64, f64) = (0.0, 2.0);
/// Range of `opacity`, in percent.
pub const OPACITY: (f64, f64) = (0.0, 100.0);
/// Most work all patterned fills of a scene may take together.
///
/// A hatched fill draws a line about every `4 * strokeWidth` pixels, so its work grows with
/// `width * height / (4 * strokeWidth)`. Cross-hatch and zigzag draw about twice as much and
/// count double. A `solid` fill is one path and a `transparent` (or missing) background draws no
/// fill, so neither counts. A missing `fillStyle` counts as hachure and a missing `strokeWidth`
/// as the smallest allowed, so nothing left out costs less than it could. The limit leaves room
/// for several hundred filled shapes of 1000 by 1000 at the thinnest stroke.
pub const MAX_FILL_COST: f64 = 200_000_000.0;

const FILL_STYLES: [&str; 4] = ["solid", "hachure", "cross-hatch", "zigzag"];
const STROKE_STYLES: [&str; 3] = ["solid", "dashed", "dotted"];
/// Types whose background is painted with the fill pattern.
const FILLED: [&str; 5] = ["rectangle", "diamond", "ellipse", "line", "freedraw"];

/// `magicframe` belongs to Excalidraw's AI feature, and `image`, `embeddable` and `iframe` load
/// content from elsewhere, so none of them is listed.
const TYPES: [&str; 8] = [
    "rectangle",
    "diamond",
    "ellipse",
    "arrow",
    "line",
    "freedraw",
    "text",
    "frame",
];

/// Keys of an element that are never kept.
const DROPPED: [&str; 2] = ["customData", "link"];

/// Keys every element of Excalidraw 0.18.1 has (`_ExcalidrawElementBase` in its types), less
/// `link` and `customData`. Any key not listed here or in [`own_keys`] is dropped, so a scene
/// carries only what the editor itself writes. Legacy keys that the editor would migrate
/// (`strokeSharpness`, `boundElementIds`, `font`) are dropped too: `font` would set a size
/// without the `fontSize` check.
const BASE_KEYS: [&str; 25] = [
    "id",
    "type",
    "x",
    "y",
    "width",
    "height",
    "angle",
    "strokeColor",
    "backgroundColor",
    "fillStyle",
    "strokeWidth",
    "strokeStyle",
    "roughness",
    "opacity",
    "roundness",
    "seed",
    "version",
    "versionNonce",
    "index",
    "isDeleted",
    "groupIds",
    "frameId",
    "boundElements",
    "updated",
    "locked",
];

/// Keys only one type of element has, from the same types.
fn own_keys(kind: &str) -> &'static [&'static str] {
    match kind {
        "text" => &[
            "fontSize",
            "fontFamily",
            "text",
            "textAlign",
            "verticalAlign",
            "containerId",
            "originalText",
            "autoResize",
            "lineHeight",
        ],
        "line" => &[
            "points",
            "lastCommittedPoint",
            "startBinding",
            "endBinding",
            "startArrowhead",
            "endArrowhead",
        ],
        "arrow" => &[
            "points",
            "lastCommittedPoint",
            "startBinding",
            "endBinding",
            "startArrowhead",
            "endArrowhead",
            "elbowed",
            "fixedSegments",
            "startIsSpecial",
            "endIsSpecial",
        ],
        "freedraw" => &[
            "points",
            "pressures",
            "simulatePressure",
            "lastCommittedPoint",
        ],
        "frame" => &["name"],
        _ => &[],
    }
}

/// Fields that hold text written by the reader: a text's words and a frame's name.
const TEXT_KEYS: [&str; 3] = ["text", "originalText", "name"];

/// Characters of a key at any depth of an element.
const MAX_KEY: usize = 100;

/// The scene as stored: only `elements` and the two page settings that are kept.
pub fn clean(scene: &str) -> Result<String, Vec<String>> {
    if scene.len() > MAX_SCENE_BYTES {
        return Err(vec![format!("is over {MAX_SCENE_BYTES} bytes")]);
    }
    let value: Value =
        serde_json::from_str(scene).map_err(|e| vec![format!("is not JSON: {e}")])?;
    let Value::Object(mut root) = value else {
        return Err(vec!["must be an object".into()]);
    };
    let mut problems = Vec::new();

    for name in root.keys() {
        if !matches!(name.as_str(), "elements" | "appState" | "files") {
            problems.push(format!("has an unknown field \"{}\"", clip(name)));
        }
    }
    match root.remove("files") {
        None | Some(Value::Null) => {}
        Some(Value::Object(files)) if files.is_empty() => {}
        Some(_) => problems.push("files: images are not supported".into()),
    }

    let Some(Value::Array(elements)) = root.remove("elements") else {
        problems.push("elements: needs a list".into());
        return Err(problems);
    };
    // Counting first keeps a huge list from being walked.
    let live = elements
        .iter()
        .filter(|e| e.get("isDeleted") != Some(&Value::Bool(true)))
        .count();
    if live > MAX_ELEMENTS {
        problems.push(format!("elements: needs {MAX_ELEMENTS} at most"));
        return Err(problems);
    }

    let mut kept = Vec::with_capacity(live);
    let mut totals = Totals::default();
    for (i, element) in elements.into_iter().enumerate() {
        if element.get("isDeleted") == Some(&Value::Bool(true)) {
            continue;
        }
        match element_clean(element, &mut totals) {
            Ok(element) => kept.push(Value::Object(element)),
            Err(why) => {
                if problems.len() < 20 {
                    problems.push(format!("elements[{i}]: {why}"));
                }
            }
        }
    }

    let mut app = Map::new();
    app.insert("viewBackgroundColor".into(), Value::from("#ffffff"));
    app.insert("gridSize".into(), Value::Null);
    match root.remove("appState") {
        None | Some(Value::Null) => {}
        Some(Value::Object(state)) => {
            if let Some(color) = state.get("viewBackgroundColor") {
                match color.as_str() {
                    Some(c) if color_ok(c) => {
                        app.insert("viewBackgroundColor".into(), color.clone());
                    }
                    _ => problems.push(
                        "appState.viewBackgroundColor: needs #rgb, #rrggbb or transparent".into(),
                    ),
                }
            }
            match state.get("gridSize") {
                None | Some(Value::Null) => {}
                Some(Value::Number(n)) if n.as_u64().is_some_and(|n| (1..=1000).contains(&n)) => {
                    app.insert("gridSize".into(), Value::Number(n.clone()));
                }
                Some(_) => problems
                    .push("appState.gridSize: needs a whole number from 1 to 1000 or null".into()),
            }
        }
        Some(_) => problems.push("appState: must be an object".into()),
    }

    if !problems.is_empty() {
        return Err(problems);
    }
    let mut out = Map::new();
    out.insert("elements".into(), Value::Array(kept));
    out.insert("appState".into(), Value::Object(app));
    let text = Value::Object(out).to_string();
    if text.len() > MAX_SCENE_BYTES {
        return Err(vec![format!("is over {MAX_SCENE_BYTES} bytes")]);
    }
    Ok(text)
}

/// What the scene has used so far of the limits shared by all its elements.
#[derive(Default)]
struct Totals {
    points: usize,
    fill: f64,
}

fn id_ok(id: &str) -> bool {
    (1..=200).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// A number field, if present, must lie in `range`.
fn in_range(map: &Map<String, Value>, key: &str, (low, high): (f64, f64)) -> Result<(), String> {
    match map.get(key) {
        None => Ok(()),
        Some(value) => match value.as_f64() {
            Some(n) if (low..=high).contains(&n) => Ok(()),
            _ => Err(format!("{key} must be a number from {low} to {high}")),
        },
    }
}

/// A text field, if present, must be one of `allowed`.
fn one_of(map: &Map<String, Value>, key: &str, allowed: &[&str]) -> Result<(), String> {
    match map.get(key) {
        None => Ok(()),
        Some(Value::String(s)) if allowed.contains(&s.as_str()) => Ok(()),
        Some(_) => Err(format!("{key} must be one of {}", allowed.join(", "))),
    }
}

fn element_clean(element: Value, totals: &mut Totals) -> Result<Map<String, Value>, String> {
    let Value::Object(mut map) = element else {
        return Err("must be an object".into());
    };
    let kind = map
        .get("type")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    if !TYPES.contains(&kind.as_str()) {
        return Err(format!("type \"{}\" is not supported", clip(&kind)));
    }
    match map.get("id") {
        Some(Value::String(id)) if id_ok(id) => {}
        _ => return Err("needs an id of 1 to 200 letters, digits, _ or -".into()),
    }
    one_of(&map, "fillStyle", &FILL_STYLES)?;
    one_of(&map, "strokeStyle", &STROKE_STYLES)?;
    in_range(&map, "strokeWidth", STROKE_WIDTH)?;
    in_range(&map, "roughness", ROUGHNESS)?;
    in_range(&map, "opacity", OPACITY)?;
    in_range(&map, "fontSize", FONT_SIZE)?;
    for key in ["strokeColor", "backgroundColor"] {
        match map.get(key) {
            None => {}
            Some(Value::String(c)) if color_ok(c) => {}
            Some(_) => return Err(format!("{key} needs #rgb, #rrggbb or transparent")),
        }
    }
    match map.get("link") {
        None | Some(Value::Null) => {}
        Some(_) => return Err("links are not supported".into()),
    }
    for key in DROPPED {
        map.remove(key);
    }
    let own = own_keys(&kind);
    map.retain(|key, _| BASE_KEYS.contains(&key.as_str()) || own.contains(&key.as_str()));
    for key in ["x", "y", "width", "height"] {
        if let Some(value) = map.get(key) {
            match value.as_f64() {
                Some(n) if n.abs() <= MAX_COORDINATE => {}
                _ => return Err(format!("{key} must be a number within {MAX_COORDINATE}")),
            }
        }
    }
    let fill = fill_cost(&kind, &map);
    totals.fill += fill;
    if totals.fill > MAX_FILL_COST {
        return Err(format!(
            "the scene's patterned fills are too large to draw (limit {MAX_FILL_COST}); \
             use a solid fill, a thicker stroke or smaller shapes"
        ));
    }
    if let Some(points) = map.get("points") {
        let Value::Array(points) = points else {
            return Err("points must be a list".into());
        };
        if points.len() > MAX_POINTS {
            return Err(format!("has more than {MAX_POINTS} points"));
        }
        totals.points += points.len();
        if totals.points > MAX_TOTAL_POINTS {
            return Err(format!("the scene has more than {MAX_TOTAL_POINTS} points"));
        }
        for point in points {
            let ok = point.as_array().is_some_and(|p| {
                p.len() >= 2
                    && p.iter()
                        .take(2)
                        .all(|n| n.as_f64().is_some_and(|n| n.abs() <= MAX_COORDINATE))
            });
            if !ok {
                return Err("a point must be two numbers within range".into());
            }
        }
    }
    // Text the reader typed or pasted loses stray control characters rather than the whole
    // scene being refused. Anywhere else (ids, names of fields, colors, references) they still
    // refuse it.
    for key in TEXT_KEYS {
        if let Some(Value::String(text)) = map.get_mut(key) {
            text.retain(|c| !c.is_control() || matches!(c, '\n' | '\r' | '\t'));
        }
    }
    let mut value = Value::Object(map);
    strings_clean(&mut value, 0)?;
    let Value::Object(map) = value else {
        unreachable!()
    };
    Ok(map)
}

/// Normalizes every string to NFC and refuses control characters and over-long texts.
fn strings_clean(value: &mut Value, depth: usize) -> Result<(), String> {
    if depth > 8 {
        return Err("is nested too deeply".into());
    }
    match value {
        Value::String(text) => {
            *text = text.nfc().collect();
            if text.chars().count() > MAX_ELEMENT_TEXT {
                return Err("has a text that is too long".into());
            }
            if text
                .chars()
                .any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t'))
            {
                return Err("has a control character".into());
            }
        }
        Value::Array(list) => list
            .iter_mut()
            .try_for_each(|v| strings_clean(v, depth + 1))?,
        // Keys follow the same rules as values, and are rebuilt so two keys that become the same
        // once normalized are caught.
        Value::Object(map) => {
            for (key, mut v) in std::mem::take(map) {
                if key.chars().any(char::is_control) {
                    return Err("has a control character in a field name".into());
                }
                let key: String = key.nfc().collect();
                if key.chars().count() > MAX_KEY {
                    return Err("has a field name that is too long".into());
                }
                strings_clean(&mut v, depth + 1)?;
                if map.insert(key, v).is_some() {
                    return Err("has two fields with the same name".into());
                }
            }
        }
        Value::Null | Value::Bool(_) | Value::Number(_) => {}
    }
    Ok(())
}

/// The work of drawing one element's fill pattern, as described at [`MAX_FILL_COST`].
/// Called after the fields it reads have been checked.
fn fill_cost(kind: &str, map: &Map<String, Value>) -> f64 {
    if !FILLED.contains(&kind) {
        return 0.0;
    }
    match map.get("backgroundColor").and_then(Value::as_str) {
        None | Some("transparent") => return 0.0,
        Some(_) => {}
    }
    let weight = match map.get("fillStyle").and_then(Value::as_str) {
        Some("solid") => return 0.0,
        Some("cross-hatch" | "zigzag") => 2.0,
        _ => 1.0,
    };
    let size = |key| map.get(key).and_then(Value::as_f64).unwrap_or(0.0).abs();
    let stroke = map
        .get("strokeWidth")
        .and_then(Value::as_f64)
        .unwrap_or(STROKE_WIDTH.0);
    weight * size("width") * size("height") / (4.0 * stroke)
}

fn color_ok(color: &str) -> bool {
    color == "transparent"
        || (color.starts_with('#')
            && matches!(color.len(), 4 | 5 | 7 | 9)
            && color[1..].chars().all(|c| c.is_ascii_hexdigit()))
}

fn clip(text: &str) -> String {
    text.chars().filter(|c| !c.is_control()).take(40).collect()
}

/// The scene inside the text of a `.excalidraw` file: only the elements and the page settings are
/// kept. A file that carries pictures is refused like any other scene.
pub fn from_excalidraw_file(text: &str) -> Result<String, Vec<String>> {
    if text.len() > MAX_SCENE_BYTES * 2 {
        return Err(vec!["the file is too large".into()]);
    }
    let value: Value = serde_json::from_str(text).map_err(|e| vec![format!("is not JSON: {e}")])?;
    let Value::Object(mut root) = value else {
        return Err(vec!["must be an object".into()]);
    };
    if root.get("type").and_then(Value::as_str) != Some("excalidraw") {
        return Err(vec!["this is not an Excalidraw file".into()]);
    }
    let mut scene = Map::new();
    for key in ["elements", "appState", "files"] {
        if let Some(value) = root.remove(key) {
            scene.insert(key.into(), value);
        }
    }
    clean(&Value::Object(scene).to_string())
}
