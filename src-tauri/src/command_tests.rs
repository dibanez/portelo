//! Integration tests of the IPC commands, run through Tauri's mock runtime
//! with the real configuration and capabilities (ACL included).

use std::path::PathBuf;

use serde_json::{json, Value};
use tauri::{
    ipc::{CallbackFn, InvokeBody},
    test::{get_ipc_response, mock_builder, INVOKE_KEY},
    webview::InvokeRequest,
    App, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder,
};

use crate::{
    commands,
    config::ConfigStore,
    downloads::DownloadManager,
    media::{MediaKind, MediaRequests},
    tray::TrayState,
    views::ViewManager,
};

struct Harness {
    app: App<tauri::test::MockRuntime>,
    main: WebviewWindow<tauri::test::MockRuntime>,
    dir: PathBuf,
}

impl Drop for Harness {
    fn drop(&mut self) {
        self.app
            .state::<crate::autostart::Autostart>()
            .clean_up_tests();
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn harness() -> Harness {
    let dir = std::env::temp_dir().join(format!("portelo-ipc-{}", uuid::Uuid::new_v4()));
    let app = mock_builder()
        .manage(ConfigStore::load(dir.clone()).unwrap())
        .manage(crate::lock::Lock::new(&dir))
        .manage(ViewManager::default())
        .manage(DownloadManager::default())
        .manage(TrayState::default())
        .manage(MediaRequests::default())
        .manage(crate::quiet::Focus::default())
        .manage(crate::autostart::Autostart::for_tests(&dir))
        .manage(crate::mcp::Mcp::load(&dir))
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
            commands::set_overlay_open,
            commands::set_workspace_logo,
            commands::remove_workspace_logo,
            commands::zoom_service,
            commands::find_in_service,
            commands::set_unread_count,
            commands::open_download,
            commands::show_download_in_folder,
            commands::clear_downloads,
            commands::go_back,
            commands::set_service_muted,
            commands::set_do_not_disturb,
            commands::set_media_permission,
            commands::answer_permission_request,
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
            commands::retry_service,
            commands::show_service,
            commands::navigate_service,
            commands::set_service_ai_access,
            commands::set_service_ai_instructions,
            commands::open_ai_link,
            commands::move_service_to_workspace,
            commands::reorder_workspaces,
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
            commands::set_service_ai_access,
            commands::mcp_status,
            commands::set_mcp_settings,
            commands::regenerate_mcp_token,
            commands::set_service_mcp_shared,
            commands::answer_mcp_approval,
            commands::mcp_activity,
        ])
        .build(tauri::generate_context!(test = true))
        .expect("failed to build mock app");
    let main = WebviewWindowBuilder::new(&app, "main", WebviewUrl::App("index.html".into()))
        .build()
        .unwrap();
    Harness { app, main, dir }
}

/// The address the app's own pages are served from: WebView2 has no custom
/// schemes, so Tauri serves them over http on Windows.
const APP_URL: &str = if cfg!(windows) {
    "http://tauri.localhost"
} else {
    "tauri://localhost"
};

fn request(cmd: &str, args: Value, url: &str) -> InvokeRequest {
    InvokeRequest {
        cmd: cmd.into(),
        callback: CallbackFn(0),
        error: CallbackFn(1),
        url: url.parse().unwrap(),
        body: InvokeBody::Json(args),
        headers: Default::default(),
        invoke_key: INVOKE_KEY.to_string(),
    }
}

impl Harness {
    fn call(&self, cmd: &str, args: Value) -> Result<Value, Value> {
        get_ipc_response(&self.main, request(cmd, args, APP_URL))
            .map(|body| body.deserialize::<Value>().unwrap())
    }

    fn ok(&self, cmd: &str, args: Value) -> Value {
        self.call(cmd, args)
            .unwrap_or_else(|e| panic!("{cmd} failed: {e}"))
    }

    fn error_code(&self, cmd: &str, args: Value) -> String {
        let err = self.call(cmd, args).expect_err("command should fail");
        err["code"].as_str().unwrap_or_default().to_string()
    }

    fn first_workspace(&self) -> String {
        self.ok("get_state", json!({}))["config"]["workspaces"][0]["id"]
            .as_str()
            .unwrap()
            .to_string()
    }
}

#[test]
fn starts_with_a_default_workspace() {
    let h = harness();
    let state = h.ok("get_state", json!({}));
    assert_eq!(state["config"]["version"], 1);
    assert_eq!(state["config"]["workspaces"].as_array().unwrap().len(), 1);
    assert_eq!(state["config"]["services"], json!([]));
    assert_eq!(state["icons"], json!({}));
    assert_eq!(state["workspaceLogos"], json!({}));
    assert_eq!(state["loadWarning"], Value::Null);
}

#[test]
fn manages_workspaces() {
    let h = harness();
    let config = h.ok("create_workspace", json!({ "name": "  Side  " }));
    let side = config["selectedWorkspaceId"].as_str().unwrap().to_string();
    assert_eq!(config["workspaces"][1]["name"], "Side");

    let config = h.ok(
        "rename_workspace",
        json!({ "id": side, "name": "Projects" }),
    );
    assert_eq!(config["workspaces"][1]["name"], "Projects");

    let first = h.first_workspace();
    let config = h.ok("select_workspace", json!({ "id": first }));
    assert_eq!(config["selectedWorkspaceId"], first);

    assert_eq!(
        h.error_code("create_workspace", json!({ "name": "  " })),
        "name_empty"
    );
    assert_eq!(
        h.error_code("rename_workspace", json!({ "id": "nope", "name": "X" })),
        "workspace_not_found"
    );
    assert_eq!(
        h.error_code("select_workspace", json!({ "id": "nope" })),
        "workspace_not_found"
    );
}

#[test]
fn adds_validates_and_updates_services() {
    let h = harness();
    let ws = h.first_workspace();
    let service = h.ok(
        "add_service",
        json!({ "input": { "name": "Slack", "url": "app.slack.com", "workspaceId": ws, "catalogId": "slack" } }),
    );
    assert_eq!(service["url"], "https://app.slack.com/");
    assert_eq!(service["catalogId"], "slack");
    let id = service["id"].as_str().unwrap().to_string();

    // Invalid catalog ids are dropped rather than stored.
    let other = h.ok(
        "add_service",
        json!({ "input": { "name": "Panel", "url": "http://localhost:3000", "workspaceId": ws, "catalogId": "../etc" } }),
    );
    assert_eq!(other.get("catalogId"), None);

    for (url, code) in [
        ("ftp://example.com", "url_scheme"),
        ("https://user:pw@example.com", "url_credentials"),
        ("http://example.com:22", "url_blocked_port"),
        ("", "url_empty"),
    ] {
        let input = json!({ "input": { "name": "X", "url": url, "workspaceId": ws } });
        assert_eq!(h.error_code("add_service", input), code, "{url}");
    }
    assert_eq!(
        h.error_code(
            "add_service",
            json!({ "input": { "name": "X", "url": "a.com", "workspaceId": "nope" } })
        ),
        "workspace_not_found"
    );

    let config = h.ok(
        "update_service",
        json!({ "id": id, "input": { "name": "Work Slack", "url": "https://app.slack.com/client", "workspaceId": ws } }),
    );
    let updated = &config["services"][0];
    assert_eq!(updated["name"], "Work Slack");
    assert_eq!(updated["url"], "https://app.slack.com/client");
    // The catalog id is fixed at creation.
    assert_eq!(updated["catalogId"], "slack");
    assert_eq!(
        h.ok("validate_service_url", json!({ "url": "localhost:8080" })),
        "http://localhost:8080/"
    );
}

