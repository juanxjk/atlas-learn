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
/// Most hatch lines all patterned fills of a scene may draw together.
///
/// The editor fills a shape with one line every `4 * strokeWidth` pixels (its `hachureGap`)
/// across the whole shape, and each line costs about the same however short it is. So a shape
/// draws about `(width + height) / (4 * strokeWidth)` lines, whatever its area: a long, thin
/// shape costs as much as a square. Cross-hatch and zigzag draw twice as many and count double.
/// A `solid` fill is one path and a `transparent` (or missing) background draws no fill, so
/// neither counts. A missing `fillStyle` counts as hachure and a missing `strokeWidth` as the
/// smallest allowed, so nothing left out costs less than it could.
///
/// A `line` or `freedraw` fills the loop its `points` make, so its size is the larger of the
/// declared one and the box around its points, and the length of its outline is added: each
/// hatch line is cut by every edge of the outline it crosses, so a zigzag outline costs more.
///
/// For scale: a 200 by 100 shape at the default stroke of 2 draws under 40 lines, so 5,000 of
/// them stay under 200,000. A 1000 by 1000 shape at the thinnest stroke draws 1,000 lines.
pub const MAX_FILL_LINES: f64 = 500_000.0;
/// Most dashes and dots all dashed and dotted outlines of a scene may draw together.
///
/// The editor repeats a dash every `16 + strokeWidth` pixels and a dot every `7.5 + strokeWidth`,
/// so an outline draws its length divided by that. A rectangle, diamond or ellipse is counted as
/// `2 * (width + height)` long, a line or arrow as the path through its points; a freehand
/// stroke is never dashed. For scale: a 200 by 100 dashed shape at the default stroke draws
/// about 33 dashes. The steps of an ellipse's outline grow with the square root of its size and
/// are already bounded by [`MAX_COORDINATE`], so they need no limit of their own.
pub const MAX_DASHES: f64 = 1_000_000.0;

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
    dashes: f64,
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
    // A link is refused rather than dropped, so the reader learns it was not kept.
    match map.get("link") {
        None | Some(Value::Null) => {}
        Some(_) => return Err("links are not supported".into()),
    }
    // Fields the editor does not use for this type go first, so one that would be dropped
    // anyway never refuses the scene.
    for key in DROPPED {
        map.remove(key);
    }
    let own = own_keys(&kind);
    map.retain(|key, _| BASE_KEYS.contains(&key.as_str()) || own.contains(&key.as_str()));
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
    for key in ["x", "y", "width", "height"] {
        if let Some(value) = map.get(key) {
            match value.as_f64() {
                Some(n) if n.abs() <= MAX_COORDINATE => {}
                _ => return Err(format!("{key} must be a number within {MAX_COORDINATE}")),
            }
        }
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
    let shape = Outline::of(&map);
    totals.fill += fill_lines(&kind, &map, &shape);
    if totals.fill > MAX_FILL_LINES {
        return Err(format!(
            "the scene's patterned fills are too large to draw (limit {MAX_FILL_LINES} lines); \
             use a solid fill, a thicker stroke or smaller shapes"
        ));
    }
    totals.dashes += dashes(&kind, &map, &shape);
    if totals.dashes > MAX_DASHES {
        return Err(format!(
            "the scene's dashed and dotted outlines are too long to draw (limit {MAX_DASHES} \
             dashes); use solid outlines or smaller shapes"
        ));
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
                if crate::format::reserved_name(&key) {
                    return Err("has a reserved field name".into());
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

/// How far an element reaches, read from fields that have already been checked.
struct Outline {
    /// The larger of the declared size and the box around the points.
    width: f64,
    height: f64,
    /// Length of the path through the points, closed back to the first, counted as `|dx| + |dy|`
    /// per step so it is never less than the true length. Zero without points.
    path: f64,
}

impl Outline {
    fn of(map: &Map<String, Value>) -> Self {
        let size = |key| map.get(key).and_then(Value::as_f64).unwrap_or(0.0).abs();
        let mut outline = Outline {
            width: size("width"),
            height: size("height"),
            path: 0.0,
        };
        let points: Vec<(f64, f64)> = match map.get("points") {
            Some(Value::Array(points)) => points
                .iter()
                .filter_map(|p| Some((p.get(0)?.as_f64()?, p.get(1)?.as_f64()?)))
                .collect(),
            _ => Vec::new(),
        };
        if let Some(&first) = points.first() {
            let (mut low, mut high) = (first, first);
            let mut last = first;
            for &(x, y) in &points {
                low = (low.0.min(x), low.1.min(y));
                high = (high.0.max(x), high.1.max(y));
                outline.path += (x - last.0).abs() + (y - last.1).abs();
                last = (x, y);
            }
            outline.path += (first.0 - last.0).abs() + (first.1 - last.1).abs();
            outline.width = outline.width.max(high.0 - low.0);
            outline.height = outline.height.max(high.1 - low.1);
        }
        outline
    }
}

/// The hatch lines one element's fill draws, as described at [`MAX_FILL_LINES`].
fn fill_lines(kind: &str, map: &Map<String, Value>, shape: &Outline) -> f64 {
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
    let stroke = map
        .get("strokeWidth")
        .and_then(Value::as_f64)
        .unwrap_or(STROKE_WIDTH.0);
    weight * (shape.width + shape.height + shape.path) / (4.0 * stroke)
}

/// The dashes or dots one element's outline draws, as described at [`MAX_DASHES`].
fn dashes(kind: &str, map: &Map<String, Value>, shape: &Outline) -> f64 {
    let stroke = map
        .get("strokeWidth")
        .and_then(Value::as_f64)
        .unwrap_or(STROKE_WIDTH.0);
    let period = match map.get("strokeStyle").and_then(Value::as_str) {
        Some("dashed") => 16.0 + stroke,
        Some("dotted") => 7.5 + stroke,
        _ => return 0.0,
    };
    let length = match kind {
        "rectangle" | "diamond" | "ellipse" => 2.0 * (shape.width + shape.height),
        "line" | "arrow" => shape.path,
        _ => 0.0,
    };
    length / period
}

fn color_ok(color: &str) -> bool {
    color == "transparent"
        || (color.starts_with('#')
            && matches!(color.len(), 4 | 5 | 7 | 9)
            && color[1..].chars().all(|c| c.is_ascii_hexdigit()))
}

/// Whether a file was refused for a field named as [`crate::format::reserved_name`] says. serde_json
/// reports some of those as unreadable JSON, though the file is JSON.
pub(crate) fn reserved_field(file: &str, problems: &[String]) -> bool {
    problems.iter().any(|why| {
        why.ends_with("has a reserved field name")
            || (why.starts_with("is not JSON")
                && file.contains("$serde_json::private::")
                && serde_json::from_str::<serde::de::IgnoredAny>(file).is_ok())
    })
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
