//! macOS notifications for the web notifications of service pages: WKWebView
//! has none, so `wkwebview.js` turns `new Notification()` into a message and
//! this shows it with the system's notification center. Clicking one opens
//! its service and tells the page, as a browser would.

use std::{
    collections::HashMap,
    sync::{Mutex, OnceLock},
};

use block2::RcBlock;
use objc2::{
    define_class, msg_send,
    rc::Retained,
    runtime::{Bool, NSObjectProtocol, ProtocolObject},
    AllocAnyThread, DefinedClass,
};
use objc2_foundation::{NSArray, NSBundle, NSError, NSObject, NSString};
use objc2_user_notifications::{
    UNAuthorizationOptions, UNMutableNotificationContent, UNNotification,
    UNNotificationPresentationOptions, UNNotificationRequest, UNNotificationResponse,
    UNNotificationSound, UNUserNotificationCenter, UNUserNotificationCenterDelegate,
};
use tauri::{AppHandle, Emitter, EventTarget, Manager, Runtime};

use crate::views::{MAIN_WEBVIEW, NOTIFICATION_EVENT};

/// A web notification of a service page.
pub struct WebNotification {
    pub service_id: String,
    pub service_name: String,
    /// The page's own id for it, to tell the page about a click.
    pub page_id: String,
    pub title: String,
    pub body: String,
    /// Notifications with the same tag replace each other.
    pub tag: String,
    pub sound: bool,
}

/// The page number of each notification shown, by its identifier.
static SHOWN: Mutex<Option<HashMap<String, String>>> = Mutex::new(None);

fn shown() -> std::sync::MutexGuard<'static, Option<HashMap<String, String>>> {
    SHOWN
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// The notification's identifier: `<service>/<tag>`, so that a tag
/// replaces the previous notification, or `<service>/#<page id>`.
fn identifier(service_id: &str, tag: &str, page_id: &str) -> String {
    if tag.is_empty() {
        format!("{service_id}/#{page_id}")
    } else {
        format!("{service_id}/{tag}")
    }
}

/// The notification center needs an app bundle: a bare executable (a
/// development build) has none and would crash it.
fn available() -> bool {
    let bundle = NSBundle::mainBundle();
    bundle.bundleIdentifier().is_some() && bundle.bundlePath().to_string().ends_with(".app")
}

/// Shows a web notification. The first one asks the user for permission.
pub fn show<R: Runtime>(app: &AppHandle<R>, notification: WebNotification) {
    if !available() {
        log::info!(
            "no app bundle: notification of {} not shown",
            notification.service_id
        );
        return;
    }
    install_delegate(app);
    let id = identifier(
        &notification.service_id,
        &notification.tag,
        &notification.page_id,
    );
    shown()
        .get_or_insert_with(HashMap::new)
        .insert(id.clone(), notification.page_id.clone());

    let content = UNMutableNotificationContent::new();
    let title = if notification.title.is_empty() {
        &notification.service_name
    } else {
        &notification.title
    };
    content.setTitle(&NSString::from_str(title));
    content.setSubtitle(&NSString::from_str(&notification.service_name));
    content.setBody(&NSString::from_str(&notification.body));
    content.setThreadIdentifier(&NSString::from_str(&notification.service_id));
    if notification.sound {
        content.setSound(Some(&UNNotificationSound::defaultSound()));
    }
    let request = UNNotificationRequest::requestWithIdentifier_content_trigger(
        &NSString::from_str(&id),
        &content,
        None,
    );

    let center = UNUserNotificationCenter::currentNotificationCenter();
    // Asks only the first time; later the answer comes at once.
    let add_to = center.clone();
    let then = RcBlock::new(move |granted: Bool, _error: *mut NSError| {
        if granted.as_bool() {
            add_to.addNotificationRequest_withCompletionHandler(&request, None);
        } else {
            log::info!("notifications are not allowed for Portelo");
        }
    });
    center.requestAuthorizationWithOptions_completionHandler(
        UNAuthorizationOptions::Alert | UNAuthorizationOptions::Sound,
        &then,
    );
}

/// Prefix of the identifiers of Portelo's own notifications; a service id
/// never contains a colon.
const OWN_PREFIX: &str = "portelo:";

/// Shows one of Portelo's own notifications (a reminder or the pomodoro).
#[cfg_attr(test, allow(dead_code))]
pub fn show_own<R: Runtime>(app: &AppHandle<R>, title: &str, body: &str, reminder: Option<&str>) {
    if !available() {
        log::info!("no app bundle: notification \"{title}\" not shown");
        return;
    }
    install_delegate(app);
    let id = format!("{OWN_PREFIX}{}", reminder.unwrap_or("pomodoro"));
    let content = UNMutableNotificationContent::new();
    content.setTitle(&NSString::from_str(title));
    content.setBody(&NSString::from_str(body));
    content.setSound(Some(&UNNotificationSound::defaultSound()));
    let request = UNNotificationRequest::requestWithIdentifier_content_trigger(
        &NSString::from_str(&id),
        &content,
        None,
    );
    let center = UNUserNotificationCenter::currentNotificationCenter();
    let add_to = center.clone();
    let then = RcBlock::new(move |granted: Bool, _error: *mut NSError| {
        if granted.as_bool() {
            add_to.addNotificationRequest_withCompletionHandler(&request, None);
        }
    });
    center.requestAuthorizationWithOptions_completionHandler(
        UNAuthorizationOptions::Alert | UNAuthorizationOptions::Sound,
        &then,
    );
}