#[test]
fn moves_reorders_and_deletes_services() {
    let h = harness();
    let ws = h.first_workspace();
    let add = |name: &str| {
        h.ok(
            "add_service",
            json!({ "input": { "name": name, "url": "https://example.com", "workspaceId": ws } }),
        )["id"]
            .as_str()
            .unwrap()
            .to_string()
    };
    let (a, b) = (add("A"), add("B"));

    let config = h.ok(
        "reorder_services",
        json!({ "workspaceId": ws, "orderedIds": [b, a] }),
    );
    assert_eq!(config["services"][0]["id"], b);
    assert_eq!(
        h.error_code(
            "reorder_services",
            json!({ "workspaceId": ws, "orderedIds": [a] })
        ),
        "invalid_order"
    );

    let other = h.ok("create_workspace", json!({ "name": "Other" }))["selectedWorkspaceId"]
        .as_str()
        .unwrap()
        .to_string();
    let config = h.ok(
        "update_service",
        json!({ "id": a, "input": { "name": "A", "url": "https://example.com", "workspaceId": other } }),
    );
    assert_eq!(config["services"][1]["workspaceId"], other);

    // Deleting a workspace can move its services elsewhere...
    let config = h.ok(
        "delete_workspace",
        json!({ "id": other, "moveServicesTo": ws }),
    );
    assert_eq!(config["services"].as_array().unwrap().len(), 2);
    assert_eq!(config["services"][1]["workspaceId"], ws);

    // ...but the last workspace cannot go.
    assert_eq!(
        h.error_code(
            "delete_workspace",
            json!({ "id": ws, "moveServicesTo": null })
        ),
        "last_workspace"
    );

    std::fs::create_dir_all(h.dir.join("profiles").join(&b)).unwrap();
    let config = h.ok("delete_service", json!({ "id": b }));
    assert_eq!(config["services"].as_array().unwrap().len(), 1);
    assert!(!h.dir.join("profiles").join(&b).exists());
    assert_eq!(
        h.error_code("delete_service", json!({ "id": b })),
        "service_not_found"
    );
}

#[test]
fn deleting_a_workspace_can_delete_its_services() {
    let h = harness();
    let other = h.ok("create_workspace", json!({ "name": "Other" }))["selectedWorkspaceId"]
        .as_str()
        .unwrap()
        .to_string();
    let id = h.ok(
        "add_service",
        json!({ "input": { "name": "A", "url": "https://example.com", "workspaceId": other } }),
    )["id"]
        .as_str()
        .unwrap()
        .to_string();
    std::fs::create_dir_all(h.dir.join("profiles").join(&id)).unwrap();
    h.ok(
        "set_workspace_logo",
        json!({ "id": other, "data": "iVBORw0KGgo=" }),
    );

    let config = h.ok(
        "delete_workspace",
        json!({ "id": other, "moveServicesTo": null }),
    );
    assert_eq!(config["services"], json!([]));
    assert!(!h.dir.join("profiles").join(&id).exists());
    assert_eq!(h.ok("get_state", json!({}))["workspaceLogos"], json!({}));
}

#[test]
fn stores_validated_workspace_logos() {
    let h = harness();
    let ws = h.first_workspace();
    let url = h.ok(
        "set_workspace_logo",
        json!({ "id": ws, "data": "iVBORw0KGgo=" }),
    );
    assert_eq!(url, "data:image/png;base64,iVBORw0KGgo=");
    assert_eq!(h.ok("get_state", json!({}))["workspaceLogos"][&ws], url);

    // "<html>" is not an image, whatever the file was called.
    assert_eq!(
        h.error_code(
            "set_workspace_logo",
            json!({ "id": ws, "data": "PGh0bWw+" })
        ),
        "logo_unsupported"
    );
    assert_eq!(
        h.error_code("set_workspace_logo", json!({ "id": ws, "data": "%%%" })),
        "logo_encoding"
    );
    let huge = "A".repeat(800 * 1024);
    assert_eq!(
        h.error_code("set_workspace_logo", json!({ "id": ws, "data": huge })),
        "logo_too_large"
    );
    assert_eq!(
        h.error_code(
            "set_workspace_logo",
            json!({ "id": "nope", "data": "iVBORw0KGgo=" })
        ),
        "workspace_not_found"
    );

    h.ok("remove_workspace_logo", json!({ "id": ws }));
    assert_eq!(h.ok("get_state", json!({}))["workspaceLogos"], json!({}));
}

#[test]
fn persists_changes_across_restarts() {
    let h = harness();
    h.ok("create_workspace", json!({ "name": "Kept" }));
    let reloaded = ConfigStore::load(h.dir.clone()).unwrap().snapshot();
    assert!(reloaded.workspaces.iter().any(|w| w.name == "Kept"));
}

#[test]
fn service_webviews_cannot_call_commands() {
    let h = harness();
    let service = WebviewWindowBuilder::new(
        h.main.app_handle(),
        "service-test",
        WebviewUrl::External("https://example.com".parse().unwrap()),
    )
    .build()
    .unwrap();
    // A remote page matches no capability: the ACL rejects the call.
    let denied = get_ipc_response(
        &service,
        request("get_state", json!({}), "https://example.com"),
    )
    .expect_err("remote webview must be denied");
    assert!(denied.to_string().contains("not allowed"), "{denied}");

    // A local URL does not help a webview other than the main one.
    let refused = get_ipc_response(&service, request("get_state", json!({}), APP_URL))
        .expect_err("non-main webview must be refused");
    assert!(refused.to_string().contains("not allowed"), "{refused}");
}

#[test]
fn the_main_webview_is_denied_on_remote_pages() {
    let h = harness();
    // If the main webview were ever navigated to a remote page, that page
    // would get no access either: the capability only covers local URLs.
    let denied = get_ipc_response(
        &h.main,
        request("get_state", json!({}), "https://evil.example"),
    )
    .expect_err("remote URL must be denied");
    assert!(denied.to_string().contains("not allowed"), "{denied}");
}

#[test]
fn zooms_services_and_persists_the_level() {
    let h = harness();
    let ws = h.first_workspace();
    let service = h.ok(
        "add_service",
        json!({ "input": { "name": "Docs", "url": "docs.example.com", "workspaceId": ws } }),
    );
    let id = service["id"].as_str().unwrap().to_string();
    assert_eq!(service.get("zoom"), None);

    let zoom = |step: &str| {
        h.ok("zoom_service", json!({ "id": id, "step": step }))["services"][0]["zoom"].clone()
    };
    assert_eq!(zoom("in"), json!(1.1));
    assert_eq!(zoom("in"), json!(1.25));
    assert_eq!(zoom("out"), json!(1.1));
    // Back at 100 % the level is not stored at all.
    assert_eq!(zoom("reset"), Value::Null);
    assert_eq!(zoom("out"), json!(0.9));

    assert_eq!(
        h.error_code("zoom_service", json!({ "id": "nope", "step": "in" })),
        "service_not_found"
    );
    assert!(h
        .call("zoom_service", json!({ "id": id, "step": "sideways" }))
        .is_err());
}

