use super::*;

const RETINA: Screen = Screen {
    x: 0.0,
    y: 33.0,
    width: 1512.0,
    height: 949.0,
    unit: 1.0,
};
const ABOVE: Screen = Screen {
    x: 0.0,
    y: -1055.0,
    width: 2560.0,
    height: 1055.0,
    unit: 1.0,
};
const LEFT: Screen = Screen {
    x: -1920.0,
    y: 0.0,
    width: 1920.0,
    height: 1080.0,
    unit: 1.0,
};

fn at(x: f64, y: f64) -> Saved {
    Saved {
        x,
        y,
        width: 1067.0,
        height: 700.0,
        ..Saved::default()
    }
}

fn unchanged(saved: &Saved) -> Placement {
    Placement {
        position: Some((saved.x, saved.y)),
        width: saved.width,
        height: saved.height,
    }
}

#[test]
fn keeps_visible_rect() {
    for saved in [at(772.0, 388.0), at(200.0, -900.0), at(-1500.0, 100.0)] {
        for screens in [[RETINA, ABOVE, LEFT], [LEFT, ABOVE, RETINA]] {
            assert_eq!(place(&saved, &screens), unchanged(&saved));
        }
    }
}

#[test]
fn centres_unreachable_title_bar() {
    let centred = Some((222.5, 157.5));
    assert_eq!(place(&at(1472.0, 776.0), &[RETINA]).position, centred);
    assert_eq!(place(&at(1413.0, 300.0), &[RETINA]).position, centred);
    assert_eq!(place(&at(200.0, 0.0), &[RETINA]).position, centred);
    let edge = at(1412.0, 300.0);
    assert_eq!(place(&edge, &[RETINA]), unchanged(&edge));
}

#[test]
fn keeps_split_window() {
    let right = Screen {
        x: 1512.0,
        ..RETINA
    };
    let saved = Saved {
        width: 2000.0,
        ..at(500.0, 100.0)
    };
    assert_eq!(place(&saved, &[RETINA, right]), unchanged(&saved));
}

#[test]
fn fits_to_monitor() {
    let unplugged = Saved {
        width: 2400.0,
        height: 1000.0,
        ..at(50.0, -1000.0)
    };
    let placed = place(&unplugged, &[RETINA]);
    assert_eq!(placed.position, Some((0.0, 33.0)));
    assert_eq!((placed.width, placed.height), (1512.0, 949.0));

    let tiny = Screen {
        width: 640.0,
        height: 480.0,
        ..RETINA
    };
    let placed = place(&at(10.0, 40.0), &[tiny]);
    assert_eq!((placed.width, placed.height), MIN_SIZE);

    assert_eq!(place(&at(10.0, 40.0), &[]).position, None);
}

#[test]
fn scales_limits() {
    let windows = Screen {
        x: 0.0,
        y: 0.0,
        width: 2880.0,
        height: 1700.0,
        unit: 1.5,
    };
    let small = Saved {
        width: 100.0,
        height: 100.0,
        ..at(10.0, 10.0)
    };
    // Only 100 units wide, under the 150 that 100 logical ones make here.
    assert_eq!(place(&small, &[windows]).width, 1080.0);
    assert_eq!(place(&small, &[windows]).height, 780.0);
}

#[test]
fn follows_only_the_normal_rect() {
    let seen = |x, minimized, maximized, fullscreen| Seen {
        x,
        y: 50.0,
        width: 800.0,
        height: 600.0,
        minimized,
        maximized,
        fullscreen,
    };
    let mut tracked = Tracked::default();
    tracked.see(seen(10.0, false, false, false));
    tracked.see(seen(20.0, false, false, false));
    tracked.see(seen(99.0, true, false, false));
    tracked.see(seen(0.0, false, false, true));
    assert_eq!((tracked.saved.x, tracked.saved.fullscreen), (20.0, true));
    tracked.see(seen(20.0, false, true, false));
    assert!(tracked.saved.maximized && !tracked.saved.fullscreen);
    tracked.see(seen(99.0, true, false, false));
    assert!(tracked.saved.maximized);
}

#[test]
fn bad_file() {
    let dir = std::env::temp_dir().join(format!("atlas-window-{}", std::process::id()));
    let path = dir.join("missing").join(FILE);
    assert_eq!(load(&path), None);
    assert_eq!(load(&std::env::temp_dir()), None);
    assert_eq!(store(&path, &at(1.0, 2.0)), Some(()));
    assert_eq!(load(&path), Some(at(1.0, 2.0)));
    let long = " ".repeat(MAX_BYTES as usize) + "{}";
    for text in ["", "{", "[]", r#"{"x":"a"}"#, r#"{"x":1e999}"#, &long] {
        std::fs::write(&path, text).unwrap();
        assert_eq!(load(&path), None, "{text}");
    }
    let wild = Saved {
        x: f64::MAX,
        y: f64::MIN,
        width: -1.0,
        height: 1e300,
        ..Saved::default()
    };
    let placed = place(&wild, &[RETINA]);
    assert_eq!((placed.width, placed.height), (1100.0, 949.0));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn save_errors() {
    let file = std::env::temp_dir().join(format!("atlas-window-file-{}", std::process::id()));
    std::fs::write(&file, "").unwrap();
    assert_eq!(store(&file.join(FILE), &at(1.0, 2.0)), None);
    std::fs::remove_file(&file).unwrap();
}
