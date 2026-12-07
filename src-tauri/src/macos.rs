//! macOS specifics: the "Go" menu with the keyboard shortcuts, and what can be
//! read from a service's WKWebView (its delegates belong to wry).

use tauri::{
    menu::{Menu, MenuItem, PredefinedMenuItem, Submenu},
    AppHandle, Manager, Runtime, Webview,
};

use crate::{
    config::ConfigStore,
    i18n::texts,
    shortcuts::Shortcut,
    views::{emit_navigation, forward_shortcut, service_id_from_label},
};

/// Tells the interface whether the service can go back and forward.
pub fn emit_navigation_state<R: Runtime>(webview: &Webview<R>) {
    let app = webview.app_handle().clone();
    let Some(id) = service_id_from_label(webview.label()).map(str::to_string) else {
        return;
    };
    let result = webview.with_webview(move |platform| {
        let view = platform.inner().cast::<objc2::runtime::AnyObject>();
        if view.is_null() {
            return;
        }
        // SAFETY: `inner` is the service's WKWebView, alive while this runs
        // on the main thread; both are plain BOOL properties.
        let (back, forward): (bool, bool) = unsafe {
            let view = &*view;
            (
                objc2::msg_send![view, canGoBack],
                objc2::msg_send![view, canGoForward],
            )
        };
        emit_navigation(&app, &id, back, forward);
    });
    if let Err(e) = result {
        log::warn!("cannot read the history of service: {e}");
    }
}

const GO_MENU_PREFIX: &str = "go:";

/// Adds the "Go" menu, with Portelo's keyboard shortcuts, to the standard
/// macOS menu bar. Menu shortcuts work wherever the focus is, so they also
/// reach Portelo while a service page has it.
pub fn install_menu<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<()> {
    app.set_menu(build_menu(app)?)?;
    app.on_menu_event(|app, event| {
        let Some(action) = event.id().as_ref().strip_prefix(GO_MENU_PREFIX) else {
            return;
        };
        if let Some(shortcut) = Shortcut::from_action(action) {
            forward_shortcut(app, shortcut);
        }
    });
    Ok(())
}

/// Rebuilds the menu bar in the current language.
#[cfg_attr(test, allow(dead_code))]
pub fn refresh_menu<R: Runtime>(app: &AppHandle<R>) {
    match build_menu(app) {
        Ok(menu) => {
            if let Err(e) = app.set_menu(menu) {
                log::warn!("cannot update the menu bar: {e}");
            }
        }
        Err(e) => log::warn!("cannot build the menu bar: {e}"),
    }
}

fn build_menu<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<Menu<R>> {
    let language = app.state::<ConfigStore>().snapshot().language();
    let text = &texts(language).menu;
    let menu = Menu::default(app)?;
    let go = Submenu::new(app, text.go, true)?;
    for (index, (shortcut, accelerator)) in
        crate::shortcuts::menu_shortcuts().into_iter().enumerate()
    {
        // Workspaces start a group of their own.
        if index > 0
            && matches!(
                shortcut,
                Shortcut::Workspace(1) | Shortcut::NextService | Shortcut::ZoomIn
            )
        {
            go.append(&PredefinedMenuItem::separator(app)?)?;
        }
        let label = match shortcut {
            Shortcut::Workspace(n) => format!("{} {n}", text.workspace),
            Shortcut::NextService => text.next_service.to_string(),
            Shortcut::PreviousService => text.previous_service.to_string(),
            Shortcut::Reload => text.reload.to_string(),
            Shortcut::Find => text.find.to_string(),
            Shortcut::QuickSwitch => text.quick_switch.to_string(),
            Shortcut::ZoomIn => text.zoom_in.to_string(),
            Shortcut::ZoomOut => text.zoom_out.to_string(),
            Shortcut::ZoomReset => text.zoom_reset.to_string(),
            Shortcut::Back => text.back.to_string(),
            Shortcut::Forward => text.forward.to_string(),
        };
        let item = MenuItem::with_id(
            app,
            format!("{GO_MENU_PREFIX}{}", shortcut.action()),
            label,
            true,
            Some(accelerator.as_str()),
        )?;
        go.append(&item)?;
    }
    // After File, Edit and View; before Window and Help.
    let position = menu.items()?.len().saturating_sub(2);
    menu.insert(&go, position)?;
    Ok(menu)
}
