//! NSH 0.9's GTK AlertDialog has its own fixed colors (notably 3.76:1
//! on the light destructive button). Keep the native dialog and focus
//! order; map its non-sheet parts to the same tokens as the toolbar.
use super::controls::Frame;
use nsh_base::Theme;
use nsh_platform_linux::gtk4::{self as gtk, gdk, glib};
use std::sync::Once;

pub(crate) fn install(theme: &Theme) {
    static INSTALL: Once = Once::new();
    if !gtk::is_initialized() {
        return;
    }
    INSTALL.call_once(|| {
        let css = ["light", "dark"]
            .map(|scheme| {
                let color = |key| {
                    let pair = theme.color(key).expect("bundled dialog token");
                    let ink = if scheme == "dark" {
                        pair.dark
                    } else {
                        pair.light
                    };
                    format!("#{:08x}", u32::from(ink.to_rgb()))
                };
                let card = format!(".nsh-{scheme} .nsh-dialog-card:not(.sheet)");
                let button = format!("{card} button.nsh-dialog-button");
                format!(
                    "{card} {{
                    border-width: 1px; padding: {padding}px; border-radius: {outer}px;
                    color: {ink}; background-color: {surface}; border-color: {border};
                }}
                {card} .nsh-dialog-title {{ font-size: 12pt; }}
                {card} .nsh-dialog-message {{ color: {muted}; font-size: 10.5pt; }}
                {button}, {button}:focus, {button}:focus-visible {{
                    font-size: 10.5pt; border-radius: {inner}px; border-color: transparent; outline: none; box-shadow: none;
                }}
                {button}.cancel {{ color: {ink}; background-color: {neutral}; }}
                {button}.cancel:focus-visible {{ background-color: {focused}; }}
                {button}.cancel:hover {{ background-color: {hover}; }}
                {button}.cancel:active {{ background-color: {pressed}; }}
                {button}.destructive {{ color: {on_danger}; background-color: {danger}; }}
                {button}.destructive:focus-visible, {button}.destructive:hover {{ background-color: {danger_hover}; }}
                {button}.destructive:active {{ background-color: {danger_pressed}; }}
                {button} label {{ text-decoration-line: none; }}",
                    inner = theme.radius.0,
                    outer = Frame::Dialog.radius(theme).0,
                    padding = Frame::Dialog.inset(theme).0-1.,
                    ink = color("popover-foreground"),
                    surface = color("popover"),
                    muted = color("muted-foreground"),
                    border = color("border"),
                    neutral = color("control-hover"),
                    focused = color("control-selected"),
                    danger = color("destructive"),
                    danger_hover = color("destructive-hover"),
                    danger_pressed = color("destructive-pressed"),
                    on_danger = color("destructive-foreground"),
                    hover = color("control-selected-hover"),
                    pressed = color("control-pressed"),
                )
            })
            .join("\n");
        glib::idle_add_once(move || {
            if let Some(display) = gdk::Display::default() {
                let provider = gtk::CssProvider::new();
                provider.load_from_string(&css);
                gtk::style_context_add_provider_for_display(
                    &display,
                    &provider,
                    gtk::STYLE_PROVIDER_PRIORITY_APPLICATION + 1,
                );
            }
        });
    });
}
