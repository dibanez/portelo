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
    "navigate_service",
    "move_service_to_workspace",
    "reorder_workspaces",
];

fn main() {
    // Declaring the app commands in the manifest makes them subject to the ACL:
    // a webview can only call the ones its capability explicitly allows.
    tauri_build::try_build(
        tauri_build::Attributes::new()
            .app_manifest(tauri_build::AppManifest::new().commands(APP_COMMANDS)),
    )
    .expect("failed to run tauri-build");
}