#[test]
fn duplicates_a_service_with_its_options() {
    let h = harness();
    let ws = h.first_workspace();
    let add = |name: &str, url: &str| {
        h.ok(
            "add_service",
            json!({ "input": { "name": name, "url": url, "workspaceId": ws } }),
        )["id"]
            .as_str()
            .unwrap()
            .to_string()
    };
    let id = add("Chat", "https://chat.example.com");
    let last = add("Mail", "https://mail.example.com");
    h.ok("set_service_muted", json!({ "id": id, "muted": true }));
    h.ok(
        "set_service_custom_code",
        json!({ "id": id, "css": "body { color: red }", "js": "" }),
    );
    h.ok(
        "set_service_disabled",
        json!({ "id": id, "disabled": true }),
    );

    let copy = h.ok("duplicate_service", json!({ "id": id, "name": "Chat 2" }));
    assert_ne!(copy["id"], id.as_str());
    assert_eq!(copy["name"], "Chat 2");
    assert_eq!(copy["url"], "https://chat.example.com/");
    assert_eq!(copy["muted"], true);
    assert_eq!(copy["customCss"], "body { color: red }");
    // The copy starts enabled, right after the original.
    assert_eq!(copy.get("disabled"), None);
    let config = h.ok("get_state", json!({}))["config"].clone();
    let order: Vec<&str> = config["services"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["id"].as_str().unwrap())
        .collect();
    assert_eq!(
        order,
        [id.as_str(), copy["id"].as_str().unwrap(), last.as_str()]
    );

    assert_eq!(
        h.error_code("duplicate_service", json!({ "id": id, "name": " " })),
        "name_empty"
    );
    assert_eq!(
        h.error_code("duplicate_service", json!({ "id": "nope", "name": "X" })),
        "service_not_found"
    );
}

#[test]
fn stores_and_validates_custom_code() {
    let h = harness();
    let ws = h.first_workspace();
    let id = h.ok(
        "add_service",
        json!({ "input": { "name": "Chat", "url": "https://chat.example.com", "workspaceId": ws } }),
    )["id"]
        .as_str()
        .unwrap()
        .to_string();
    let config = h.ok(
        "set_service_custom_code",
        json!({ "id": id, "css": "  .ad { display: none }\n", "js": "console.log(1)" }),
    );
    assert_eq!(config["services"][0]["customCss"], ".ad { display: none }");
    assert_eq!(config["services"][0]["customJs"], "console.log(1)");

    let config = h.ok(
        "set_service_custom_code",
        json!({ "id": id, "css": "", "js": " " }),
    );
    assert_eq!(config["services"][0].get("customCss"), None);
    assert_eq!(config["services"][0].get("customJs"), None);

    let long = "x".repeat(crate::customize::MAX_CUSTOM_BYTES + 1);
    assert_eq!(
        h.error_code(
            "set_service_custom_code",
            json!({ "id": id, "css": long, "js": "" })
        ),
        "custom_code_too_long"
    );
}

#[test]
fn sets_the_assistant_access_and_instructions_of_a_service() {
    let h = harness();
    let ws = h.first_workspace();
    let id = h.ok(
        "add_service",
        json!({ "input": { "name": "Chat", "url": "https://chat.example.com", "workspaceId": ws } }),
    )["id"]
        .as_str()
        .unwrap()
        .to_string();
    let config = h.ok(
        "set_service_ai_access",
        json!({ "id": id, "access": "read" }),
    );
    assert_eq!(config["services"][0]["aiAccess"], "read");

    let config = h.ok(
        "set_service_ai_instructions",
        json!({ "id": id, "instructions": "  Answer formally.\n" }),
    );
    assert_eq!(config["services"][0]["aiInstructions"], "Answer formally.");
    let config = h.ok(
        "set_service_ai_instructions",
        json!({ "id": id, "instructions": " " }),
    );
    assert_eq!(config["services"][0].get("aiInstructions"), None);
    assert_eq!(
        h.error_code(
            "set_service_ai_instructions",
            json!({ "id": id, "instructions": "x".repeat(crate::ai::MAX_INSTRUCTIONS_CHARS + 1) })
        ),
        "ai_instructions_too_long"
    );
    assert_eq!(
        h.error_code(
            "set_service_ai_instructions",
            json!({ "id": "nope", "instructions": "Hi" })
        ),
        "service_not_found"
    );
}

#[test]
fn opens_only_web_links_from_the_assistant() {
    let h = harness();
    for bad in ["javascript:alert(1)", "file:///etc/passwd", "example.com"] {
        assert_eq!(
            h.error_code("open_ai_link", json!({ "serviceId": null, "url": bad })),
            "url_invalid",
            "{bad}"
        );
    }
    assert_eq!(
        h.error_code(
            "open_ai_link",
            json!({ "serviceId": null, "url": "https://user:pw@example.com/" })
        ),
        "url_credentials"
    );
}

#[test]
fn clearing_data_needs_a_loaded_service() {
    let h = harness();
    let ws = h.first_workspace();
    let id = h.ok(
        "add_service",
        json!({ "input": { "name": "Chat", "url": "https://chat.example.com", "workspaceId": ws } }),
    )["id"]
        .as_str()
        .unwrap()
        .to_string();
    assert_eq!(
        h.error_code("clear_service_data", json!({ "id": id })),
        "service_not_loaded"
    );
    assert_eq!(
        h.error_code("clear_service_data", json!({ "id": "nope" })),
        "service_not_found"
    );
}

#[test]
fn locks_with_a_password() {
    let h = harness();
    let status = |h: &Harness| h.ok("get_state", json!({}))["lock"].clone();
    assert_eq!(status(&h), json!({ "enabled": false, "locked": false }));
    assert_eq!(h.error_code("lock_app", json!({})), "lock_not_set");

    assert_eq!(
        h.error_code("set_lock_password", json!({ "password": "123" })),
        "lock_password_length"
    );
    let set = h.ok("set_lock_password", json!({ "password": "1234" }));
    assert_eq!(set, json!({ "enabled": true, "locked": false }));
    assert_eq!(
        h.error_code(
            "set_lock_password",
            json!({ "current": "0000", "password": "5678" })
        ),
        "lock_wrong_password"
    );

    assert_eq!(
        h.ok("lock_app", json!({})),
        json!({ "enabled": true, "locked": true })
    );
    // Nothing of a service shows while locked.
    let ws = h.first_workspace();
    let id = h.ok(
        "add_service",
        json!({ "input": { "name": "Chat", "url": "https://chat.example.com", "workspaceId": ws } }),
    )["id"]
        .as_str()
        .unwrap()
        .to_string();
    let bounds = json!({ "x": 0, "y": 0, "width": 100, "height": 100 });
    assert_eq!(
        h.error_code("show_service", json!({ "id": id, "bounds": bounds })),
        "locked"
    );
    assert_eq!(
        h.error_code("unlock_app", json!({ "password": "0000" })),
        "lock_wrong_password"
    );
    assert_eq!(
        h.ok("unlock_app", json!({ "password": "1234" })),
        json!({ "enabled": true, "locked": false })
    );

    assert_eq!(
        h.error_code("remove_lock_password", json!({ "current": "0000" })),
        "lock_wrong_password"
    );
    assert_eq!(
        h.ok("remove_lock_password", json!({ "current": "1234" })),
        json!({ "enabled": false, "locked": false })
    );
    // The hash never reaches the interface.
    assert!(!h.ok("get_state", json!({})).to_string().contains("argon2"));
}

