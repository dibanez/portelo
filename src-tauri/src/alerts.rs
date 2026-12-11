//! Portelo's own desktop notifications: a reminder that is due, or the end of
//! a pomodoro phase. They show even with "do not disturb": the user asked
//! for them. Clicking a reminder's notification brings Portelo forward on it.

use tauri::{AppHandle, Emitter, EventTarget, Runtime};

use crate::views::MAIN_WEBVIEW;

pub const REMINDER_CLICKED_EVENT: &str = "reminder-clicked";

/// Shows a notification; `reminder` is the reminder it is about, if any.
pub fn show<R: Runtime>(app: &AppHandle<R>, title: &str, body: &str, reminder: Option<&str>) {
    #[cfg(test)]
    {
        let _ = (app, title, body, reminder);
    }
    #[cfg(all(not(test), target_os = "linux"))]
    linux::show(app, title, body, reminder);
    #[cfg(all(not(test), target_os = "windows"))]
    {
        // A toast needs the identity of an installed app; clicks do not
        // come back from it.
        let _ = reminder;
        if let Err(e) = notify_rust::Notification::new()
            .app_id(&app.config().identifier)
            .summary(title)
            .body(body)
            .show()
        {
            log::warn!("cannot show a notification: {e}");
        }
    }
    #[cfg(all(not(test), target_os = "macos"))]
    crate::user_notifications::show_own(app, title, body, reminder);
}

/// Brings Portelo forward, on the reminder if the notification was one.
#[cfg_attr(any(test, target_os = "windows"), allow(dead_code))]
pub fn clicked<R: Runtime>(app: &AppHandle<R>, reminder: Option<&str>) {
    crate::tray::show_main(app);
    if let Some(id) = reminder {
        let _ = app.emit_to(
            EventTarget::webview(MAIN_WEBVIEW),
            REMINDER_CLICKED_EVENT,
            serde_json::json!({ "id": id }),
        );
    }
}

#[cfg(all(not(test), target_os = "linux"))]
mod linux {
    use tauri::{AppHandle, Runtime};

    pub fn show<R: Runtime>(app: &AppHandle<R>, title: &str, body: &str, reminder: Option<&str>) {
        // The icon installed with Portelo: the Flatpak's is named after its id.
        let icon = std::env::var("FLATPAK_ID").unwrap_or_else(|_| "portelo".into());
        let shown = notify_rust::Notification::new()
            .appname("Portelo")
            .icon(&icon)
            .summary(title)
            .body(body)
            .action("default", "Portelo")
            .show();
        let handle = match shown {
            Ok(handle) => handle,
            Err(e) => {
                log::warn!("cannot show a notification: {e}");
                return;
            }
        };
        // Waiting for a click blocks until the notification goes away.
        let (app, reminder) = (app.clone(), reminder.map(str::to_string));
        let spawned = std::thread::Builder::new()
            .name("notification".into())
            .spawn(move || {
                handle.wait_for_action(|action| {
                    if action == "default" {
                        let main = app.clone();
                        let _ = app.run_on_main_thread(move || {
                            super::clicked(&main, reminder.as_deref());
                        });
                    }
                });
            });
        if let Err(e) = spawned {
            log::warn!("cannot wait for a notification click: {e}");
        }
    }
}
