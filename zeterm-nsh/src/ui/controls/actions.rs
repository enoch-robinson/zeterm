use super::{Control, Material, focus_surface, instant};
use nsh_base::{ButtonElement, button, theme};
use nsh_core::prelude::*;

#[derive(Clone, Copy, PartialEq)]
pub enum ActionStyle {
    Primary,
    Danger,
    Quiet,
    Secondary,
    Surface,
    Tool,
    Icon,
}

#[derive(Clone, Copy)]
enum Size {
    Compact,
    Standard,
    Wide,
}

#[derive(Default, Clone, Copy)]
struct State {
    disabled: bool,
    busy: bool,
    selected: bool,
}

impl State {
    fn blocked(self) -> bool {
        self.disabled || self.busy
    }
}

fn disabled_surface(style: ActionStyle) -> AdaptiveColor {
    if style == ActionStyle::Icon {
        theme().background.opacity(0.)
    } else {
        theme()
            .color("control-disabled")
            .unwrap_or(theme().background)
    }
}

fn base(
    size: Size,
    style: impl Fn() -> ActionStyle + Copy + 'static,
    state: impl Fn() -> State + Copy + 'static,
) -> ButtonElement {
    let button = match size {
        Size::Compact => button().compact().px_2(),
        Size::Standard => button().standard(),
        Size::Wide => button()
            .standard()
            .min_w(|| px(theme().number("action-min-width").unwrap_or(134.0)))
            .px_3()
            .py_2()
            .flex_shrink_0(),
    };
    button
        .disabled(move || state().blocked())
        .busy(move || state().busy)
        .selected(move || state().selected)
        .items_center()
        .justify_center()
        .rounded(|| theme().radius)
        .text_color(move || {
            if state().blocked() {
                return theme().muted_foreground;
            }
            match style() {
                ActionStyle::Primary => theme().primary_foreground,
                ActionStyle::Danger => theme().destructive,
                ActionStyle::Secondary | ActionStyle::Surface => theme().primary,
                _ => theme().foreground,
            }
        })
        .bg(move || {
            let state = state();
            if state.blocked() {
                return disabled_surface(style());
            }
            if state.selected {
                return theme().color("control-selected").unwrap_or(theme().border);
            }
            match style() {
                ActionStyle::Primary => theme().primary,
                ActionStyle::Danger => theme().popover,
                ActionStyle::Quiet | ActionStyle::Tool => theme().background,
                ActionStyle::Surface => theme().card,
                ActionStyle::Secondary | ActionStyle::Icon => theme().background.opacity(0.0),
            }
        })
        .style_when(
            move || style() == ActionStyle::Primary && !state().blocked(),
            |s| s.lit("key-light", "primary").shadow_sm(),
        )
        .transition_colors()
        .duration(instant)
        .ease_out()
        .hover(move |s| {
            s.bg(move || {
                if state().blocked() {
                    return disabled_surface(style());
                }
                if style() == ActionStyle::Primary {
                    theme().color("primary-hover").unwrap_or(theme().primary)
                } else if state().selected {
                    theme()
                        .color("control-selected-hover")
                        .unwrap_or(theme().border)
                } else {
                    theme().color("control-hover").unwrap_or(theme().background)
                }
            })
        })
        .active(move |s| {
            s.bg(move || {
                if state().blocked() {
                    return disabled_surface(style());
                }
                if style() == ActionStyle::Primary {
                    theme().color("primary-pressed").unwrap_or(theme().primary)
                } else {
                    theme().color("control-pressed").unwrap_or(theme().border)
                }
            })
        })
        .focus_visible(move |s| {
            s.bg(move || {
                if state().blocked() {
                    return disabled_surface(style());
                }
                if style() == ActionStyle::Primary {
                    theme().color("primary-pressed").unwrap_or(theme().primary)
                } else {
                    focus_surface()
                }
            })
        })
}

pub fn action(
    id: &'static str,
    label: impl Fn() -> &'static str + Copy + 'static,
    style: impl Fn() -> ActionStyle + Copy + 'static,
    disabled: impl Fn() -> bool + Copy + 'static,
    activate: impl Fn() + 'static,
) -> impl IntoElement {
    live_action(id, label, style, disabled, || None, activate)
}

fn waiting() -> impl IntoElement {
    crate::ui::icon::Icon::Waiting
        .view()
        .style_when(|| !reduce_motion(), |s| s.animate_spin())
}

pub(in crate::ui) fn busy_icon(id: &'static str, label: &'static str) -> impl IntoElement {
    base(
        Size::Compact,
        || ActionStyle::Icon,
        || State {
            busy: true,
            ..State::default()
        },
    )
    .test_id(id)
    .accessibility_label(label)
    .tooltip(super::hint(label))
    .flex_shrink_0()
    .child(waiting())
}

