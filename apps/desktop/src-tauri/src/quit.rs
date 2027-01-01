//! The system's own Quit ends the app without asking anything, so on macOS the menu gets one
//! that closes the window instead: the interface can then ask about unsaved text.
//! Dock > Quit, logout and shutdown still use the system's, and do not ask.

use tauri::menu::{Menu, MenuEvent, MenuItem, MenuItemKind};
use tauri::{AppHandle, Manager, Runtime};

const QUIT: &str = "quit";

/// The default menu, with only the Quit of the app menu replaced.
pub fn menu<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<Menu<R>> {
    let menu = Menu::default(app)?;
    if let Some(MenuItemKind::Submenu(first)) = menu.items()?.into_iter().next()
        && let Some(MenuItemKind::Predefined(quit)) = first.items()?.pop()
    {
        let ask = MenuItem::with_id(app, QUIT, quit.text()?, true, Some("Cmd+Q"))?;
        first.remove(&quit)?;
        first.append(&ask)?;
    }
    Ok(menu)
}

pub fn on_menu_event<R: Runtime>(app: &AppHandle<R>, event: MenuEvent) {
    if event.id() != QUIT {
        return;
    }
    match app.get_webview_window("main") {
        Some(window) => {
            let _ = window.close();
        }
        None => app.exit(0),
    }
}
