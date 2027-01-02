mod ai;
mod ai_chat;
mod ai_page;
mod alerts;
mod autostart;
mod backup;
#[cfg(target_os = "windows")]
mod badge;
mod certificates;
#[cfg(test)]
mod command_tests;
mod commands;
mod config;
mod customize;
mod downloads;
mod error;
mod i18n;
mod icons;
mod idle;
#[cfg(target_os = "linux")]
mod linux_layout;
mod lock;
#[cfg(target_os = "macos")]
mod macos;
mod mcp;
mod media;
mod navigation;
mod network;
mod quiet;
mod reminders;
mod routing;
mod shortcuts;
mod theme;
mod tray;
mod updates;
#[cfg(target_os = "macos")]
mod user_notifications;
mod validation;
mod views;
#[cfg(target_os = "windows")]
mod webview2;
#[cfg(target_os = "macos")]
mod wkwebview;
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

/// Tells GStreamer, which plays media in WebKitGTK, not to use its VA-API
/// (hardware) decoders. Some drivers crash the web process while decoding,
/// which freezes the service (Intel's iHD with the photos and videos of
/// WhatsApp Web); software decoding plays everything the pages use.
#[cfg(target_os = "linux")]
const VA_DECODERS_OFF: &str = "vaav1dec:NONE,vah264dec:NONE,vah265dec:NONE,vajpegdec:NONE,\
vampeg2dec:NONE,vavp8dec:NONE,vavp9dec:NONE,vapostproc:NONE,vaapidecodebin:NONE,\
vaapiav1dec:NONE,vaapih264dec:NONE,vaapih265dec:NONE,vaapijpegdec:NONE,\
vaapimpeg2dec:NONE,vaapivp8dec:NONE,vaapivp9dec:NONE,vaapipostproc:NONE";

/// Applies `VA_DECODERS_OFF` unless the user ranks GStreamer's elements
/// themselves. Runs first, before any thread exists, and the web processes
/// inherit it.
#[cfg(target_os = "linux")]
fn disable_hardware_video_decoding() {
    const RANK_ENV: &str = "GST_PLUGIN_FEATURE_RANK";
    if std::env::var_os(RANK_ENV).is_none() {
        std::env::set_var(RANK_ENV, VA_DECODERS_OFF);
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    #[cfg(target_os = "linux")]
    disable_hardware_video_decoding();
    let context = tauri::generate_context!();
    // Only release builds carry the updater endpoint and public key.
    let updates_configured = context.config().plugins.0.contains_key("updater");
    let update_endpoint = context
        .config()
        .plugins
        .0
        .get("updater")
        .and_then(|updater| updater.get("endpoints")?.get(0)?.as_str())
        .map(str::to_string);
    let mut builder = tauri::Builder::default();
    if updates_configured {
        builder = builder.plugin(tauri_plugin_updater::Builder::new().build());
    }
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
        .setup(move |app| {
            let data_dir = match std::env::var_os(DATA_DIR_ENV) {
                Some(dir) => PathBuf::from(dir),
                None => app.path().app_data_dir()?,
            };
            app.manage(ConfigStore::load(data_dir.clone())?);
            app.manage(lock::Lock::new(&data_dir));
            app.manage(ai::AiKeys::load(&data_dir));
            app.manage(ai::AiRequests::default());
            app.manage(mcp::Mcp::load(&data_dir));
            app.manage(ViewManager::default());
            app.manage(DownloadManager::default());
            app.manage(TrayState::default());
            app.manage(MediaRequests::default());
            app.manage(quiet::Focus::default());
            app.manage(autostart::Autostart::from_env());
            app.manage(updates::Updates::new(update_endpoint.clone()));

            // The main window hosts several webviews: the local Portelo UI,
            // which fills the window, and one child webview per loaded service.
            let window = tauri::window::WindowBuilder::new(app, MAIN_WINDOW)
                .title("Portelo")
                .visible(false)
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
            start_clock(app.handle().clone());

            #[cfg(target_os = "macos")]
            if let Err(e) = macos::install_menu(app.handle()) {
                log::warn!("cannot install the menu bar: {e}");
            }
            if let Err(e) = tray::install(app.handle()) {
                log::warn!("no tray icon, closing the window will quit: {e}");
            }
            #[cfg(target_os = "windows")]
            {
                let handle = app.handle().clone();
                badge::watch_taskbar_button(&window, move || tray::refresh_badge(&handle));
            }
            // Launched at login, Portelo waits in the tray, if there is one.
            let hidden = std::env::args().any(|a| a == autostart::HIDDEN_ARG)
                && tray::hides_window_on_close(app.handle());
            if !hidden {
                window.show()?;
            }

            // Refresh the launch at login: the program may have moved (a new
            // AppImage file, say).
            if app.state::<ConfigStore>().snapshot().launch_at_login {
                if let Err(e) = app.state::<autostart::Autostart>().refresh() {
                    log::warn!("cannot refresh the launch at login: {e}");
                }
            }
            updates::start(app.handle().clone());
            mcp::apply(app.handle());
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
            commands::ai_keys,
            commands::save_ai_provider,
            commands::delete_ai_provider,
            commands::select_ai_provider,
            commands::list_ai_models,
            commands::set_service_ai_access,
            commands::set_service_ai_instructions,
            commands::open_ai_link,
            commands::ai_chat,
            commands::ai_cancel,
            commands::ai_page_tool,
            commands::mcp_status,
            commands::set_mcp_settings,
            commands::regenerate_mcp_token,
            commands::set_service_mcp_shared,
            commands::answer_mcp_approval,
            commands::mcp_activity,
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
            commands::check_for_updates,
            commands::install_update,
            commands::duplicate_service,
            commands::clear_service_data,
            commands::set_service_custom_code,
            commands::set_lock_password,
            commands::remove_lock_password,
            commands::lock_app,
            commands::unlock_app,
            commands::open_release_page,
            commands::export_config,
            commands::preview_config_import,
            commands::import_config,
            commands::navigate_service,
            commands::move_service_to_workspace,
            commands::reorder_workspaces,
            commands::answer_permission_request,
            commands::set_workspace_hours,
            commands::set_notify_during_focus,
            commands::start_focus,
            commands::end_focus_phase,
            commands::add_reminder,
            commands::update_reminder,
            commands::delete_reminder,
            commands::set_reminder_done,
            commands::snooze_reminder,
            commands::clear_done_reminders,
        ])
        .run(context)
        .expect("error while running Portelo");
}

/// Every few seconds: moves the pomodoro on and shows the reminders that are
/// due. A reminder is late by at most this long.
fn start_clock<R: tauri::Runtime>(app: tauri::AppHandle<R>) {
    const TICK: std::time::Duration = std::time::Duration::from_secs(5);
    std::thread::Builder::new()
        .name("clock".into())
        .spawn(move || loop {
            std::thread::sleep(TICK);
            let now = quiet::now_ms();
            quiet::tick(&app, now);
            reminders::tick(&app, now);
        })
        .expect("cannot start the clock thread");
}
