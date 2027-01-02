//! Keeps the main window's position and size between runs.
//!
//! Everything is in "desktop units", the ones in which all monitors share one coordinate space:
//! logical points on macOS and Linux, physical pixels on Windows. Physical pixels saved on macOS
//! would move the window when it opens on a monitor with another scale.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use atlas_core::folders;
use serde::{Deserialize, Serialize};
use tauri::{Manager, Monitor, Position, Size, Window};

const FILE: &str = "window.json";
const MAX_BYTES: u64 = 4096;
// Logical sizes: the first-run and minimum ones match `tauri.conf.json`.
const DEFAULT_SIZE: (f64, f64) = (1100.0, 760.0);
const MIN_SIZE: (f64, f64) = (720.0, 520.0);
const TITLE_HEIGHT: f64 = 28.0;
const REACHABLE_WIDTH: f64 = 100.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
struct Saved {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    maximized: bool,
    fullscreen: bool,
}

/// A monitor's work area in desktop units.
#[derive(Clone, Copy)]
struct Screen {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    /// Desktop units per logical unit.
    unit: f64,
}

#[derive(Debug, PartialEq)]
struct Placement {
    /// `None` when there is no monitor to place the window on.
    position: Option<(f64, f64)>,
    width: f64,
    height: f64,
}

/// What the window looks like now.
struct Seen {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    minimized: bool,
    maximized: bool,
    fullscreen: bool,
}

#[derive(Default)]
struct Tracked {
    saved: Saved,
    previous: (f64, f64),
}

impl Tracked {
    fn see(&mut self, seen: Seen) {
        if seen.minimized {
            return;
        }
        if seen.fullscreen {
            self.saved.fullscreen = true;
            return;
        }
        self.saved.fullscreen = false;
        if seen.maximized {
            // Windows reports the maximized corner before it reports the window as maximized.
            if cfg!(windows) && !self.saved.maximized {
                (self.saved.x, self.saved.y) = self.previous;
            }
            self.saved.maximized = true;
            return;
        }
        if (seen.x, seen.y) != (self.saved.x, self.saved.y) {
            self.previous = (self.saved.x, self.saved.y);
        }
        self.saved = Saved {
            x: seen.x,
            y: seen.y,
            width: seen.width,
            height: seen.height,
            maximized: false,
            fullscreen: false,
        };
    }
}

/// The window's state, managed by the app once it has been restored.
pub struct State(Mutex<Tracked>);

/// Where to put a saved window: as it was if its title bar can be reached, else centred on the
/// first screen. `screens` starts with the primary one.
fn place(saved: &Saved, screens: &[Screen]) -> Placement {
    let size = |unit: f64| {
        let pick = |value: f64, fallback: f64| {
            if value.is_finite() && value > 0.0 {
                value
            } else {
                fallback * unit
            }
        };
        (
            pick(saved.width, DEFAULT_SIZE.0),
            pick(saved.height, DEFAULT_SIZE.1),
        )
    };
    let fit = |value: f64, available: f64, minimum: f64| value.min(available).max(minimum);

    let (mut visible, mut widest, mut tallest, mut unit) = (0.0, 0.0, 0.0_f64, 1.0_f64);
    for screen in screens {
        let (width, _) = size(screen.unit);
        let overlap = (saved.x + width).min(screen.x + screen.width) - saved.x.max(screen.x);
        let title_inside =
            saved.y >= screen.y && saved.y + TITLE_HEIGHT * screen.unit <= screen.y + screen.height;
        if overlap > 0.0 && title_inside {
            visible += overlap;
            // A window across two screens may be as wide as both.
            widest += screen.width;
            tallest = tallest.max(screen.height);
            unit = unit.max(screen.unit);
        }
    }
    if visible >= REACHABLE_WIDTH * unit {
        let (width, height) = size(unit);
        return Placement {
            position: Some((saved.x, saved.y)),
            width: fit(width, widest, MIN_SIZE.0 * unit),
            height: fit(height, tallest, MIN_SIZE.1 * unit),
        };
    }

    let Some(screen) = screens.first() else {
        let (width, height) = size(1.0);
        return Placement {
            position: None,
            width,
            height,
        };
    };
    let (width, height) = size(screen.unit);
    let width = fit(width, screen.width, MIN_SIZE.0 * screen.unit);
    let height = fit(height, screen.height, MIN_SIZE.1 * screen.unit);
    Placement {
        position: Some((
            screen.x + ((screen.width - width) / 2.0).max(0.0),
            screen.y + ((screen.height - height) / 2.0).max(0.0),
        )),
        width,
        height,
    }
}