#[test]
fn find_needs_a_loaded_service() {
    let h = harness();
    assert_eq!(
        h.error_code(
            "find_in_service",
            json!({ "id": "nope", "query": "x", "backwards": false, "again": false })
        ),
        "webview_error"
    );
}

#[test]
fn stores_the_unread_count() {
    let h = harness();
    h.ok("set_unread_count", json!({ "count": 4 }));
    assert_eq!(h.app.state::<TrayState>().unread(), 4);
    h.ok("set_unread_count", json!({ "count": 0 }));
    assert_eq!(h.app.state::<TrayState>().unread(), 0);
    assert!(h.call("set_unread_count", json!({ "count": -1 })).is_err());
}

#[test]
fn opens_only_recorded_downloads() {
    let h = harness();
    let downloads = h.app.state::<DownloadManager>();
    std::fs::create_dir_all(&h.dir).unwrap();
    let file = h.dir.join("setup.exe");
    std::fs::write(&file, "MZ").unwrap();
    let d = downloads
        .start("s1", "https://a.example/setup.exe", &file)
        .unwrap();

    let state = h.ok("get_state", json!({}));
    assert_eq!(state["downloads"][0]["fileName"], "setup.exe");
    assert_eq!(state["downloads"][0]["state"], "inProgress");
    assert_eq!(state["downloads"][0]["risky"], true);
    assert_eq!(state["downloads"][0].get("path"), None);

    // Unfinished, unknown or programs: never opened.
    assert_eq!(
        h.error_code("open_download", json!({ "id": d.id })),
        "download_missing"
    );
    assert_eq!(
        h.error_code("open_download", json!({ "id": 999 })),
        "download_not_found"
    );
    assert_eq!(
        h.error_code("show_download_in_folder", json!({ "id": 999 })),
        "download_not_found"
    );
    downloads.finish("https://a.example/setup.exe", Some(&file), true);
    assert_eq!(
        h.error_code("open_download", json!({ "id": d.id })),
        "download_unsafe"
    );

    assert_eq!(h.ok("clear_downloads", json!({})), json!([]));
}

fn add(h: &Harness, name: &str) -> String {
    let ws = h.first_workspace();
    h.ok(
        "add_service",
        json!({ "input": { "name": name, "url": "meet.example.com", "workspaceId": ws } }),
    )["id"]
        .as_str()
        .unwrap()
        .to_string()
}

#[test]
fn mutes_services_and_sets_do_not_disturb() {
    let h = harness();
    let id = add(&h, "Chat");
    let config = h.ok("set_service_muted", json!({ "id": id, "muted": true }));
    assert_eq!(config["services"][0]["muted"], true);
    let config = h.ok("set_service_muted", json!({ "id": id, "muted": false }));
    assert_eq!(config["services"][0].get("muted"), None);
    assert_eq!(
        h.error_code("set_service_muted", json!({ "id": "nope", "muted": true })),
        "service_not_found"
    );

    let config = h.ok("set_do_not_disturb", json!({ "enabled": true }));
    assert_eq!(config["doNotDisturb"], true);
    assert!(h.app.state::<ConfigStore>().snapshot().do_not_disturb);
    let config = h.ok("set_do_not_disturb", json!({ "enabled": false }));
    assert_eq!(config.get("doNotDisturb"), None);
}

#[test]
fn answers_microphone_and_camera_requests() {
    let h = harness();
    let meet = add(&h, "Meet");
    let other = add(&h, "Other");
    let requests = h.app.state::<MediaRequests>();
    let first = requests.open(&meet, MediaKind::Camera, "https://meet.example.com");
    let second = requests.open(&meet, MediaKind::Microphone, "https://meet.example.com");
    let elsewhere = requests.open(&other, MediaKind::Microphone, "https://meet.example.com");
    let prompts = h.ok("get_state", json!({}))["permissionPrompts"].clone();
    assert_eq!(prompts.as_array().unwrap().len(), 3);

    // A one-off answer stores nothing and leaves the other requests open.
    let config = h.ok(
        "answer_permission_request",
        json!({ "id": first.id, "allow": true, "remember": false }),
    );
    assert_eq!(config["services"][0].get("mediaPermission"), None);
    assert_eq!(requests.list().len(), 2);
    assert_eq!(
        h.error_code(
            "answer_permission_request",
            json!({ "id": first.id, "allow": true, "remember": false })
        ),
        "permission_request_not_found"
    );

    // A remembered answer is stored and closes the service's other requests
    // from the same origin; another site in the same view is still asked.
    let third = requests.open(&meet, MediaKind::Camera, "https://meet.example.com");
    let foreign = requests.open(&meet, MediaKind::Camera, "https://evil.example");
    let config = h.ok(
        "answer_permission_request",
        json!({ "id": second.id, "allow": false, "remember": true }),
    );
    assert_eq!(config["services"][0]["mediaPermission"], "deny");
    // The service's own site needs no stored origin.
    assert_eq!(config["services"][0].get("mediaOrigin"), None);
    let open: Vec<u64> = requests.list().iter().map(|p| p.id).collect();
    assert_eq!(open, vec![elsewhere.id, foreign.id]);
    assert!(!open.contains(&third.id));

    // Remembering for another site stores that origin.
    let config = h.ok(
        "answer_permission_request",
        json!({ "id": foreign.id, "allow": true, "remember": true }),
    );
    assert_eq!(config["services"][0]["mediaPermission"], "allow");
    assert_eq!(config["services"][0]["mediaOrigin"], "https://evil.example");

    // Changing the permission in the service settings answers waiting requests.
    let config = h.ok(
        "set_media_permission",
        json!({ "id": other, "permission": "allow" }),
    );
    assert_eq!(config["services"][1]["mediaPermission"], "allow");
    assert!(requests.list().is_empty());
    // Settings apply to the service's own site again.
    let config = h.ok(
        "set_media_permission",
        json!({ "id": meet, "permission": "deny" }),
    );
    assert_eq!(config["services"][0].get("mediaOrigin"), None);
    let config = h.ok(
        "set_media_permission",
        json!({ "id": other, "permission": "ask" }),
    );
    assert_eq!(config["services"][1].get("mediaPermission"), None);
    assert!(h
        .call(
            "set_media_permission",
            json!({ "id": other, "permission": "always" })
        )
        .is_err());
}

#[test]
fn history_needs_a_loaded_service() {
    let h = harness();
    assert_eq!(
        h.error_code("go_back", json!({ "id": "nope" })),
        "webview_error"
    );
}

