//! The `drawing` item: what the import accepts, how a scene is cleaned, and where it never shows.

use atlas_core::drawing::{
    MAX_ELEMENTS, MAX_FILL_LINES, MAX_POINTS, MAX_SCENE_BYTES, MAX_TOTAL_POINTS,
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
fn normalizes_text_and_strips_or_refuses_control_characters() {
    let mut text = element("t");
    text["type"] = json!("text");
    text["text"] = json!("e\u{301}");
    assert_eq!(stored(&scene(vec![text]))["elements"][0]["text"], "\u{e9}");

    // Changed on purpose: control characters in what the reader wrote used to refuse the whole
    // scene, which lost a drawing over one stray pasted character. They are now taken out of
    // the text, while line breaks and tabs stay.
    let mut typed = element("t");
    typed["type"] = json!("text");
    typed["text"] = json!("a\u{7}b\n\tc\r\u{1b}");
    typed["originalText"] = json!("a\u{0}b");
    let kept = stored(&scene(vec![typed]));
    assert_eq!(kept["elements"][0]["text"], "ab\n\tc\r");
    assert_eq!(kept["elements"][0]["originalText"], "ab");
    let mut frame = element("f");
    frame["type"] = json!("frame");
    frame["name"] = json!("Part\u{85} 1");
    assert_eq!(stored(&scene(vec![frame]))["elements"][0]["name"], "Part 1");

    // Anywhere else they still refuse the scene.
    let mut in_reference = element("t");
    in_reference["type"] = json!("text");
    in_reference["containerId"] = json!("box\u{7}");
    assert!(errors(&scene(vec![in_reference])).contains("control character"));
    assert!(errors(&scene(vec![element("a\u{7}")])).contains("id"));
    assert!(errors(&scene(vec![with("strokeColor", json!("#000\u{7}"))])).contains("strokeColor"));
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
    // Changed when unused fields began to be dropped before the checks: `fontSize` only counts
    // on a text, so it is tried on one.
    let element_for = |key: &str, value: Value| {
        let mut e = with(key, value);
        if key == "fontSize" {
            e["type"] = json!("text");
        }
        e
    };
    let ok = |key: &str, value: Value| {
        stored(&scene(vec![element_for(key, value.clone())]));
    };
    let bad = |key: &str, value: Value| {
        let why = errors(&scene(vec![element_for(key, value.clone())]));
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
    // Changed with the measure: the limit counts hatch lines, not area. One 1000 x 1000 shape at
    // 0.5 draws (1000 + 1000) / 2 = 1000 lines, so 500 of them reach the limit.
    let unit = (1000.0 + 1000.0) / (4.0 * 0.5);
    let count = (MAX_FILL_LINES / unit) as usize;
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
fn thin_shapes_and_point_loops_pay_for_their_hatch_lines() {
    let rect = |id: String, width: f64, height: f64, stroke: f64| {
        json!({ "id": id, "type": "rectangle", "x": 0, "y": 0, "width": width, "height": height,
                "fillStyle": "hachure", "strokeWidth": stroke, "backgroundColor": "#ffc9c9" })
    };
    // Almost no area, but one hatch line every 2 pixels along a million pixels each.
    let thin = (0..MAX_ELEMENTS)
        .map(|i| rect(format!("t{i}"), 1e6, 0.001, 0.5))
        .collect();
    assert!(errors(&scene(thin)).contains("too large to draw"));
    // The same count of ordinary shapes, at the editor's default stroke, is far below the limit.
    let normal = (0..MAX_ELEMENTS)
        .map(|i| rect(format!("n{i}"), 200.0, 100.0, 2.0))
        .collect();
    stored(&scene(normal));

    // A closed line fills the loop its points make, whatever size it declares.
    let lines = |id: &str, kind: &str, points: Value| {
        json!({ "id": id, "type": kind, "x": 0, "y": 0, "points": points,
                "backgroundColor": "#ffc9c9", "fillStyle": "hachure", "strokeWidth": 0.5 })
    };
    let wide = json!([[0, 0], [1e6, 0], [1e6, 1e6], [0, 1e6], [0, 0]]);
    let why = errors(&scene(vec![lines("l", "line", wide.clone())]));
    assert!(why.contains("too large to draw"), "{why}");
    let why = errors(&scene(vec![lines("f", "freedraw", wide)]));
    assert!(why.contains("too large to draw"), "{why}");
    // A zigzag outline inside a small box is cut by every hatch line many times.
    let zigzag: Vec<Value> = (0..MAX_POINTS)
        .map(|i| json!([i as f64 * 0.1, if i % 2 == 0 { 0.0 } else { 1e4 }]))
        .collect();
    let why = errors(&scene(vec![lines("z", "freedraw", json!(zigzag))]));
    assert!(why.contains("too large to draw"), "{why}");
    // An ordinary filled loop is fine.
    let blob = json!([[0, 0], [200, 10], [180, 150], [20, 120], [0, 0]]);
    stored(&scene(vec![lines("b", "line", blob)]));
}

#[test]
fn dashed_and_dotted_outlines_are_bounded_across_the_scene() {
    let rect = |id: String, width: f64, style: &str, stroke: f64| {
        json!({ "id": id, "type": "rectangle", "x": 0, "y": 0, "width": width, "height": 0.001,
                "strokeStyle": style, "strokeWidth": stroke })
    };
    let many = |count: usize, width: f64, style: &str, stroke: f64| {
        scene(
            (0..count)
                .map(|i| rect(format!("r{i}"), width, style, stroke))
                .collect(),
        )
    };
    for style in ["dashed", "dotted"] {
        assert!(errors(&many(MAX_ELEMENTS, 1e6, style, 0.5)).contains("too long to draw"));
        stored(&many(MAX_ELEMENTS, 200.0, style, 2.0));
    }
    // Solid outlines and a missing style draw no dashes.
    stored(&many(MAX_ELEMENTS, 1e6, "solid", 0.5));
    let mut bare = many(MAX_ELEMENTS, 1e6, "solid", 0.5);
    for e in bare["elements"].as_array_mut().unwrap() {
        e.as_object_mut().unwrap().remove("strokeStyle");
    }
    stored(&bare);

    // A line or arrow counts the path through its points, whatever size it declares.
    let arrows = (0..MAX_ELEMENTS)
        .map(|i| {
            json!({ "id": format!("a{i}"), "type": "arrow", "strokeStyle": "dotted",
                    "points": [[0, 0], [1e6, 0]] })
        })
        .collect();
    assert!(errors(&scene(arrows)).contains("too long to draw"));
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
fn the_list_shows_a_drawing_without_its_scene_next_to_other_items() {
    let mut db = Db::in_memory().unwrap();
    let mut tagged = drawing(&scene(vec![element("a")]));
    tagged["tags"] = json!(["cells"]);
    let unkeyed =
        json!({ "type": "drawing", "title": "Loose", "scene": scene(vec![]).to_string() });
    let note = json!({ "type": "note", "key": "n", "title": "Note", "body": "Body" });
    let json = json!({ "version": 1, "topic": ["Biology"], "items": [tagged, unkeyed, note] });
    db.import(&json.to_string(), "t", CREATE, NOW).unwrap();
    let topic = db.topics(NOW).unwrap()[0].id;
    let listed: Vec<Value> = db
        .listed_items(topic)
        .unwrap()
        .into_iter()
        .map(|i| i.content)
        .collect();
    assert_eq!(
        listed,
        vec![
            json!({ "type": "drawing", "key": "cell", "tags": ["cells"], "title": "A cell" }),
            json!({ "type": "drawing", "key": null, "tags": [], "title": "Loose" }),
            json!({ "type": "note", "key": "n", "tags": [], "title": "Note", "body": "Body" }),
        ]
    );
}

#[test]
fn importing_the_same_drawing_again_changes_nothing() {
    let mut db = Db::in_memory().unwrap();
    let json = payload(&drawing(&scene(vec![element("a")])));
    db.import(&json, "t", CREATE, NOW).unwrap();
    let again = db.import(&json, "t", CREATE, NOW).unwrap();
    assert_eq!((again.added, again.unchanged), (0, 1));
}

#[test]
fn the_same_drawing_under_another_key_or_none_counts_as_a_duplicate() {
    let mut db = Db::in_memory().unwrap();
    let cell = scene(vec![element("a")]);
    let import = |db: &mut Db, key: Option<&str>, s: &Value| {
        let mut item = drawing(s);
        match key {
            Some(key) => item["key"] = json!(key),
            None => {
                item.as_object_mut().unwrap().remove("key");
            }
        }
        db.import(&payload(&item), "t", CREATE, NOW).unwrap()
    };
    let first = import(&mut db, Some("cell"), &cell);
    assert_eq!((first.added, first.duplicates), (1, 0));

    // Keys with quotes, accents and tabs take more bytes once quoted; the count must still match.
    for key in [None, Some("other"), Some("cél\"ula\t\\/2")] {
        let again = import(&mut db, key, &cell);
        assert_eq!((again.added, again.duplicates), (1, 1), "{key:?}");
    }
    let other = import(&mut db, Some("new"), &scene(vec![element("b")]));
    assert_eq!((other.added, other.duplicates), (1, 0));

    // A drawing made in the app has no key, and an import of the same drawing matches it.
    let topic = db.create_topic(None, "Art").unwrap();
    db.create_drawing(topic, "A cell", &cell.to_string(), NOW)
        .unwrap();
    let json = json!({ "version": 1, "topic": ["Art"], "items": [drawing(&cell)] });
    let report = db.import(&json.to_string(), "t", CREATE, NOW).unwrap();
    assert_eq!((report.added, report.duplicates), (1, 1));
}

/// Fields every element of the real editor (Excalidraw 0.18.1) carries.
fn real(id: &str, kind: &str, extra: Value) -> Value {
    let mut e = json!({
        "id": id, "type": kind, "x": 120.5, "y": -40.25, "width": 180, "height": 90, "angle": 0,
        "strokeColor": "#1e1e1e", "backgroundColor": "#a5d8ff", "fillStyle": "hachure",
        "strokeWidth": 2, "strokeStyle": "solid", "roughness": 1, "opacity": 100,
        "groupIds": ["g1_Ab-3"], "frameId": null, "index": "a0",
        "roundness": { "type": 3 }, "seed": 1_968_410_350, "version": 14,
        "versionNonce": 361_174_001, "isDeleted": false,
        "boundElements": [{ "id": "arrow_1", "type": "arrow" }],
        "updated": 1_733_000_000_000u64, "link": null, "locked": false
    });
    for (key, value) in extra.as_object().unwrap() {
        e[key] = value.clone();
    }
    e
}

#[test]
fn elements_from_the_real_editor_come_back_unchanged() {
    let elements = vec![
        real("rect_1", "rectangle", json!({})),
        real(
            "diamond_1",
            "diamond",
            json!({ "fillStyle": "cross-hatch" }),
        ),
        real(
            "ellipse_1",
            "ellipse",
            json!({ "fillStyle": "zigzag", "roundness": null }),
        ),
        real(
            "arrow_1",
            "arrow",
            json!({
                "points": [[0, 0], [90.5, 10], [180, 90]], "lastCommittedPoint": null,
                "startBinding": { "elementId": "rect_1", "focus": 0.12, "gap": 4 },
                "endBinding": { "elementId": "ellipse_1", "focus": -0.3, "gap": 1, "fixedPoint": [0.5, 1] },
                "startArrowhead": null, "endArrowhead": "triangle", "elbowed": false,
                "fixedSegments": [{ "start": [0, 0], "end": [90.5, 0], "index": 1 }],
                "startIsSpecial": null, "endIsSpecial": null, "backgroundColor": "transparent",
                "roundness": { "type": 2 }, "boundElements": null
            }),
        ),
        real(
            "line_1",
            "line",
            json!({
                "points": [[0, 0], [60, 30], [0, 90], [0, 0]], "lastCommittedPoint": [0, 0],
                "startBinding": null, "endBinding": null, "startArrowhead": null,
                "endArrowhead": null
            }),
        ),
        real(
            "pen_1",
            "freedraw",
            json!({
                "points": [[0, 0], [1.5, 2], [3, 5.25]], "pressures": [0.5, 0.6, 0.4],
                "simulatePressure": false, "lastCommittedPoint": null, "backgroundColor": "transparent"
            }),
        ),
        real(
            "text_1",
            "text",
            json!({
                "fontSize": 20, "fontFamily": 5, "text": "Mitose\nfase 1",
                "textAlign": "center", "verticalAlign": "middle", "containerId": "rect_1",
                "originalText": "Mitose fase 1", "autoResize": true, "lineHeight": 1.25,
                "backgroundColor": "transparent", "roundness": null
            }),
        ),
        real(
            "frame_1",
            "frame",
            json!({ "name": "Célula", "backgroundColor": "transparent", "roundness": null }),
        ),
    ];
    let kept = stored(&scene(elements.clone()));
    let kept = kept["elements"].as_array().unwrap();
    assert_eq!(kept.len(), elements.len());
    for (mut wanted, got) in elements.into_iter().zip(kept) {
        // `link: null` is the only field left out.
        wanted.as_object_mut().unwrap().remove("link");
        assert_eq!(&wanted, got);
    }
}

#[test]
fn keeps_only_the_fields_the_editor_uses() {
    let mut e = real("a", "rectangle", json!({}));
    e["onclick"] = json!("alert(1)");
    e["__proto__"] = json!({ "polluted": true });
    e["font"] = json!("99999px Virgil");
    e["fileId"] = json!("abc");
    // Fields of another type are dropped too: a rectangle has no text.
    e["text"] = json!("hidden");
    e["points"] = json!([[0, 0], [1, 1]]);
    let kept = stored(&scene(vec![e]));
    let fields = kept["elements"][0].as_object().unwrap();
    for gone in [
        "onclick",
        "__proto__",
        "font",
        "fileId",
        "text",
        "points",
        "link",
    ] {
        assert!(!fields.contains_key(gone), "{gone}");
    }
    assert_eq!(fields["strokeColor"], "#1e1e1e");
}

#[test]
fn a_field_that_is_dropped_anyway_never_refuses_the_scene() {
    let mut e = real("a", "rectangle", json!({}));
    // Out of range or malformed, but a rectangle has no font, and the others are not fields
    // of the editor at all.
    e["fontSize"] = json!(1e9);
    e["points"] = json!("not a list");
    e["unknownColor"] = json!("url(#x)");
    e["customData"] = json!({ "generationData": "<b>x</b>" });
    let kept = stored(&scene(vec![e]));
    let fields = kept["elements"][0].as_object().unwrap();
    for gone in ["fontSize", "points", "unknownColor", "customData"] {
        assert!(!fields.contains_key(gone), "{gone}");
    }
}

#[test]
fn field_names_are_normalized_and_checked_at_every_depth() {
    // Inside a kept field, names are normalized like text.
    let mut e = real("a", "rectangle", json!({}));
    e["roundness"] = json!({ "type": 3, "valu\u{65}\u{301}": 1 });
    let kept = stored(&scene(vec![e]));
    assert_eq!(kept["elements"][0]["roundness"]["valu\u{e9}"], 1);

    let mut control = real("a", "rectangle", json!({}));
    control["roundness"] = json!({ "type\u{7}": 3 });
    assert!(errors(&scene(vec![control])).contains("field name"));

    let mut twins = real("a", "rectangle", json!({}));
    twins["roundness"] = json!({ "\u{e9}": 1, "e\u{301}": 2 });
    assert!(errors(&scene(vec![twins])).contains("same name"));

    let mut long = real("a", "rectangle", json!({}));
    long["roundness"] = json!({ "k".repeat(101): 1 });
    assert!(errors(&scene(vec![long])).contains("field name"));
}

/// Stored field names are sorted, which would put this one first, and the scene could not be read
/// again.
#[test]
fn refuses_a_field_name_that_would_not_read_back() {
    let mut one = element("a");
    one["roundness"] = json!("HERE");
    // Written by hand: `json!` would sort the name to the front.
    let text = scene(vec![one]).to_string().replace(
        r#""HERE""#,
        r#"{"a":1,"$serde_json::private::RawValue":"x"}"#,
    );
    let item = json!({ "type": "drawing", "title": "t", "scene": text });
    match format::parse(&payload(&item)) {
        Err(Error::Invalid(list)) => {
            assert!(list.join("; ").contains("reserved field name"), "{list:?}")
        }
        other => panic!("expected invalid, got {other:?}"),
    }
}