pub(in crate::ui) fn live_action(
    id: &'static str,
    label: impl Fn() -> &'static str + Copy + 'static,
    style: impl Fn() -> ActionStyle + Copy + 'static,
    disabled: impl Fn() -> bool + Copy + 'static,
    busy_label: impl Fn() -> Option<&'static str> + Copy + 'static,
    activate: impl Fn() + 'static,
) -> impl IntoElement {
    let caption = move || busy_label().unwrap_or_else(label);
    base(Size::Wide, style, move || State {
        disabled: disabled(),
        busy: busy_label().is_some(),
        ..State::default()
    })
    .test_id(id)
    .accessibility_label(move || Some(SharedString::from(caption())))
    .on_press(activate)
    .flex_row()
    .gap_2()
    .child(when(move || busy_label().is_some(), waiting))
    .child(text(caption).text_sm())
}

pub(in crate::ui) fn secondary(
    id: impl AsRef<str>,
    label: &'static str,
    press: impl Fn() + 'static,
) -> impl IntoElement {
    live_secondary(id, move || label, press)
}

pub(in crate::ui) fn live_secondary(
    id: impl AsRef<str>,
    label: impl Fn() -> &'static str + Copy + 'static,
    press: impl Fn() + 'static,
) -> impl IntoElement {
    secondary_when(id, label, || false, press)
}

pub(in crate::ui) fn secondary_when(
    id: impl AsRef<str>,
    label: impl Fn() -> &'static str + Copy + 'static,
    disabled: impl Fn() -> bool + Copy + 'static,
    press: impl Fn() + 'static,
) -> impl IntoElement {
    base(
        Size::Standard,
        || ActionStyle::Secondary,
        move || State {
            disabled: disabled(),
            ..State::default()
        },
    )
    .px_2()
    .py_2()
    .test_id(id.as_ref())
    .accessibility_label(move || Some(SharedString::from(label())))
    .on_press(press)
    .child(text(label).text_sm())
}

pub(in crate::ui) fn compact(
    id: impl AsRef<str>,
    label: &'static str,
    press: impl Fn() + 'static,
) -> impl IntoElement {
    base(Size::Compact, || ActionStyle::Secondary, State::default)
        .test_id(id.as_ref())
        .accessibility_label(label)
        .on_press(press)
        .child(text(label).text_sm())
}

pub(in crate::ui) fn surface(label: &'static str) -> ButtonElement {
    base(Size::Standard, || ActionStyle::Surface, State::default)
        .px_3()
        .child(text(label).text_sm())
}

/// A persistent filter in a navigation column. Only the current row has a surface.
pub(in crate::ui) fn category(
    id: &'static str,
    label: &'static str,
    selected: impl Fn() -> bool + Copy + 'static,
    activate: impl Fn() + 'static,
) -> impl IntoElement {
    base(
        Size::Standard,
        || ActionStyle::Secondary,
        move || State {
            selected: selected(),
            ..State::default()
        },
    )
    .test_id(id)
    .accessibility_label(label)
    .on_press(activate)
    .flex_row()
    .px_3()
    .gap_2()
    .child(text(label).flex_1().text_sm())
    .child(
        crate::ui::icon::Icon::Check
            .view()
            .opacity(move || if selected() { 1.0_f32 } else { 0.0_f32 }),
    )
}

pub(in crate::ui) fn quiet(
    id: &'static str,
    label: impl Fn() -> &'static str + Copy + 'static,
    selected: impl Fn() -> bool + Copy + 'static,
    disabled: impl Fn() -> bool + Copy + 'static,
    activate: impl Fn() + 'static,
) -> impl IntoElement {
    base(
        Size::Standard,
        || ActionStyle::Quiet,
        move || State {
            disabled: disabled(),
            selected: selected(),
            ..State::default()
        },
    )
    .px_3()
    .py_1()
    .test_id(id)
    .accessibility_label(move || Some(SharedString::from(label())))
    .on_press(activate)
    .child(text(label).text_sm())
}

pub(in crate::ui) fn tool(
    id: &'static str,
    label: impl Fn() -> &'static str + Copy + 'static,
    icon: Svg,
    state: Signal<bool>,
) -> impl IntoElement {
    base(
        Size::Compact,
        || ActionStyle::Tool,
        move || State {
            selected: state.get(),
            ..State::default()
        },
    )
    .test_id(id)
    .flex_row()
    .gap_1()
    .py_1()
    .accessibility_label(move || Some(SharedString::from(label())))
    .on_press(move || state.update(|v| *v = !*v))
    .child(icon)
    .child(text(label).text_sm())
}

