//! Linux (WebKitGTK) placement of service webviews.
//!
//! Tauri packs every child webview of a window into the window's vertical
//! `GtkBox`, where `Webview::set_bounds` has no effect: the views end up
//! stacked instead of placed over the content area. To get real positioning,
//! the main webview is wrapped in a `GtkOverlay` and each service webview is
//! moved into it as an overlay child whose rectangle is the content area.
//!
//! All GTK objects live on the main thread, so the layout is kept in a
//! thread-local and every function here dispatches to the main thread.

use std::{cell::RefCell, rc::Rc};

use gtk::{gdk, prelude::*};
use tauri::{AppHandle, Runtime, Webview};

use crate::views::Bounds;

struct Layout {
    overlay: gtk::Overlay,
    rect: Rc<RefCell<gdk::Rectangle>>,
}

thread_local! {
    static LAYOUT: RefCell<Option<Layout>> = const { RefCell::new(None) };
}

/// Wraps the main webview in an overlay. Must be called once at startup.
pub fn install<R: Runtime>(main: &Webview<R>) -> tauri::Result<()> {
    main.with_webview(|platform| {
        let view = platform.inner();
        let Some(parent) = view.parent().and_then(|p| p.downcast::<gtk::Box>().ok()) else {
            log::error!("main webview is not inside a GtkBox; service views cannot be placed");
            return;
        };
        let overlay = gtk::Overlay::new();
        parent.remove(&view);
        overlay.add(&view);
        parent.pack_start(&overlay, true, true, 0);
        overlay.show();

        let rect = Rc::new(RefCell::new(gdk::Rectangle::new(0, 0, 1, 1)));
        let child_rect = rect.clone();
        // Every service webview occupies the content area.
        overlay.connect_get_child_position(move |_, _| Some(*child_rect.borrow()));
        LAYOUT.with(|layout| *layout.borrow_mut() = Some(Layout { overlay, rect }));
    })
}

/// Moves a freshly created service webview into the overlay.
pub fn adopt<R: Runtime>(webview: &Webview<R>) -> tauri::Result<()> {
    webview.with_webview(|platform| {
        let view = platform.inner();
        LAYOUT.with(|layout| {
            let layout = layout.borrow();
            let Some(layout) = layout.as_ref() else {
                return;
            };
            if let Some(parent) = view
                .parent()
                .and_then(|p| p.downcast::<gtk::Container>().ok())
            {
                parent.remove(&view);
            }
            layout.overlay.add_overlay(&view);
        });
    })
}

/// Sets the content area rectangle (logical pixels) for all service webviews.
pub fn set_bounds<R: Runtime>(app: &AppHandle<R>, bounds: Bounds) {
    let result = app.run_on_main_thread(move || {
        LAYOUT.with(|layout| {
            let layout = layout.borrow();
            let Some(layout) = layout.as_ref() else {
                return;
            };
            *layout.rect.borrow_mut() = gdk::Rectangle::new(
                bounds.x.round() as i32,
                bounds.y.round() as i32,
                bounds.width.round().max(1.0) as i32,
                bounds.height.round().max(1.0) as i32,
            );
            layout.overlay.queue_resize();
        });
    });
    if let Err(e) = result {
        log::warn!("cannot update service view bounds: {e}");
    }
}
