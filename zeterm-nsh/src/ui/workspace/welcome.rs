use nsh_base::{button, theme};
use nsh_core::{element::ImageSrc, prelude::*};

use super::{Control, Desk, Icon, Panel, tr};
use crate::ui::controls::{ActionStyle, action, secondary};

// Separate ink layers let both colors follow the theme without rebuilding paths.
const EQUIPMENT: &str = r#"
<svg viewBox="0 0 240 104" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">
  <g opacity=".22">
    <path d="M6 82h8m4 0h86m7 0h7M154 93h54m5 0h6M165 11h40"/>
    <path d="M12 35h8m-4-4v8M216 49h8m-4-4v8M118 12h6m-3-3v6"/>
    <path d="M109 16a40 40 0 0 1 52 5M109 88a40 40 0 0 0 52-5" stroke-dasharray="1 5"/>
  </g>
  <rect x="28" y="20" width="80" height="58" rx="9" fill="currentColor" fill-opacity=".055"/>
  <path d="M28 35h80" opacity=".55"/>
  <path d="M38 27.5h.1m6 0h.1m6 0h.1" stroke-width="3"/>
  <path d="M44 47l10 9-10 9m16 0h13" stroke-width="2.5"/>
  <g fill="currentColor" fill-opacity=".055">
    <rect x="156" y="18" width="52" height="22" rx="6"/>
    <rect x="156" y="64" width="52" height="22" rx="6"/>
  </g>
  <path d="M179 29h19m-19 46h19" opacity=".6"/>
</svg>"#;

const ROUTE: &str = r#"
<svg viewBox="0 0 240 104" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round">
  <path d="M108 52h19m5-5V39q0-10 10-10h14m-24 28v8q0 10 10 10h14"/>
  <circle cx="132" cy="52" r="5"/>
  <circle cx="132" cy="52" r="10" stroke-opacity=".16" stroke-width="4"/>
  <path d="M166 29h.1m-.1 46h.1" stroke-width="4"/>
</svg>"#;

pub(super) fn illustration() -> impl IntoElement {
    view()
        .w(px(240.0))
        .h(px(104.0))
        .accessibility_elements_hidden(true)
        .child(
            svg(ImageSrc::svg_markup(EQUIPMENT))
                .w_full()
                .h_full()
                .text_color(|| theme().primary),
        )
        .child(
            svg(ImageSrc::svg_markup(ROUTE))
                .absolute()
                .top_0()
                .left_0()
                .w_full()
                .h_full()
                .text_color(|| theme().accent),
        )
}

fn shortcut(key: &str) -> impl IntoElement {
    let prefix = match (apple_keys(), key) {
        (true, ",") => "⌘",
        (true, _) => "⇧⌘",
        (false, ",") => "Ctrl+",
        (false, _) => "Ctrl+Shift+",
    };
    text(format!("{prefix}{key}"))
        .text_xs()
        .text_center()
        .text_color(|| theme().muted_foreground)
}

pub(super) fn screen(
    desk: Desk,
    choose: impl Fn(Option<Panel>) + Copy + 'static,
) -> impl IntoElement {
    let header = view()
        .items_center()
        .gap_2()
        .child(when(
            || window().height.0 >= 360.0 * nsh_core::element::font_scale(),
            illustration,
        ))
        .child(
            text(tr("Local workspace", "本地工作区"))
                .text_xl()
                .font_weight(FontWeight::MEDIUM)
                .text_color(|| theme().foreground),
        )
        .child(
            text(tr(
                "Run a shell here or manage hosts in your vault.",
                "在本机打开终端，或在保险库中管理主机。",
            ))
            .text_center()
            .text_sm()
            .text_color(|| theme().muted_foreground),
        );

    let launchers = view()
        .flex_row()
        .gap_3()
        .child(
            view()
                .flex_1()
                .gap_1()
                .child(action(
                    "welcome-shell",
                    || tr("Local shell", "本地终端"),
                    || ActionStyle::Primary,
                    || false,
                    move || choose(None),
                ))
                .child(shortcut("L")),
        )
        .child(
            view()
                .flex_1()
                .gap_1()
                .child(secondary(
                    "welcome-vault",
                    Panel::Vault.label(),
                    move || choose(Some(Panel::Vault)),
                ))
                .child(shortcut("O")),
        );

    let mut tools = view().gap_1();
    for (key, icon, panel) in [
        ("B", Icon::Sidebar, Panel::Assets),
        ("I", Icon::Recent, Panel::Activity),
        (",", Icon::Settings, Panel::Settings),
    ] {
        let title = move || {
            if panel == Panel::Assets && desk.docked.get() {
                tr("Unpin assets", "取消固定资产栏")
            } else {
                panel.label()
            }
        };
        tools = tools.child(
            button()
                .accessibility_label(move || Some(SharedString::from(title())))
                .flex_row()
                .items_center()
                .gap_3()
                .list_row()
                .px_2()
                .py_2()
                .rounded(|| theme().radius)
                .feedback()
                .on_press(move || choose(Some(panel)))
                .child(
                    icon.view()
                        .size(px(16.0))
                        .text_color(|| theme().muted_foreground),
                )
                .child(
                    text(title)
                        .flex_1()
                        .text_sm()
                        .text_color(|| theme().foreground),
                )
                .child(shortcut(key)),
        );
    }

    let content = view()
        .w_full()
        .max_w(|| px(360.0 * nsh_core::element::font_scale()))
        .gap_4()
        .child(header)
        .child(launchers)
        .child(tools);

    view()
        .absolute()
        .top_0()
        .bottom_0()
        .left_0()
        .right_0()
        .justify_center()
        .bg(|| theme().background)
        .child(
            scroll()
                .flex_shrink(1.0)
                .w_full()
                .child(view().items_center().p_4().child(content)),
        )
}