#[test]
fn stores_custom_service_icons() {
    let h = harness();
    let id = add(&h, "Chat");
    let url = h.ok(
        "set_service_icon",
        json!({ "id": id, "data": "iVBORw0KGgo=" }),
    );
    assert_eq!(url, "data:image/png;base64,iVBORw0KGgo=");
    assert_eq!(h.ok("get_state", json!({}))["customIcons"][&id], url);
    assert_eq!(
        h.error_code("set_service_icon", json!({ "id": id, "data": "aGVsbG8=" })),
        "logo_unsupported"
    );
    assert_eq!(
        h.error_code(
            "set_service_icon",
            json!({ "id": "missing", "data": "iVBORw0KGgo=" })
        ),
        "service_not_found"
    );
    h.ok("remove_service_icon", json!({ "id": id }));
    assert_eq!(h.ok("get_state", json!({}))["customIcons"], json!({}));

    // Deleting the service deletes its icon.
    h.ok(
        "set_service_icon",
        json!({ "id": id, "data": "iVBORw0KGgo=" }),
    );
    h.ok("delete_service", json!({ "id": id }));
    assert!(!h
        .dir
        .join("custom-icons")
        .join(format!("{id}.png"))
        .exists());
}

#[test]
fn stores_settings_and_keep_loaded() {
    let h = harness();
    let config = h.ok(
        "update_settings",
        json!({ "theme": "dark", "unloadAfterMinutes": 30, "routeLinks": false, "language": "en", "launchAtLogin": false, "checkUpdates": true, "focusMinutes": 25, "breakMinutes": 5 }),
    );
    assert_eq!(config["theme"], "dark");
    assert_eq!(config["unloadAfterMinutes"], 30);
    assert_eq!(config["routeLinks"], false);
    assert_eq!(config["language"], "en");
    assert_eq!(
        h.error_code(
            "update_settings",
            json!({ "theme": "light", "unloadAfterMinutes": 1, "routeLinks": true, "language": null, "launchAtLogin": false, "checkUpdates": true, "focusMinutes": 25, "breakMinutes": 5 })
        ),
        "invalid_idle_time"
    );
    let config = h.ok(
        "update_settings",
        json!({ "theme": "system", "unloadAfterMinutes": null, "routeLinks": true, "language": null, "launchAtLogin": false, "checkUpdates": true, "focusMinutes": 25, "breakMinutes": 5 }),
    );
    assert!(config.get("theme").is_none());
    assert!(config.get("unloadAfterMinutes").is_none());
    assert!(config.get("routeLinks").is_none());
    assert!(config.get("language").is_none());
    let state = h.ok("get_state", json!({}));
    assert!(["es", "en"].contains(&state["systemLanguage"].as_str().unwrap()));

    let id = add(&h, "Mail");
    let config = h.ok("set_keep_loaded", json!({ "id": id, "keep": true }));
    assert_eq!(config["services"][0]["keepLoaded"], true);
    assert_eq!(
        h.error_code("set_keep_loaded", json!({ "id": "missing", "keep": true })),
        "service_not_found"
    );
    // Nothing is loaded in the mock runtime.
    assert_eq!(h.ok("unload_idle_now", json!({})), 0);
}

#[cfg(target_os = "linux")]
#[test]
fn reports_memory_usage() {
    let h = harness();
    let usage = h.ok("get_memory_usage", json!({}));
    assert!(usage["totalBytes"].as_u64().unwrap() > 0);
}

#[test]
fn mutes_audio_and_disables_services() {
    let h = harness();
    let id = add(&h, "Radio");
    let config = h.ok(
        "set_service_audio_muted",
        json!({ "id": id, "muted": true }),
    );
    assert_eq!(config["services"][0]["audioMuted"], true);

    let config = h.ok(
        "set_service_disabled",
        json!({ "id": id, "disabled": true }),
    );
    assert_eq!(config["services"][0]["disabled"], true);
    // Showing a disabled service selects it but loads nothing.
    let bounds = json!({ "x": 0, "y": 0, "width": 800, "height": 600 });
    let config = h.ok("show_service", json!({ "id": id, "bounds": bounds }));
    assert_eq!(
        config["selectedServiceByWorkspace"][h.first_workspace()],
        id
    );
    assert_eq!(h.ok("get_state", json!({}))["views"], json!({}));
    assert_eq!(
        h.error_code("retry_service", json!({ "id": id, "bounds": bounds })),
        "service_disabled"
    );
    let config = h.ok(
        "set_service_disabled",
        json!({ "id": id, "disabled": false }),
    );
    assert!(config["services"][0].get("disabled").is_none());
    assert_eq!(
        h.error_code(
            "set_service_disabled",
            json!({ "id": "missing", "disabled": true })
        ),
        "service_not_found"
    );
}

#[test]
fn navigates_services_only_within_their_site() {
    let h = harness();
    let id = add(&h, "Meet");
    // Not loaded: nothing to navigate, but the address is still checked.
    h.ok(
        "navigate_service",
        json!({ "id": id, "url": "https://meet.example.com/abc" }),
    );
    assert_eq!(
        h.error_code(
            "navigate_service",
            json!({ "id": id, "url": "https://evil.example/" })
        ),
        "url_invalid"
    );
    assert_eq!(
        h.error_code(
            "navigate_service",
            json!({ "id": id, "url": "javascript:alert(1)" })
        ),
        "url_invalid"
    );
}

#[test]
fn reorders_workspaces_and_moves_services_between_them() {
    let h = harness();
    let first = h.first_workspace();
    let second = h.ok("create_workspace", json!({ "name": "Casa" }))["workspaces"][1]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let config = h.ok(
        "reorder_workspaces",
        json!({ "orderedIds": [second, first] }),
    );
    assert_eq!(config["workspaces"][0]["id"], second);
    assert_eq!(
        h.error_code("reorder_workspaces", json!({ "orderedIds": [first] })),
        "invalid_order"
    );
    assert_eq!(
        h.error_code(
            "reorder_workspaces",
            json!({ "orderedIds": [first, first] })
        ),
        "invalid_order"
    );

    let service = h.ok(
        "add_service",
        json!({ "input": { "name": "Chat", "url": "chat.example.com", "workspaceId": first } }),
    )["id"]
        .as_str()
        .unwrap()
        .to_string();
    let config = h.ok(
        "move_service_to_workspace",
        json!({ "id": service, "workspaceId": second }),
    );
    assert_eq!(config["services"][0]["workspaceId"], second);
    assert_eq!(
        h.error_code(
            "move_service_to_workspace",
            json!({ "id": service, "workspaceId": "missing" })
        ),
        "workspace_not_found"
    );
}