fn screen(monitor: &Monitor) -> Screen {
    let area = monitor.work_area();
    let scale = monitor.scale_factor();
    let (per_physical, unit) = if cfg!(windows) {
        (1.0, scale)
    } else {
        (1.0 / scale, 1.0)
    };
    Screen {
        x: f64::from(area.position.x) * per_physical,
        y: f64::from(area.position.y) * per_physical,
        width: f64::from(area.size.width) * per_physical,
        height: f64::from(area.size.height) * per_physical,
        unit,
    }
}

fn seen(window: &Window) -> tauri::Result<Seen> {
    let scale = if cfg!(windows) {
        1.0
    } else {
        window.scale_factor()?
    };
    let position = window.outer_position()?;
    let size = window.inner_size()?;
    Ok(Seen {
        x: f64::from(position.x) / scale,
        y: f64::from(position.y) / scale,
        width: f64::from(size.width) / scale,
        height: f64::from(size.height) / scale,
        minimized: window.is_minimized()?,
        maximized: window.is_maximized()?,
        fullscreen: window.is_fullscreen()?,
    })
}

fn apply(window: &Window, placement: &Placement) -> tauri::Result<()> {
    // Position first: Windows rescales the size when a window changes monitor.
    if let Some((x, y)) = placement.position {
        window.set_position(if cfg!(windows) {
            Position::Physical(tauri::PhysicalPosition::new(x as i32, y as i32))
        } else {
            Position::Logical(tauri::LogicalPosition::new(x, y))
        })?;
    }
    window.set_size(if cfg!(windows) {
        Size::Physical(tauri::PhysicalSize::new(
            placement.width as u32,
            placement.height as u32,
        ))
    } else {
        Size::Logical(tauri::LogicalSize::new(placement.width, placement.height))
    })
}

fn path<M: Manager<tauri::Wry>>(app: &M) -> Option<PathBuf> {
    let dir = app.path().app_config_dir().ok()?;
    Some(crate::channel().place(dir).join(FILE))
}

fn load(path: &Path) -> Option<Saved> {
    if !path.is_file() {
        return None;
    }
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .ok()?
        .take(MAX_BYTES)
        .read_to_end(&mut bytes)
        .ok()?;
    serde_json::from_slice(&bytes).ok()
}

fn store(path: &Path, saved: &Saved) -> Option<()> {
    std::fs::create_dir_all(path.parent()?).ok()?;
    folders::replace_file(path, &serde_json::to_vec(saved).ok()?).ok()
}

/// Puts the window where it was left, then starts following it.
pub fn restore(window: &Window) {
    let mut tracked = Tracked::default();
    match path(window).as_deref().and_then(load) {
        Some(saved) => {
            let mut screens: Vec<Screen> = Vec::new();
            let primary = window.primary_monitor().ok().flatten();
            screens.extend(primary.as_ref().map(screen));
            screens.extend(
                window
                    .available_monitors()
                    .unwrap_or_default()
                    .iter()
                    .filter(|m| Some(m.position()) != primary.as_ref().map(Monitor::position))
                    .map(screen),
            );
            let placement = place(&saved, &screens);
            let _ = apply(window, &placement);
            if let Some((x, y)) = placement.position {
                tracked.saved = Saved {
                    x,
                    y,
                    width: placement.width,
                    height: placement.height,
                    ..Saved::default()
                };
                tracked.previous = (x, y);
            }
            if saved.maximized {
                tracked.saved.maximized = true;
                let _ = window.maximize();
            }
            if saved.fullscreen {
                tracked.saved.fullscreen = true;
                let _ = window.set_fullscreen(true);
            }
        }
        None => {
            let _ = window.center();
            if let Ok(now) = seen(window) {
                tracked.previous = (now.x, now.y);
                tracked.see(now);
            }
        }
    }
    window.manage(State(Mutex::new(tracked)));
}

/// Notes what the window looks like now. Does nothing before `restore`.
pub fn follow(window: &Window) {
    if let Some(state) = window.try_state::<State>()
        && let Ok(now) = seen(window)
        && let Ok(mut tracked) = state.0.lock()
    {
        tracked.see(now);
    }
}

/// Writes the last state seen. Needs no window, so it works on exit. Failing loses only the
/// place of the window, so it is ignored.
pub fn save<M: Manager<tauri::Wry>>(app: &M) {
    if let Some(state) = app.try_state::<State>()
        && let Ok(tracked) = state.0.lock()
        && tracked.saved.width > 0.0
        && let Some(path) = path(app)
    {
        let _ = store(&path, &tracked.saved);
    }
}

#[cfg(test)]
#[path = "../tests/unit/window_state.rs"]
mod tests;