/// Removes a notification the page closed.
pub fn close(service_id: &str, tag: &str, page_id: &str) {
    if !available() {
        return;
    }
    let id = identifier(service_id, tag, page_id);
    // Only the notification on screen under that identifier: a later one
    // with the same tag replaced the one the page closes.
    let current = shown().as_mut().is_some_and(|shown| {
        let current = shown.get(&id).is_some_and(|shown| shown == page_id);
        if current {
            shown.remove(&id);
        }
        current
    });
    if !current {
        return;
    }
    let identifiers = NSArray::from_retained_slice(&[NSString::from_str(&id)]);
    UNUserNotificationCenter::currentNotificationCenter()
        .removeDeliveredNotificationsWithIdentifiers(&identifiers);
}

/// Called with the identifier of a clicked notification.
type ClickHandler = dyn Fn(String) + Send + Sync;

define_class!(
    #[unsafe(super(NSObject))]
    #[name = "PorteloNotificationDelegate"]
    #[ivars = Box<ClickHandler>]
    struct NotificationDelegate;

    unsafe impl NSObjectProtocol for NotificationDelegate {}

    unsafe impl UNUserNotificationCenterDelegate for NotificationDelegate {
        /// Notifications show even while Portelo is the active app: the
        /// service that sent one is usually not the one on screen.
        #[unsafe(method(userNotificationCenter:willPresentNotification:withCompletionHandler:))]
        fn will_present(
            &self,
            _center: &UNUserNotificationCenter,
            _notification: &UNNotification,
            handler: &block2::DynBlock<dyn Fn(UNNotificationPresentationOptions)>,
        ) {
            handler.call((UNNotificationPresentationOptions::Banner
                | UNNotificationPresentationOptions::List
                | UNNotificationPresentationOptions::Sound,));
        }

        #[unsafe(method(userNotificationCenter:didReceiveNotificationResponse:withCompletionHandler:))]
        fn did_receive_response(
            &self,
            _center: &UNUserNotificationCenter,
            response: &UNNotificationResponse,
            handler: &block2::DynBlock<dyn Fn()>,
        ) {
            let id = response.notification().request().identifier().to_string();
            (self.ivars())(id);
            handler.call(());
        }
    }
);

/// Makes Portelo the notification center's delegate, once.
fn install_delegate<R: Runtime>(app: &AppHandle<R>) {
    static INSTALLED: OnceLock<()> = OnceLock::new();
    INSTALLED.get_or_init(|| {
        let app = app.clone();
        let on_click: Box<ClickHandler> = Box::new(move |id: String| {
            let main = app.clone();
            let _ = app.run_on_main_thread(move || clicked(&main, &id));
        });
        let delegate = NotificationDelegate::alloc().set_ivars(on_click);
        // SAFETY: NSObject's designated initializer.
        let delegate: Retained<NotificationDelegate> = unsafe { msg_send![super(delegate), init] };
        UNUserNotificationCenter::currentNotificationCenter()
            .setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
        // The delegate is a weak property: keep it for the whole session.
        std::mem::forget(delegate);
    });
}

/// Brings Portelo forward on its service and tells the page.
fn clicked<R: Runtime>(app: &AppHandle<R>, id: &str) {
    if let Some(own) = id.strip_prefix(OWN_PREFIX) {
        crate::alerts::clicked(app, (own != "pomodoro").then_some(own));
        return;
    }
    let Some((service_id, _)) = id.split_once('/') else {
        return;
    };
    let page_id = shown().as_mut().and_then(|shown| shown.remove(id));
    crate::tray::show_main(app);
    let payload = serde_json::json!({ "serviceId": service_id });
    let _ = app.emit_to(
        EventTarget::webview(MAIN_WEBVIEW),
        NOTIFICATION_EVENT,
        payload,
    );
    if let (Some(page_id), Some(webview)) = (
        page_id,
        app.get_webview(&crate::views::service_label(service_id)),
    ) {
        let _ = webview.eval(format!(
            "window.__porteloNotificationClicked && window.__porteloNotificationClicked({})",
            serde_json::Value::String(page_id)
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tags_replace_notifications() {
        assert_eq!(identifier("s1", "", "ab12-7"), "s1/#ab12-7");
        assert_eq!(identifier("s1", "chat-3", "ab12-7"), "s1/chat-3");
        assert_eq!(
            identifier("s1", "chat-3", "cd34-1"),
            identifier("s1", "chat-3", "ab12-7")
        );
    }
}