#[test]
fn sets_the_proxy_and_user_agent_of_a_service() {
    let h = harness();
    let id = add(&h, "Intranet");
    let config = h.ok(
        "set_service_network",
        json!({ "id": id, "proxy": "socks5://127.0.0.1:1080", "userAgent": " Mozilla/5.0 Test " }),
    );
    assert_eq!(config["services"][0]["proxy"], "socks5://127.0.0.1:1080");
    assert_eq!(config["services"][0]["userAgent"], "Mozilla/5.0 Test");
    assert_eq!(
        h.error_code(
            "set_service_network",
            json!({ "id": id, "proxy": "ftp://proxy:21", "userAgent": "" })
        ),
        "proxy_invalid"
    );
    assert_eq!(
        h.error_code(
            "set_service_network",
            json!({ "id": id, "proxy": "", "userAgent": "a\nb" })
        ),
        "user_agent_invalid"
    );
    let config = h.ok(
        "set_service_network",
        json!({ "id": id, "proxy": "", "userAgent": "" }),
    );
    assert!(config["services"][0].get("proxy").is_none());
    assert!(config["services"][0].get("userAgent").is_none());
}

#[test]
fn trusts_only_the_certificate_on_the_error_card() {
    use crate::certificates::{CertificateInfo, CertificateProblem};
    use crate::views::ViewStatus;
    let h = harness();
    let id = add(&h, "Panel");
    let trust =
        |fingerprint: &str| json!({ "id": id, "host": "panel.lan", "fingerprint": fingerprint });
    // Nothing was rejected yet.
    assert_eq!(
        h.error_code("trust_certificate", trust("AA:BB")),
        "certificate_not_pending"
    );
    let failure = |problems: Vec<CertificateProblem>| ViewStatus::Failed {
        code: "tls_error".into(),
        detail: String::new(),
        url: "https://panel.lan/login".into(),
        certificate: Some(Box::new(CertificateInfo {
            host: "panel.lan".into(),
            fingerprint: "AA:BB".into(),
            subject: None,
            issuer: None,
            expires: None,
            problems,
            changed: false,
        })),
    };
    let views = h.app.state::<ViewManager>();
    views.record_failure(&id, failure(vec![CertificateProblem::UnknownAuthority]));
    assert_eq!(
        h.error_code("trust_certificate", trust("CC:DD")),
        "certificate_not_pending"
    );
    let config = h.ok("trust_certificate", trust("AA:BB"));
    assert_eq!(
        config["services"][0]["trustedCertificates"],
        json!([{ "host": "panel.lan", "fingerprint": "AA:BB" }])
    );
    // A renewed certificate replaces the old one for that host.
    views.record_failure(&id, {
        let ViewStatus::Failed {
            certificate: Some(mut c),
            ..
        } = failure(vec![])
        else {
            unreachable!()
        };
        c.fingerprint = "EE:FF".into();
        ViewStatus::Failed {
            code: "tls_error".into(),
            detail: String::new(),
            url: "https://panel.lan/".into(),
            certificate: Some(c),
        }
    });
    let config = h.ok("trust_certificate", trust("EE:FF"));
    assert_eq!(
        config["services"][0]["trustedCertificates"],
        json!([{ "host": "panel.lan", "fingerprint": "EE:FF" }])
    );
    // Revoked certificates are never trusted.
    views.record_failure(&id, failure(vec![CertificateProblem::Revoked]));
    assert_eq!(
        h.error_code("trust_certificate", trust("AA:BB")),
        "certificate_not_pending"
    );
    let config = h.ok(
        "remove_trusted_certificate",
        json!({ "id": id, "host": "panel.lan" }),
    );
    assert!(config["services"][0].get("trustedCertificates").is_none());
}

#[test]
fn launches_at_login_and_reports_updates() {
    let h = harness();
    let settings = |launch: bool, check: bool| {
        json!({ "theme": "system", "unloadAfterMinutes": null, "routeLinks": true, "language": null,
                "launchAtLogin": launch, "checkUpdates": check, "focusMinutes": 25, "breakMinutes": 5 })
    };
    let autostart = h.app.state::<crate::autostart::Autostart>();
    let config = h.ok("update_settings", settings(true, false));
    assert_eq!(config["launchAtLogin"], true);
    assert_eq!(config["checkUpdates"], false);
    assert!(autostart.is_set());
    let config = h.ok("update_settings", settings(false, true));
    assert!(config.get("launchAtLogin").is_none());
    assert!(config.get("checkUpdates").is_none());
    assert!(!autostart.is_set());

    // Without the updater configuration (any build but a release), updates
    // are not available.
    let state = h.ok("get_state", json!({}));
    assert_eq!(state["updates"]["supported"], false);
    assert_eq!(state["updates"]["checks"], false);
    assert!(state["updates"]["currentVersion"].is_string());
    assert_eq!(
        h.error_code("check_for_updates", json!({})),
        "updates_unsupported"
    );
    assert_eq!(
        h.error_code("install_update", json!({})),
        "updates_unsupported"
    );
    assert_eq!(
        h.error_code("open_release_page", json!({})),
        "updates_unsupported"
    );
}

#[test]
fn previews_and_imports_an_export() {
    let h = harness();
    let export = json!({
        "format": "portelo-config",
        "version": 1,
        "workspaces": [
            { "name": "personal", "services": [{ "name": "Chat", "url": "chat.example.com" }] },
            { "name": "Work", "services": [{ "name": "Panel", "url": "https://panel.lan/",
              "mediaPermission": "allow" }] }
        ],
        "settings": { "theme": "dark", "routeLinks": false }
    })
    .to_string();
    let preview = h.ok("preview_config_import", json!({ "content": export }));
    assert_eq!(preview["workspaces"], 1);
    assert_eq!(preview["services"], 2);
    assert_eq!(
        preview["sensitive"],
        json!([{ "kind": "media", "service": "Panel", "origin": "https://panel.lan" }])
    );
    assert_eq!(preview["settings"]["theme"], "dark");
    // The preview changes nothing.
    let state = h.ok("get_state", json!({}));
    assert_eq!(state["config"]["services"], json!([]));

    let summary = h.ok(
        "import_config",
        json!({ "content": export, "keepSensitive": false }),
    );
    assert_eq!(summary["services"], 2);
    let config = &h.ok("get_state", json!({}))["config"];
    assert_eq!(config["workspaces"].as_array().unwrap().len(), 2);
    assert_eq!(config["services"][0]["url"], "https://chat.example.com/");
    // Unless asked, a device permission in the file is not kept.
    assert!(config["services"][1].get("mediaPermission").is_none());
    // Settings are left to the interface.
    assert!(config.get("theme").is_none());

    let again = h.ok(
        "import_config",
        json!({ "content": export, "keepSensitive": true }),
    );
    assert_eq!(again["skipped"], 2);
    assert_eq!(
        h.error_code(
            "import_config",
            json!({ "content": "{}", "keepSensitive": false })
        ),
        "import_invalid"
    );
}

