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
    let mut total_points = 0usize;
    for (i, element) in elements.into_iter().enumerate() {
        if element.get("isDeleted") == Some(&Value::Bool(true)) {
            continue;
        }
        match element_clean(element, &mut total_points) {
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

fn element_clean(element: Value, total_points: &mut usize) -> Result<Map<String, Value>, String> {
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
        Some(Value::String(id)) if !id.is_empty() && id.chars().count() <= 200 => {}
        _ => return Err("needs an id of 1 to 200 characters".into()),
    }
    match map.get("link") {
        None | Some(Value::Null) => {}
        Some(_) => return Err("links are not supported".into()),
    }
    for key in DROPPED {
        map.remove(key);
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
        *total_points += points.len();
        if *total_points > MAX_TOTAL_POINTS {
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
        Value::Object(map) => {
            for (_, v) in map.iter_mut() {
                strings_clean(v, depth + 1)?;
            }
        }
        Value::Null | Value::Bool(_) | Value::Number(_) => {}
    }
    Ok(())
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