pub(in crate::ui) fn icon_action(
    label: &'static str,
    icon: Svg,
    disabled: impl Fn() -> bool + Copy + 'static,
    activate: impl Fn() + 'static,
) -> impl IntoElement {
    icon_button(label, icon, || false, disabled, activate)
}

pub(in crate::ui) fn icon_button(
    label: &'static str,
    icon: Svg,
    selected: impl Fn() -> bool + Copy + 'static,
    disabled: impl Fn() -> bool + Copy + 'static,
    activate: impl Fn() + 'static,
) -> ButtonElement {
    base(
        Size::Compact,
        || ActionStyle::Icon,
        move || State {
            selected: selected(),
            disabled: disabled(),
            ..State::default()
        },
    )
    .accessibility_label(label)
    .tooltip(super::hint(label))
    .opacity(move || if disabled() { 0.55_f32 } else { 1.0_f32 })
    .flex_shrink_0()
    .on_press(activate)
    .child(icon)
}

pub(in crate::ui) fn dismiss(
    id: &'static str,
    label: &'static str,
    close: impl Fn() + 'static,
) -> impl IntoElement {
    base(Size::Compact, || ActionStyle::Secondary, State::default)
        .test_id(id)
        .accessibility_label(label)
        .on_press(close)
        .child(
            text("Esc")
                .text_xs()
                .text_color(|| theme().muted_foreground),
        )
}

pub(in crate::ui) fn resume(
    target: impl Fn() -> String + Copy + 'static,
    close: impl Fn() + 'static,
) -> impl IntoElement {
    let label = super::tr("Return to workspace", "返回工作台");
    base(Size::Compact, || ActionStyle::Surface, State::default)
        .test_id("dismiss-panel")
        .accessibility_label(move || Some(SharedString::from(format!("{label}: {}", target()))))
        .tooltip(super::hint(label))
        .flex_row()
        .gap_2()
        .max_w(|| px(window().width.0.min(1240.) * 0.34))
        .on_press(close)
        .child(crate::ui::icon::Icon::Terminal.view().size(px(16.)))
        .child(text(target).text_sm().truncate().flex_shrink(1.))
        .child(
            text("Esc")
                .text_xs()
                .text_color(|| theme().muted_foreground),
        )
}

/// Only the public value supplied by the caller reaches the system clipboard.
pub(in crate::ui) fn copy_value(
    id: &'static str,
    label: &'static str,
    value: String,
) -> impl IntoElement {
    use crate::ui::icon::Icon;
    use nsh_core::element::{ClipboardWrite, set_clipboard_text};
    let feedback = signal((label, false));
    let pending = signal(false);
    let caption = move || feedback.get().0;
    base(
        Size::Compact,
        || ActionStyle::Secondary,
        move || State {
            disabled: pending.get(),
            ..State::default()
        },
    )
    .test_id(id)
    .accessibility_label(move || Some(SharedString::from(caption())))
    .flex_row()
    .gap_1()
    .on_press(move || {
        pending.set(true);
        let write = set_clipboard_text(value.clone());
        let _task = spawn(async move {
            feedback.set(match write.await {
                ClipboardWrite::Written => (super::tr("Copied", "已复制"), true),
                ClipboardWrite::Requested => (super::tr("Copy requested", "已请求复制"), false),
                ClipboardWrite::Failed => {
                    (super::tr("Copy failed · Retry", "复制失败 · 重试"), false)
                },
            });
            pending.set(false);
        });
    })
    .child(when(move || feedback.get().1, || Icon::Check.view()))
    .child(when(move || !feedback.get().1, || Icon::Copy.view()))
    .child(
        text(caption)
            .text_sm()
            .accessibility_live_region(|| nsh_core::LiveRegion::Polite),
    )
}

/// State belongs to the tree, not to the recycled list cell.
pub(in crate::ui) fn disclosure(
    name: impl Fn() -> String + Copy + 'static,
    expanded: impl Fn() -> bool + Copy + 'static,
    toggle: impl Fn() + 'static,
) -> impl IntoElement {
    base(Size::Compact, || ActionStyle::Icon, State::default)
        .accessibility_label(move || {
            Some(SharedString::from(format!(
                "{} {}",
                if expanded() {
                    super::tr("Collapse", "折叠")
                } else {
                    super::tr("Expand", "展开")
                },
                name()
            )))
        })
        .expanded(move || Some(expanded()))
        .on_press(toggle)
        .child(
            crate::ui::icon::Icon::Chevron
                .view()
                .size(px(16.))
                .transition_transform()
                .duration(super::fast)
                .rotate(move || nsh_core::geometry::deg(if expanded() { 90. } else { 0. })),
        )
}