#[test]
fn sets_notification_hours_and_the_pomodoro() {
    let h = harness();
    let config = h.ok("get_state", json!({}))["config"].clone();
    let ws = config["workspaces"][0]["id"].as_str().unwrap().to_string();
    let config = h.ok(
        "set_workspace_hours",
        json!({ "id": ws, "hours": { "days": [4, 0, 1], "from": 540, "to": 1080 } }),
    );
    assert_eq!(
        config["workspaces"][0]["notificationHours"],
        json!({ "days": [0, 1, 4], "from": 540, "to": 1080 })
    );
    assert_eq!(
        h.error_code(
            "set_workspace_hours",
            json!({ "id": ws, "hours": { "days": [], "from": 0, "to": 60 } })
        ),
        "invalid_hours"
    );
    let config = h.ok("set_workspace_hours", json!({ "id": ws, "hours": null }));
    assert!(config["workspaces"][0].get("notificationHours").is_none());

    let service = h.ok(
        "add_service",
        json!({ "input": { "name": "Chat", "url": "chat.example.com", "workspaceId": ws } }),
    );
    let id = service["id"].as_str().unwrap();
    let config = h.ok(
        "set_notify_during_focus",
        json!({ "id": id, "allowed": true }),
    );
    assert_eq!(config["services"][0]["notifyDuringFocus"], true);

    let settings = |focus: u32, pause: u32| {
        json!({ "theme": "system", "unloadAfterMinutes": null, "routeLinks": true, "language": null,
                "launchAtLogin": false, "checkUpdates": true, "focusMinutes": focus, "breakMinutes": pause })
    };
    assert_eq!(
        h.error_code("update_settings", settings(4, 5)),
        "invalid_focus_time"
    );
    assert_eq!(
        h.error_code("update_settings", settings(25, 61)),
        "invalid_break_time"
    );
    let config = h.ok("update_settings", settings(50, 10));
    assert_eq!(
        (
            config["focusMinutes"].as_u64(),
            config["breakMinutes"].as_u64()
        ),
        (Some(50), Some(10))
    );

    assert_eq!(h.ok("get_state", json!({}))["focus"], Value::Null);
    let status = h.ok("start_focus", json!({}));
    assert_eq!(
        (status["phase"].as_str(), status["minutes"].as_u64()),
        (Some("focus"), Some(50))
    );
    assert_eq!(h.ok("get_state", json!({}))["focus"]["phase"], "focus");
    let status = h.ok("end_focus_phase", json!({ "stop": false }));
    assert_eq!(
        (status["phase"].as_str(), status["minutes"].as_u64()),
        (Some("break"), Some(10))
    );
    assert_eq!(
        h.ok("end_focus_phase", json!({ "stop": false })),
        Value::Null
    );
    h.ok("start_focus", json!({}));
    assert_eq!(
        h.ok("end_focus_phase", json!({ "stop": true })),
        Value::Null
    );
    assert_eq!(h.ok("get_state", json!({}))["focus"], Value::Null);
}

