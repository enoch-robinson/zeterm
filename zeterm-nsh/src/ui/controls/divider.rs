//! A stable hit band and a compact handle. NSH rotates the thumb with its axis.
use super::instant;
use nsh_base::{ResizeHandleState, resize_handle, theme};
use nsh_core::{geometry::Axis, prelude::*};

pub(in crate::ui) fn divider(
    axis: Axis,
    label: &'static str,
    start: impl Fn() + 'static,
    drag: impl Fn(&Points) + Copy + 'static,
    save: impl Fn() + 'static,
) -> impl IntoElement {
    let state = signal(ResizeHandleState::Idle);
    let side = axis == Axis::Horizontal;
    resize_handle()
        .axis(axis)
        .accessibility_label(label)
        .on_drag_start(start)
        .on_drag_move(drag)
        .on_drag_end(move |by: &Points| {
            drag(by);
            save();
        })
        .on_state_change(move |next: &ResizeHandleState| state.set(*next))
        .thumb_style(move |s| {
            s.w(|| px(theme().number("grip-width").unwrap_or(4.)))
                .h(|| px(theme().number("grip-length").unwrap_or(32.)))
                .rounded_full()
                .bg(move || match state.get() {
                    ResizeHandleState::Idle => theme().muted_foreground,
                    ResizeHandleState::Hovered => theme().foreground,
                    _ => theme().primary,
                })
                .transition_colors()
                .duration(instant)
        })
        .child(
            view()
                .when(side, |v| v.h_full().w(px(1.)))
                .when(!side, |v| v.w_full().h(px(1.)))
                .bg(move || {
                    if state.get().is_active() {
                        theme().muted_foreground
                    } else {
                        theme().border
                    }
                })
                .transition_colors()
                .duration(instant),
        )
}
