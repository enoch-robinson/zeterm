use super::{Control, tr};
use nsh_base::{button, theme};
use nsh_core::prelude::*;

/// Two-line navigation target. The native button owns keyboard activation,
/// selected semantics and focus; the caller owns both pieces of live copy.
pub(in crate::ui) fn detail_row(
    id: Option<String>,
    icon: impl IntoElement,
    title: impl Fn() -> String + Copy + 'static,
    detail: impl Fn() -> String + Copy + 'static,
    selected: impl Fn() -> bool + Copy + 'static,
    press: impl Fn() + 'static,
) -> impl IntoElement {
    selectable_row(id, icon, title, detail, selected, press, || {
        tr("Current", "当前")
    })
}

pub(in crate::ui) fn selectable_row(
    id: Option<String>,
    icon: impl IntoElement,
    title: impl Fn() -> String + Copy + 'static,
    detail: impl Fn() -> String + Copy + 'static,
    selected: impl Fn() -> bool + Copy + 'static,
    press: impl Fn() + 'static,
    marker: impl Fn() -> &'static str + Copy + 'static,
) -> impl IntoElement {
    let target = match id {
        Some(id) => button().test_id(&id),
        None => button(),
    };
    target
        .selected(selected)
        .accessibility_label(move || {
            let detail = detail();
            Some(SharedString::from(if detail.is_empty() {
                title()
            } else {
                format!("{} · {detail}", title())
            }))
        })
        .on_press(press)
        .list_row()
        .flex_row()
        .items_center()
        .gap_3()
        .px_3()
        .py_2()
        .rounded(|| theme().radius)
        .bg(move || {
            if selected() {
                theme()
                    .color("control-pressed")
                    .unwrap_or(theme().background)
            } else {
                AdaptiveColor::TRANSPARENT
            }
        })
        .feedback()
        .child(icon)
        .child(
            view()
                .flex_1()
                .gap_1()
                .child(
                    text(title)
                        .text_sm()
                        .font_weight(FontWeight::MEDIUM)
                        .truncate()
                        .text_color(move || {
                            if selected() {
                                theme().primary
                            } else {
                                theme().foreground
                            }
                        }),
                )
                .child(when(
                    move || !detail().is_empty(),
                    move || {
                        text(detail)
                            .text_xs()
                            .truncate()
                            .text_color(|| theme().muted_foreground)
                    },
                )),
        )
        .child(when(selected, move || {
            text(marker).text_xs().text_color(|| theme().primary)
        }))
}
