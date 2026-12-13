mod choice;
pub(super) mod divider;
pub(super) mod dock;
pub(super) use choice::{choice, select_field};
pub(super) mod actions;
pub(super) mod field;
mod material;
mod motion;
pub(super) use material::{Frame, Material};
mod row;
pub(super) mod selection;
pub(super) mod tabs;

pub(super) use actions::{ActionStyle, action, icon_action, live_secondary, secondary, tool};
pub(super) use field::{address, field, name_field};
pub(super) use motion::{base, fast, instant};
pub(super) use row::{detail_row, selectable_row};

use nsh_base::{alert_dialog, theme};
use nsh_core::prelude::*;

pub(super) fn scrim() -> AdaptiveColor {
    theme()
        .color("scrim")
        .unwrap_or(theme().foreground.opacity(0.14))
}

pub(super) fn hint(
    label: impl IntoReactive<nsh_core::element::SharedString>,
) -> impl IntoElement + nsh_core::element::IntoTooltip {
    view()
        .px_2()
        .py_1()
        .rounded(|| theme().radius)
        .bg(|| theme().primary)
        .shadow_sm()
        .child(
            text(label)
                .text_xs()
                .text_color(|| theme().primary_foreground),
        )
}

// Native buttons, tabs and choices keep their own semantics and selection.
pub(super) trait Control: Styled {
    fn feedback(self) -> Self;

    fn compact(self) -> Self {
        self.min_h(|| px(theme().number("control-compact").unwrap_or(32.0)))
    }

    fn standard(self) -> Self {
        self.min_h(|| px(theme().number("control-standard").unwrap_or(34.0)))
    }

    fn list_row(self) -> Self {
        self.min_h(|| px(theme().number("control-row").unwrap_or(36.0)))
    }
}

// NSH generates inherent interaction builders for each native component.
macro_rules! feedback {
    ($($ty:ty),+) => {
        $(
            impl Control for $ty {
                fn feedback(self) -> Self {
                    self.transition_colors()
                        .duration(instant)
                        .hover(|s| s.bg(|| theme().color("control-hover").unwrap_or(theme().background)))
                        .active(|s| s.bg(|| theme().color("control-pressed").unwrap_or(theme().border)))
                        .focus_visible(|s| s.bg(focus_surface))
                }
            }
        )+
    };
}
feedback!(
    nsh_base::ButtonElement,
    nsh_base::RadioElement,
    nsh_base::TabElement
);

// Focus changes the whole surface, never its outline or geometry.
pub(super) fn focus_surface() -> AdaptiveColor {
    theme().color("control-focus").unwrap_or(theme().muted)
}

fn field_surface() -> AdaptiveColor {
    theme().color("field-focus").unwrap_or(theme().muted)
}

pub fn tr(en: &'static str, zh: &'static str) -> &'static str {
    if locale().language() == "zh" { zh } else { en }
}

pub type PendingDialog = Signal<Option<nsh_core::element::DialogCloser>>;

pub async fn confirm_destructive(
    pending: PendingDialog,
    title: &'static str,
    reason: &'static str,
    action: &'static str,
) -> bool {
    let answer = alert_dialog()
        .title(title)
        .description(reason)
        .cancel("cancel", tr("Cancel", "取消"))
        .destructive("confirm", action)
        .close_on_escape(true)
        .show();
    pending.set(answer.closer());
    let reply = answer.await;
    pending.set(None);
    reply.is_ok_and(|reply| reply.action.as_deref() == Some("confirm"))
}

/// A determinate task, with a live range and phase label for assistive technology.
pub(super) fn progress(
    label: impl Fn() -> String + 'static,
    value: impl Fn() -> f32 + 'static,
) -> impl IntoElement {
    nsh_base::progress()
        .accessibility_label(move || Some(SharedString::from(label())))
        .value(value)
        .track_style(|s| {
            s.h(px(4.))
                .rounded_full()
                .overflow_hidden()
                .bg(|| theme().border)
        })
        .indicator_style(|s| s.h_full().rounded_full().bg(|| theme().primary))
}

/// A secondary surface within a work area, with an explicit keyboard exit.
pub(super) fn inspector(
    title: String,
    actions: impl IntoElement,
    close: impl Fn() + 'static,
) -> View {
    view()
        .frame(Frame::Overlay)
        .bg(|| theme().background)
        .gap_2()
        .text_color(|| theme().foreground)
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .child(
                    text(title)
                        .flex_1()
                        .text_base()
                        .font_weight(FontWeight::MEDIUM),
                )
                .child(actions)
                .child(icon_action(
                    tr("Close details", "关闭详情"),
                    crate::ui::icon::Icon::Cancel.view(),
                    || false,
                    close,
                )),
        )
}

pub(super) fn property(
    label: &'static str,
    value: impl IntoReactive<nsh_core::element::SharedString>,
) -> View {
    view()
        .flex_row()
        .items_baseline()
        .gap_2()
        .child(
            text(label)
                .text_xs()
                .text_color(|| theme().muted_foreground)
                .w(|| px(64. * nsh_core::element::font_scale())),
        )
        .child(
            text(value)
                .text_sm()
                .flex_1()
                .min_w(px(0.))
                .text_color(|| theme().foreground),
        )
}
