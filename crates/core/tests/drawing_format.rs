//! The `drawing` item: what the import accepts, how a scene is cleaned, and where it never shows.

use atlas_core::drawing::{
    MAX_ELEMENTS, MAX_FILL_COST, MAX_POINTS, MAX_SCENE_BYTES, MAX_TOTAL_POINTS,
};
use atlas_core::format::{self, Item, MAX_PAYLOAD_BYTES, MAX_TITLE};
use atlas_core::{Db, Error, ImportOptions};
use serde_json::{Value, json};

const NOW: i64 = 1_800_000_000;
const CREATE: ImportOptions = ImportOptions {
    create_topics: true,
    update_existing: false,
};

fn element(id: &str) -> Value {
    json!({ "id": id, "type": "rectangle", "x": 0, "y": 0, "width": 10, "height": 10, "link": null, "isDeleted": false })
}

fn scene(elements: Vec<Value>) -> Value {
    json!({ "elements": elements, "appState": { "viewBackgroundColor": "#ffffff", "gridSize": null }, "files": {} })
}

fn drawing(scene: &Value) -> Value {
    json!({ "type": "drawing", "key": "cell", "title": "A cell", "scene": scene.to_string() })
}

fn payload(item: &Value) -> String {
    json!({ "version": 1, "topic": ["Biology"], "items": [item] }).to_string()
}

fn errors(scene: &Value) -> String {
    match format::parse(&payload(&drawing(scene))) {
        Err(Error::Invalid(list)) => list.join("; "),
        other => panic!("expected invalid for {scene}, got {other:?}"),
    }
}

fn stored(scene: &Value) -> Value {
    let payload =
        format::parse(&payload(&drawing(scene))).unwrap_or_else(|e| panic!("{:?}", e.details()));
    let Item::Drawing { scene, .. } = &payload.items[0] else {
        panic!("not a drawing")
    };
    serde_json::from_str(scene).unwrap()
}

#[test]
fn accepts_a_normal_scene_and_keeps_its_shape() {
    let kept = stored(&scene(vec![element("a"), element("b")]));
    assert_eq!(kept["elements"].as_array().unwrap().len(), 2);
    assert_eq!(kept["appState"]["viewBackgroundColor"], "#ffffff");
    assert!(kept.get("files").is_none());
}

#[test]
fn drops_deleted_elements_links_set_to_null_and_custom_data() {
    let mut gone = element("gone");
    gone["isDeleted"] = json!(true);
    let mut extra = element("extra");
    extra["customData"] = json!({ "anything": 1 });
    let kept = stored(&scene(vec![gone, extra]));
    let elements = kept["elements"].as_array().unwrap();
    assert_eq!(elements.len(), 1);
    assert!(elements[0].get("customData").is_none());
    assert!(elements[0].get("link").is_none());
}

#[test]
fn refuses_what_loads_or_opens_things() {
    for kind in ["image", "embeddable", "iframe", "magicframe", "script"] {
        let mut e = element("x");
        e["type"] = json!(kind);
        assert!(
            errors(&scene(vec![e])).contains("is not supported"),
            "{kind}"
        );
    }
    let mut linked = element("x");
    linked["link"] = json!("javascript:alert(1)");
    assert!(errors(&scene(vec![linked])).contains("links are not supported"));
    let mut with_files = scene(vec![element("x")]);
    with_files["files"] = json!({ "f1": { "dataURL": "data:image/png;base64,AAAA" } });
    assert!(errors(&with_files).contains("images are not supported"));
    let mut extra = scene(vec![element("x")]);
    extra["libraryItems"] = json!([]);
    assert!(errors(&extra).contains("unknown field"));
}

#[test]
fn hostile_text_stays_inert_text() {
    let mut text = element("t");
    text["type"] = json!("text");
    text["text"] = json!("<script>alert(1)</script><img src=x onerror=alert(1)>");
    let kept = stored(&scene(vec![text]));
    assert_eq!(
        kept["elements"][0]["text"],
        "<script>alert(1)</script><img src=x onerror=alert(1)>"
    );
}

#[test]
fn normalizes_text_and_refuses_control_characters() {
    let mut text = element("t");
    text["type"] = json!("text");
    text["text"] = json!("e\u{301}");
    assert_eq!(stored(&scene(vec![text]))["elements"][0]["text"], "\u{e9}");
    let mut bad = element("t");
    bad["type"] = json!("text");
    bad["text"] = json!("a\u{7}b");
    assert!(errors(&scene(vec![bad])).contains("control character"));
}

