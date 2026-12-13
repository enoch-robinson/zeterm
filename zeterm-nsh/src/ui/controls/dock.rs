//! Graphite space switcher. Keep the main keys together without stretching the graphite surface.
use super::{Frame, Material, hint, instant};
use crate::ui::icon::Icon;
use nsh_base::{button, theme};
use nsh_core::prelude::*;

pub(in crate::ui) fn key(
    id: &'static str,
    label: &'static str,
    icon: Icon,
    current: impl Fn() -> bool + Copy + 'static,
    go: impl Fn() + 'static,
) -> impl IntoElement {
    button()
        .test_id(id)
        .accessibility_label(label)
        .tooltip(hint(label))
        .selected(current)
        .size(px(40.))
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .rounded(|| theme().radius)
        .text_color(|| theme().color("dock-ink").unwrap_or(theme().foreground))
        .transition_all()
        .ease_out()
        .duration(instant)
        .style_when(current, |v| {
            v.lit("dock-highlight", "dock-current").shadow_sm()
        })
        .hover(|s| s.bg(|| theme().color("dock-hover").unwrap_or(theme().accent)))
        .active(|s| {
            s.scale(|| {
                if reduce_motion() {
                    1.
                } else {
                    theme().number("motion-key-scale").unwrap_or(0.94)
                }
            })
            .bg(|| theme().color("dock-current").unwrap_or(theme().accent))
        })
        .focus_visible(|s| {
            s.bg(|| theme().color("dock-ink").unwrap_or(theme().foreground))
                .text_color(|| theme().color("dock-base").unwrap_or(theme().background))
        })
        .on_press(go)
        .child(icon.view().size(px(20.)))
}

pub(in crate::ui) fn rail(main: impl IntoElement, settings: impl IntoElement) -> impl IntoElement {
    view()
        .flex_shrink_0()
        .h_full()
        .p_2()
        .gap_2()
        .child(
            view()
                .frame(Frame::Segment)
                .lit("dock-light", "dock-base")
                .shadow_md()
                .gap_1()
                .child(main),
        )
        .child(view().flex_1())
        .child(
            view()
                .frame(Frame::Segment)
                .lit("dock-light", "dock-base")
                .shadow_md()
                .child(settings),
        )
}
