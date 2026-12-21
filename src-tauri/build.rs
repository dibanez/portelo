const APP_COMMANDS: &[&str] = &[
    "get_state",
    "validate_service_url",
    "create_workspace",
    "rename_workspace",
    "delete_workspace",
    "select_workspace",
    "add_service",
    "update_service",
    "reorder_services",
    "delete_service",
    "show_service",
    "set_content_bounds",
    "set_overlay_open",
    "reload_service",
    "retry_service",
    "unload_service",
    "open_service_in_browser",
    "fetch_service_icon",
    "set_workspace_logo",
    "remove_workspace_logo",
    "zoom_service",
    "find_in_service",
    "stop_find",
    "set_unread_count",
    "open_download",
    "show_download_in_folder",
    "clear_downloads",
    "go_back",
    "go_forward",
    "set_service_muted",
    "set_do_not_disturb",
    "set_media_permission",
    "answer_permission_request",
    "set_service_icon",
    "remove_service_icon",
    "set_keep_loaded",
    "update_settings",
    "unload_idle_now",
    "get_memory_usage",
    "set_service_audio_muted",
    "set_service_disabled",
    "set_service_network",
    "trust_certificate",
    "remove_trusted_certificate",
    "check_for_updates",
    "install_update",
    "duplicate_service",
    "clear_service_data",
    "set_service_custom_code",
    "set_lock_password",
    "remove_lock_password",
    "lock_app",
    "unlock_app",
    "open_release_page",
    "export_config",
    "preview_config_import",
    "import_config",
    "navigate_service",
    "move_service_to_workspace",
    "reorder_workspaces",
    "set_workspace_hours",
    "set_notify_during_focus",
    "start_focus",
    "end_focus_phase",
    "add_reminder",
    "update_reminder",
    "delete_reminder",
    "set_reminder_done",
    "snooze_reminder",
    "clear_done_reminders",
    "ai_keys",
    "save_ai_provider",
    "delete_ai_provider",
    "select_ai_provider",
    "list_ai_models",
    "set_service_ai_access",
    "set_service_ai_instructions",
    "open_ai_link",
    "ai_chat",
    "ai_cancel",
    "ai_page_tool",
    "mcp_status",
    "set_mcp_settings",
    "regenerate_mcp_token",
    "set_service_mcp_shared",
    "answer_mcp_approval",
    "mcp_activity",
];

fn main() {
    // Declaring the app commands in the manifest makes them subject to the ACL:
    // a webview can only call the ones its capability explicitly allows.
    let attributes = tauri_build::Attributes::new()
        .app_manifest(tauri_build::AppManifest::new().commands(APP_COMMANDS));
    let attributes = if embed_windows_manifest() {
        attributes.windows_attributes(tauri_build::WindowsAttributes::new_without_app_manifest())
    } else {
        attributes
    };
    tauri_build::try_build(attributes).expect("failed to run tauri-build");
}

/// tauri-build puts the Windows application manifest (Common Controls v6,
/// which WebView2 needs) in a resource linked only into the app binary, so
/// test binaries fail to start with STATUS_ENTRYPOINT_NOT_FOUND. With MSVC,
/// the linker embeds it into every binary instead, tests included.
fn embed_windows_manifest() -> bool {
    let msvc = std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows")
        && std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc");
    if msvc {
        let manifest =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("windows-app-manifest.xml");
        println!("cargo:rerun-if-changed={}", manifest.display());
        println!("cargo:rustc-link-arg=/MANIFEST:EMBED");
        println!("cargo:rustc-link-arg=/MANIFESTINPUT:{}", manifest.display());
        println!("cargo:rustc-link-arg=/WX");
    }
    msvc
}