#[test]
fn page_settings_are_checked() {
    for state in [
        json!({ "viewBackgroundColor": "red; background:url(x)" }),
        json!({ "gridSize": 0 }),
        json!({ "gridSize": 5000 }),
        json!({ "gridSize": "big" }),
    ] {
        let mut s = scene(vec![element("a")]);
        s["appState"] = state;
        assert!(errors(&s).contains("appState"), "{s}");
    }
    let mut s = scene(vec![element("a")]);
    s["appState"] =
        json!({ "viewBackgroundColor": "transparent", "gridSize": 20, "collaborators": [] });
    let kept = stored(&s);
    assert_eq!(kept["appState"]["gridSize"], 20);
    assert!(kept["appState"].get("collaborators").is_none());
}

#[test]
fn limits_hold_at_and_over() {
    let many = |n: usize| scene((0..n).map(|i| element(&format!("e{i}"))).collect());
    stored(&many(MAX_ELEMENTS));
    assert!(errors(&many(MAX_ELEMENTS + 1)).contains("elements"));

    let stroke = |id: &str, points: usize| {
        let mut e = element(id);
        e["type"] = json!("freedraw");
        e["points"] = json!(vec![json!([0, 0]); points]);
        e
    };
    stored(&scene(vec![stroke("a", MAX_POINTS)]));
    assert!(errors(&scene(vec![stroke("a", MAX_POINTS + 1)])).contains("points"));
    let strokes = (0..MAX_TOTAL_POINTS / MAX_POINTS + 1)
        .map(|i| stroke(&format!("s{i}"), MAX_POINTS))
        .collect();
    assert!(errors(&scene(strokes)).contains("points"));

    let mut far = element("a");
    far["x"] = json!(5_000_000);
    assert!(errors(&scene(vec![far])).contains("within"));
    let mut bad_point = stroke("p", 2);
    bad_point["points"] = json!([[0, 0], [1e9, 0]]);
    assert!(errors(&scene(vec![bad_point])).contains("point"));
}

fn with(key: &str, value: Value) -> Value {
    let mut e = element("a");
    e[key] = value;
    e
}

#[test]
fn style_fields_hold_at_their_limits_and_are_refused_past_them() {
    let ok = |key: &str, value: Value| {
        stored(&scene(vec![with(key, value.clone())]));
    };
    let bad = |key: &str, value: Value| {
        let why = errors(&scene(vec![with(key, value.clone())]));
        assert!(why.contains(key), "{key}={value}: {why}");
    };
    for style in ["solid", "hachure", "cross-hatch", "zigzag"] {
        ok("fillStyle", json!(style));
    }
    for style in ["dots", "zigzag-line", "", "SOLID"] {
        bad("fillStyle", json!(style));
    }
    bad("fillStyle", json!(1));
    for style in ["solid", "dashed", "dotted"] {
        ok("strokeStyle", json!(style));
    }
    bad("strokeStyle", json!("wavy"));

    for (key, low, high, below, above) in [
        ("strokeWidth", 0.5, 32.0, 0.499, 32.01),
        ("roughness", 0.0, 2.0, -0.01, 2.01),
        ("opacity", 0.0, 100.0, -1.0, 101.0),
        ("fontSize", 1.0, 1000.0, 0.99, 1000.5),
    ] {
        ok(key, json!(low));
        ok(key, json!(high));
        bad(key, json!(below));
        bad(key, json!(above));
        bad(key, json!("2"));
    }
    bad("strokeWidth", json!(0.001));

    for color in ["#000", "#1e1e1e", "#ffc9c9ff", "transparent"] {
        ok("strokeColor", json!(color));
        ok("backgroundColor", json!(color));
    }
    for color in ["red", "url(#x)", "#12345", "#ggg", "transparent\u{7}"] {
        bad("strokeColor", json!(color));
        bad("backgroundColor", json!(color));
    }

    // Fields left out are fine: the editor fills in its defaults.
    stored(&scene(vec![json!({ "id": "bare", "type": "ellipse" })]));
}

#[test]
fn element_ids_are_short_and_plain() {
    for id in ["a", "Ab-9_z", &"x".repeat(200)] {
        stored(&scene(vec![element(id)]));
    }
    for id in [
        "",
        &"x".repeat(201),
        "a b",
        "a\u{7}",
        "<b>",
        "a.b",
        "\u{e9}",
    ] {
        assert!(errors(&scene(vec![element(id)])).contains("id"), "{id:?}");
    }
    let mut no_id = element("a");
    no_id.as_object_mut().unwrap().remove("id");
    assert!(errors(&scene(vec![no_id])).contains("id"));
}

