//! NSH 0.9 binds Return before GTK's focused editor can commit its preedit.
//! Give an active IM context first refusal; never synthesize text or Return.
use nsh_platform_linux::gtk4::{self as gtk, gdk, gio, glib, prelude::*};

pub fn install() {
    glib::idle_add_local_once(|| {
        let Some(app) = gio::Application::default().and_downcast::<gtk::Application>() else {
            return;
        };
        for window in app.windows() {
            watch(&window);
        }
        app.connect_window_added(|_, window| {
            let weak = window.downgrade();
            glib::idle_add_local_once(move || {
                if let Some(window) = weak.upgrade() {
                    watch(&window);
                }
            });
        });
    });
}

fn watch(window: &gtk::Window) {
    let keys = gtk::EventControllerKey::new();
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    let weak = window.downgrade();
    keys.connect_key_pressed(move |keys, key, _, _| {
        if !matches!(
            key,
            gdk::Key::Return
                | gdk::Key::KP_Enter
                | gdk::Key::ISO_Enter
                | gdk::Key::Escape
                | gdk::Key::BackSpace
        ) {
            return glib::Propagation::Proceed;
        }
        let focus = weak.upgrade().and_then(|w| GtkWindowExt::focus(&w));
        if let (Some(editor), Some(event)) = (focus, keys.current_event())
            && (editor.is::<gtk::Text>() || editor.is::<gtk::TextView>())
        {
            for controller in editor.observe_controllers().into_iter().flatten() {
                if let Ok(keys) = controller.downcast::<gtk::EventControllerKey>()
                    && let Some(im) = keys.im_context()
                    && !im.preedit_string().0.is_empty()
                    && im.filter_keypress(&event)
                {
                    return glib::Propagation::Stop;
                }
            }
        }
        glib::Propagation::Proceed
    });
    window.add_controller(keys);
}
