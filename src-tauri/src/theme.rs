//! Colour scheme of the main window.

use tauri::{AppHandle, Manager, Runtime};

use crate::config::Theme;

/// Applies the theme to the main window: its title bar, and the colour
/// scheme the pages of the services see.
pub fn apply<R: Runtime>(app: &AppHandle<R>, theme: Theme) {
    let Some(window) = app.get_window("main") else {
        return;
    };
    let theme = match theme {
        Theme::System => None,
        Theme::Light => Some(tauri::Theme::Light),
        Theme::Dark => Some(tauri::Theme::Dark),
    };
    if let Err(e) = window.set_theme(theme) {
        log::warn!("cannot apply the theme: {e}");
    }
}