#[test]
fn patterned_fills_are_bounded_across_the_scene() {
    let filled = |id: &str, size: f64, style: &str, stroke: f64| {
        json!({ "id": id, "type": "rectangle", "x": 0, "y": 0, "width": size, "height": size,
                "fillStyle": style, "strokeWidth": stroke, "backgroundColor": "#ffc9c9" })
    };
    // The case that made this limit: a huge shape with a dense fill and the thinnest stroke.
    let why = errors(&scene(vec![filled("a", 1e6, "hachure", 0.5)]));
    assert!(why.contains("too large to draw"), "{why}");
    // The renderer's own `dots` pattern and a hair-thin stroke never get that far.
    let why = errors(&scene(vec![filled("a", 1e6, "dots", 0.001)]));
    assert!(why.contains("fillStyle"), "{why}");
    // Each shape alone is fine; together they are over the limit.
    // One 1000 x 1000 shape at 0.5 costs 1e6 / 2 = 500_000, so 400 of them reach the limit.
    let unit = 1000.0 * 1000.0 / (4.0 * 0.5);
    let count = (MAX_FILL_COST / unit) as usize;
    let many = |n: usize, style: &str| {
        scene(
            (0..n)
                .map(|i| filled(&format!("f{i}"), 1000.0, style, 0.5))
                .collect(),
        )
    };
    stored(&many(count, "hachure"));
    assert!(errors(&many(count + 1, "hachure")).contains("too large to draw"));
    // Cross-hatch and zigzag count double.
    stored(&many(count / 2, "zigzag"));
    assert!(errors(&many(count / 2 + 1, "cross-hatch")).contains("too large to draw"));
    // A missing fill style or stroke counts at its most expensive.
    let mut bare = filled("a", 1e6, "hachure", 0.5);
    let fields = bare.as_object_mut().unwrap();
    fields.remove("fillStyle");
    fields.remove("strokeWidth");
    assert!(errors(&scene(vec![bare])).contains("too large to draw"));

    // Solid fills, transparent backgrounds and shapes that never fill draw no pattern.
    stored(&scene(vec![filled("a", 1e6, "solid", 0.5)]));
    let mut clear = filled("b", 1e6, "zigzag", 0.5);
    clear["backgroundColor"] = json!("transparent");
    stored(&scene(vec![clear]));
    let mut frame = filled("c", 1e6, "zigzag", 0.5);
    frame["type"] = json!("frame");
    stored(&scene(vec![frame]));
    // A thick stroke makes the pattern sparse enough.
    stored(&scene(vec![filled("d", 10_000.0, "hachure", 32.0)]));
}

#[test]
fn size_and_title_limits() {
    let mut big = element("a");
    big["type"] = json!("text");
    big["text"] = json!("x".repeat(MAX_SCENE_BYTES));
    assert!(errors(&scene(vec![big])).contains("bytes"));

    let mut item = drawing(&scene(vec![element("a")]));
    item["title"] = json!("t".repeat(MAX_TITLE + 1));
    let Err(Error::Invalid(list)) = format::parse(&payload(&item)) else {
        panic!("expected invalid")
    };
    assert!(list.join(";").contains("title"));

    let huge = "x".repeat(MAX_PAYLOAD_BYTES + 1);
    assert!(matches!(format::parse(&huge), Err(Error::Invalid(_))));
}

#[test]
fn scene_must_be_json_with_elements() {
    for text in ["nope", "[]", "{}", "{\"elements\": {}}"] {
        let item = json!({ "type": "drawing", "title": "t", "scene": text });
        assert!(format::parse(&payload(&item)).is_err(), "{text}");
    }
}

#[test]
fn drawings_are_stored_listed_without_scene_and_never_drilled() {
    let mut db = Db::in_memory().unwrap();
    db.import(
        &payload(&drawing(&scene(vec![element("a")]))),
        "t",
        CREATE,
        NOW,
    )
    .unwrap();
    let topic = db.topics(NOW).unwrap()[0].id;
    let listed = db.listed_items(topic).unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].content["type"], "drawing");
    assert_eq!(listed[0].content["title"], "A cell");
    assert!(listed[0].content.get("scene").is_none());
    assert!(db.drill(topic, NOW).unwrap().is_empty());
    assert!(db.start_exam(&[topic], 5, NOW).is_err());
}

#[test]
fn importing_the_same_drawing_again_changes_nothing() {
    let mut db = Db::in_memory().unwrap();
    let json = payload(&drawing(&scene(vec![element("a")])));
    db.import(&json, "t", CREATE, NOW).unwrap();
    let again = db.import(&json, "t", CREATE, NOW).unwrap();
    assert_eq!((again.added, again.unchanged), (0, 1));
}
