use nsh_core::element::{desktop::window as app_window, set_tokens};
use nsh_core::prelude::*;

#[cfg(any(target_os = "linux", target_os = "macos", target_os = "windows"))]
pub mod grid;
#[cfg(any(target_os = "linux", target_os = "macos", target_os = "windows"))]
mod local;
#[cfg(any(target_os = "linux", target_os = "macos", target_os = "windows"))]
mod ui;

#[native_module("zeterm-nsh/native")]
fn native(registry: &mut Registry) {
    registry.register::<App>();
}

/// Zeterm's root surface, sharing appearance tokens across its native controls.
#[component]
pub fn App() -> impl IntoElement {
    let theme = nsh_base::Theme::from_json(include_str!("../theme.json")).expect("bundled theme");
    #[cfg(target_os = "linux")]
    ui::gtk_dialog::install(&theme);
    set_tokens(theme);
    #[cfg(any(target_os = "linux", target_os = "macos", target_os = "windows"))]
    let content = ui::terminal_window;
    #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
    let content = || text("Local shell requires a desktop");
    let main = app_window().id("main");
    #[cfg(any(target_os = "linux", target_os = "macos", target_os = "windows"))]
    let main = {
        let mut attributes = nsh_core::desktop::WindowAttributes::default();
        // NSH requires both dimensions to be positive. Leave height to the host.
        attributes.title_bar = Some(ui::chrome::options());
        attributes.min_size = Some(Some(nsh_core::geometry::size(px(800.0), px(1.0))));
        main.attributes(attributes)
    };
    main.content(content)
}
