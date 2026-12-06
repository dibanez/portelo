mod certificates;
#[cfg(test)]
mod command_tests;
mod commands;
mod config;
mod downloads;
mod error;
mod i18n;
mod icons;
mod idle;
#[cfg(target_os = "linux")]
mod linux_layout;
mod media;
mod navigation;
mod network;
mod routing;
mod shortcuts;
mod theme;
mod tray;
mod validation;
mod views;
mod zoom;

use std::path::PathBuf;

use tauri::{LogicalPosition, Manager, WebviewBuilder, WebviewUrl, WindowEvent};

use crate::{
    config::ConfigStore,
    downloads::DownloadManager,
    media::MediaRequests,
    tray::TrayState,
    views::{ViewManager, MAIN_WEBVIEW, MAIN_WINDOW},
};

/// Overrides the data directory (config and profiles). Useful for testing
/// without touching real sessions.
const DATA_DIR_ENV: &str = "PORTELO_DATA_DIR";

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let mut builder = tauri::Builder::default();
    // Launching Portelo again brings back the running window (it may be
    // hidden in the tray) instead of opening a second copy. An instance with
    // its own data directory (tests) is independent of the real one.
    if std::env::var_os(DATA_DIR_ENV).is_none() {
        builder = builder.plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            tray::show_main(app);
        }));
    }
    builder
        .plugin(
            tauri_plugin_log::Builder::new()
                .level(log::LevelFilter::Info)
                .build(),
        )
        // The plugin's link script would run in every service page and send
        // target=_blank clicks over IPC, which service pages may not use:
        // those links go through `on_new_window` instead.
        .plugin(
            tauri_plugin_opener::Builder::new()
                .open_js_links_on_click(false)
                .build(),
        )
        .setup(|app| {
            let data_dir = match std::env::var_os(DATA_DIR_ENV) {
                Some(dir) => PathBuf::from(dir),
                None => app.path().app_data_dir()?,
            };
            app.manage(ConfigStore::load(data_dir.clone())?);
            app.manage(ViewManager::default());
            app.manage(DownloadManager::default());
            app.manage(TrayState::default());
            app.manage(MediaRequests::default());

            // The main window hosts several webviews: the local Portelo UI,
            // which fills the window, and one child webview per loaded service.
            let window = tauri::window::WindowBuilder::new(app, MAIN_WINDOW)
                .title("Portelo")
                .inner_size(1280.0, 820.0)
                .min_inner_size(820.0, 540.0)
                .build()?;
            let size = window.inner_size()?;
            let main_webview = window.add_child(
                WebviewBuilder::new(MAIN_WEBVIEW, WebviewUrl::App("index.html".into()))
                    // Keep the UI's own web storage apart from config and profiles.
                    .data_directory(data_dir.join("ui"))
                    .auto_resize()
                    // Lets the UI use HTML5 drag and drop (service reordering) on Windows.
                    .disable_drag_drop_handler(),
                LogicalPosition::new(0.0, 0.0),
                size,
            )?;
            #[cfg(target_os = "linux")]
            linux_layout::install(&main_webview)?;
            #[cfg(not(target_os = "linux"))]
            let _ = main_webview;

            theme::apply(app.handle(), app.state::<ConfigStore>().snapshot().theme);
            idle::start(app.handle().clone());

            if let Err(e) = tray::install(app.handle()) {
                log::warn!("no tray icon, closing the window will quit: {e}");
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            // With a visible tray icon, closing the main window keeps Portelo running.
            if let WindowEvent::CloseRequested { api, .. } = event {
                if window.label() == MAIN_WINDOW && tray::hides_window_on_close(window.app_handle())
                {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_state,
            commands::validate_service_url,
            commands::create_workspace,
            commands::rename_workspace,
            commands::delete_workspace,
            commands::select_workspace,
            commands::add_service,
            commands::update_service,
            commands::reorder_services,
            commands::delete_service,
            commands::show_service,
            commands::set_content_bounds,
            commands::set_overlay_open,
            commands::reload_service,
            commands::retry_service,
            commands::unload_service,
            commands::open_service_in_browser,
            commands::fetch_service_icon,
            commands::set_workspace_logo,
            commands::remove_workspace_logo,
            commands::zoom_service,
            commands::find_in_service,
            commands::stop_find,
            commands::set_unread_count,
            commands::open_download,
            commands::show_download_in_folder,
            commands::clear_downloads,
            commands::go_back,
            commands::go_forward,
            commands::set_service_muted,
            commands::set_do_not_disturb,
            commands::set_media_permission,
            commands::set_service_icon,
            commands::remove_service_icon,
            commands::set_keep_loaded,
            commands::update_settings,
            commands::unload_idle_now,
            commands::get_memory_usage,
            commands::set_service_audio_muted,
            commands::set_service_disabled,
            commands::set_service_network,
            commands::trust_certificate,
            commands::remove_trusted_certificate,
            commands::navigate_service,
            commands::move_service_to_workspace,
            commands::reorder_workspaces,
            commands::answer_permission_request,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Portelo");
}