#[test]
fn keeps_reminders() {
    let h = harness();
    let ws = h.ok("get_state", json!({}))["config"]["workspaces"][0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let service = h.ok(
        "add_service",
        json!({ "input": { "name": "Correo", "url": "mail.example.com", "workspaceId": ws } }),
    );
    let service_id = service["id"].as_str().unwrap().to_string();
    let config = h.ok(
        "add_reminder",
        json!({ "input": { "text": "Enviar email a Luis", "due": 4_102_444_800_000_i64, "repeat": "weekly", "serviceId": service_id } }),
    );
    let reminder = &config["reminders"][0];
    assert_eq!(reminder["text"], "Enviar email a Luis");
    assert_eq!(reminder["repeat"], "weekly");
    let id = reminder["id"].as_str().unwrap().to_string();
    assert_eq!(
        h.error_code(
            "add_reminder",
            json!({ "input": { "text": "", "due": null, "repeat": "never", "serviceId": null } })
        ),
        "reminder_text_empty"
    );

    let config = h.ok(
        "update_reminder",
        json!({ "id": id, "input": { "text": "Llamar a Ana", "due": null, "repeat": "never", "serviceId": null } }),
    );
    assert_eq!(config["reminders"][0]["text"], "Llamar a Ana");
    assert!(config["reminders"][0].get("due").is_none());
    let config = h.ok("snooze_reminder", json!({ "id": id, "minutes": 10 }));
    assert!(config["reminders"][0]["snoozedUntil"].is_i64());
    let config = h.ok("set_reminder_done", json!({ "id": id, "done": true }));
    assert_eq!(config["reminders"][0]["done"], true);
    let config = h.ok("clear_done_reminders", json!({}));
    assert!(config.get("reminders").is_none());
    assert_eq!(
        h.error_code("delete_reminder", json!({ "id": id })),
        "reminder_not_found"
    );

    // A reminder of a deleted service stays, without it.
    h.ok(
        "add_reminder",
        json!({ "input": { "text": "Responder", "due": null, "repeat": "never", "serviceId": service_id } }),
    );
    let config = h.ok("delete_service", json!({ "id": service_id }));
    assert_eq!(config["reminders"][0]["text"], "Responder");
    assert!(config["reminders"][0].get("serviceId").is_none());
    let rid = config["reminders"][0]["id"].as_str().unwrap();
    let config = h.ok("delete_reminder", json!({ "id": rid }));
    assert!(config.get("reminders").is_none());
}

/// Talks to the agent server like an MCP client.
struct Agent {
    url: String,
    token: String,
    session: Option<String>,
    client: reqwest::Client,
}

impl Agent {
    async fn post(&self, body: Value, extra: &[(&str, &str)]) -> reqwest::Response {
        let mut request = self
            .client
            .post(&self.url)
            .bearer_auth(&self.token)
            .header("Accept", "application/json, text/event-stream")
            .json(&body);
        if let Some(session) = &self.session {
            request = request.header("Mcp-Session-Id", session);
        }
        for (name, value) in extra {
            request = request.header(*name, *value);
        }
        request.send().await.unwrap()
    }

    async fn call(&self, tool: &str, arguments: Value) -> (bool, String) {
        let reply: Value = self
            .post(
                json!({ "jsonrpc": "2.0", "id": 7, "method": "tools/call", "params": { "name": tool, "arguments": arguments } }),
                &[],
            )
            .await
            .json()
            .await
            .unwrap();
        let result = &reply["result"];
        (
            result["isError"].as_bool().unwrap(),
            result["content"][0]["text"].as_str().unwrap().to_string(),
        )
    }
}

#[test]
fn outside_agents_use_only_the_shared_services_within_their_access() {
    let h = harness();
    let ws = h.first_workspace();
    let add = |name: &str, url: &str| {
        h.ok(
            "add_service",
            json!({ "input": { "name": name, "url": url, "workspaceId": ws } }),
        )["id"]
            .as_str()
            .unwrap()
            .to_string()
    };
    let mail = add("Mail", "mail.example.com");
    let chat = add("Chat", "chat.example.com");
    let notes = add("Notes", "notes.example.com");
    h.ok(
        "set_service_mcp_shared",
        json!({ "id": mail, "shared": true }),
    );
    h.ok(
        "set_service_mcp_shared",
        json!({ "id": notes, "shared": true }),
    );
    h.ok(
        "set_service_ai_access",
        json!({ "id": notes, "access": "read" }),
    );
    let config = h.ok("get_state", json!({}))["config"].clone();
    assert_eq!(config["services"][0]["mcpShared"], true);
    assert_eq!(config["services"][1].get("mcpShared"), None);

    assert_eq!(
        h.error_code("set_mcp_settings", json!({ "enabled": true, "port": 80 })),
        "mcp_port_invalid"
    );
    let status = h.ok("mcp_status", json!({}));
    assert_eq!(status["port"], Value::Null);
    let port = crate::mcp::start_on_free_port(h.app.handle()).unwrap();
    let status = h.ok("mcp_status", json!({}));
    assert_eq!(status["port"], port);
    let mut agent = Agent {
        url: format!("http://127.0.0.1:{port}/mcp"),
        token: status["token"].as_str().unwrap().to_string(),
        session: None,
        client: reqwest::Client::new(),
    };
    let handle = h.app.handle().clone();

    let (approval_id, pending) = tauri::async_runtime::block_on(async {
        let initialize = json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {
            "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": { "name": "test-agent", "version": "1" } } });

        // No token, a wrong one, a web page, another host name.
        let plain = agent
            .client
            .post(&agent.url)
            .json(&initialize)
            .send()
            .await
            .unwrap();
        assert_eq!(plain.status(), 401);
        let wrong = agent
            .client
            .post(&agent.url)
            .bearer_auth("0".repeat(64))
            .json(&initialize)
            .send()
            .await
            .unwrap();
        assert_eq!(wrong.status(), 401);
        let page = agent
            .post(initialize.clone(), &[("Origin", "https://evil.example")])
            .await;
        assert_eq!(page.status(), 403);
        let rebound = agent
            .post(
                initialize.clone(),
                &[("Host", &format!("evil.example:{port}"))],
            )
            .await;
        assert_eq!(rebound.status(), 403);
        let stream = agent
            .client
            .get(&agent.url)
            .bearer_auth(&agent.token)
            .send()
            .await
            .unwrap();
        assert_eq!(stream.status(), 405);

        let response = agent.post(initialize, &[]).await;
        assert_eq!(response.status(), 200);
        agent.session = Some(
            response.headers()["mcp-session-id"]
                .to_str()
                .unwrap()
                .to_string(),
        );
        let reply: Value = response.json().await.unwrap();
        assert_eq!(reply["result"]["protocolVersion"], "2025-06-18");
        assert_eq!(reply["result"]["serverInfo"]["name"], "portelo");
        let notified = agent
            .post(
                json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }),
                &[],
            )
            .await;
        assert_eq!(notified.status(), 202);
        let tools: Value = agent
            .post(
                json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" }),
                &[],
            )
            .await
            .json()
            .await
            .unwrap();
        assert_eq!(tools["result"]["tools"].as_array().unwrap().len(), 7);
        let unknown: Value = agent
            .post(json!({ "jsonrpc": "2.0", "id": 3, "method": "tools/call", "params": { "name": "eval" } }), &[])
            .await
            .json()
            .await
            .unwrap();
        assert_eq!(unknown["error"]["code"], -32602);

        let (failed, text) = agent.call("list_services", json!({})).await;
        assert!(!failed);
        let listed: Value = serde_json::from_str(&text).unwrap();
        let names: Vec<&str> = listed["services"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| s["name"].as_str().unwrap())
            .collect();
        assert_eq!(names, ["Mail", "Notes"]);
        assert_eq!(listed["services"][0]["access"], "ask");
        assert_eq!(listed["services"][0]["open"], false);
        assert_eq!(listed["services"][1]["access"], "read");

        let (failed, text) = agent.call("read_page", json!({ "service_id": chat })).await;
        assert!(failed);
        assert!(text.starts_with("No shared service"), "{text}");
        let (failed, text) = agent.call("read_page", json!({ "service_id": mail })).await;
        assert!(failed);
        assert_eq!(
            text,
            "Mail is not open in Portelo. Ask the user to open it."
        );
        let (failed, text) = agent
            .call("click", json!({ "service_id": notes, "element_id": 1 }))
            .await;
        assert!(failed);
        assert_eq!(text, "The user lets agents only read Notes.");

        // An action on a control is shown with the control's current label,
        // which needs the page open.
        let (failed, text) = agent
            .call("click", json!({ "service_id": mail, "element_id": 4 }))
            .await;
        assert!(failed);
        assert_eq!(
            text,
            "Mail is not open in Portelo. Ask the user to open it."
        );

        // An action in a service with "ask" access waits for the user.
        let pending = tauri::async_runtime::spawn({
            let agent = Agent {
                url: agent.url.clone(),
                token: agent.token.clone(),
                session: agent.session.clone(),
                client: agent.client.clone(),
            };
            let mail = mail.clone();
            async move {
                agent
                    .call(
                        "press_key",
                        json!({
                            "service_id": mail,
                            "key": "Enter",
                            "expect_label": "x",
                            "approval_token": "x",
                            "unknown": true
                        }),
                    )
                    .await
            }
        });
        let approval = loop {
            if let Some(approval) = handle.state::<crate::mcp::Mcp>().approvals().pop() {
                break approval;
            }
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        };
        assert_eq!(approval.client, "test-agent");
        assert_eq!(approval.tool, "press_key");
        assert_eq!(approval.arguments, json!({ "key": "Enter" }));
        assert_eq!(approval.element_label, None);
        assert_eq!(approval.service_id, mail);
        (approval.id, pending)
    });
    let waiting = h.ok("get_state", json!({}))["mcpApprovals"].clone();
    assert_eq!(waiting[0]["id"], approval_id);
    h.ok(
        "answer_mcp_approval",
        json!({ "id": approval_id, "allow": false }),
    );
    assert_eq!(
        h.error_code(
            "answer_mcp_approval",
            json!({ "id": approval_id, "allow": true })
        ),
        "mcp_approval_not_found"
    );
    let (failed, text) = tauri::async_runtime::block_on(pending).unwrap();
    assert!(failed);
    assert_eq!(text, "The user did not allow this action.");

    let activity = h.ok("mcp_activity", json!({}));
    let outcomes: Vec<(&str, &str)> = activity
        .as_array()
        .unwrap()
        .iter()
        .map(|a| (a["tool"].as_str().unwrap(), a["outcome"].as_str().unwrap()))
        .collect();
    assert_eq!(
        outcomes,
        [
            ("press_key", "denied"),
            ("click", "failed"),
            ("click", "denied"),
            ("read_page", "failed"),
            ("list_services", "done")
        ]
    );
    assert_eq!(activity[0]["client"], "test-agent");

    // A new token turns the old one away.
    let old = agent.token.clone();
    let fresh = h.ok("regenerate_mcp_token", json!({}))["token"]
        .as_str()
        .unwrap()
        .to_string();
    assert_ne!(fresh, old);
    tauri::async_runtime::block_on(async {
        let ping = json!({ "jsonrpc": "2.0", "id": 9, "method": "ping" });
        assert_eq!(agent.post(ping.clone(), &[]).await.status(), 401);
        agent.token = fresh;
        assert_eq!(agent.post(ping, &[]).await.status(), 200);
    });

    // Turned off, it closes the connection the agent keeps alive too.
    h.ok(
        "set_mcp_settings",
        json!({ "enabled": false, "port": 47821 }),
    );
    assert_eq!(h.ok("mcp_status", json!({}))["port"], Value::Null);
    tauri::async_runtime::block_on(async {
        let ping = json!({ "jsonrpc": "2.0", "id": 10, "method": "ping" });
        let sent = agent
            .client
            .post(&agent.url)
            .bearer_auth(&agent.token)
            .json(&ping)
            .send()
            .await;
        assert!(sent.is_err(), "{sent:?}");
    })
}
