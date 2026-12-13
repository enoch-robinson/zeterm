use super::field_surface;
use nsh_base::theme;
use nsh_core::prelude::*;

/// Native single-line editor. Secret inputs stay uncontrolled so that the
/// reactive tree never needs a copy of their text.
pub(in crate::ui) fn field(
    id: &'static str,
    label: &'static str,
    masked: bool,
    auto_focus: bool,
    initial: String,
    change: impl Fn(&str) + 'static,
    submit: impl Fn() + 'static,
) -> impl IntoElement {
    labeled(
        label,
        nsh_base::input()
            .test_id(id)
            .masked(masked)
            .auto_focus(auto_focus)
            .default_value(initial)
            .on_change(change)
            .on_submit(move |_: &str| submit()),
    )
}

/// A rejected name stays focused for keyboard correction.
pub(in crate::ui) fn name_field(
    initial: String,
    id: &'static str,
    label: &'static str,
    change: impl Fn(&str) + 'static,
    submit: impl Fn() + 'static,
) -> impl IntoElement {
    labeled(
        label,
        nsh_base::input()
            .test_id(id)
            .auto_focus(true)
            .default_value(initial)
            .submit_behavior(SubmitBehavior::Submit)
            .on_change(change)
            .on_submit(move |_: &str| submit()),
    )
}

fn labeled(label: &'static str, input: nsh_core::element::Input) -> impl IntoElement {
    styled(label, input, || None)
}

/// Keep validation and focus local to the mounted editor. Messages are static:
/// neither the reactive tree nor accessibility descriptions contain user input.
#[derive(Clone, Copy)]
pub(in crate::ui) struct Validation {
    error: Memo<Option<&'static str>>,
    revealed: Signal<bool>,
    target: ElementRef,
}

impl Validation {
    pub(in crate::ui) fn new(check: impl Fn() -> Option<&'static str> + 'static) -> Self {
        Self {
            error: computed(check),
            revealed: signal(false),
            target: element_ref(),
        }
    }

    pub(in crate::ui) fn valid(self) -> bool {
        self.error.get().is_none()
    }

    /// Reveal all errors together, but move keyboard focus only once.
    pub(in crate::ui) fn check(fields: &[Self]) -> bool {
        for field in fields {
            field.revealed.set(true);
        }
        if let Some(field) = fields.iter().find(|field| !field.valid()) {
            field.target.focus();
            return false;
        }
        true
    }

    pub(in crate::ui) fn input(
        self,
        id: &'static str,
        label: &'static str,
        masked: bool,
        auto_focus: bool,
        initial: String,
        change: impl Fn(&str) + 'static,
        submit: impl Fn() + 'static,
    ) -> impl IntoElement {
        styled(
            label,
            nsh_base::input()
                .test_id(id)
                .element_ref(&self.target)
                .auto_focus(auto_focus)
                .masked(masked)
                .default_value(initial)
                .submit_behavior(SubmitBehavior::Submit)
                .on_change(move |value: &str| {
                    change(value);
                    self.revealed.set(true);
                })
                .on_submit(move |_: &str| submit()),
            move || {
                if self.revealed.get() {
                    self.error.get()
                } else {
                    None
                }
            },
        )
    }
}

fn styled(
    label: &'static str,
    input: nsh_core::element::Input,
    error: impl Fn() -> Option<&'static str> + Copy + 'static,
) -> impl IntoElement {
    view()
        .gap_1()
        .child(
            text(label)
                .text_xs()
                .text_color(|| theme().muted_foreground),
        )
        .child(
            input
                .label(label)
                .accessibility_state(move || AccessibilityState {
                    invalid: error().is_some(),
                    ..Default::default()
                })
                .accessibility_description(move || SharedString::from(error().unwrap_or_default()))
                .auto_correct(false)
                .auto_capitalize(AutoCapitalize::None)
                .border_1()
                .border_color(|| theme().border)
                .rounded(|| theme().radius)
                .px_3()
                .py_2()
                .min_h(|| px(theme().number("control-field").unwrap_or(36.0)))
                .text_sm()
                .text_color(|| theme().foreground)
                .bg(|| theme().background)
                .focus(|s| s.bg(field_surface)),
        )
        .child(when(
            move || error().is_some(),
            move || {
                text(move || error().unwrap_or_default())
                    .accessibility_live_region(|| nsh_core::LiveRegion::Polite)
                    .text_xs()
                    .text_color(|| theme().destructive)
            },
        ))
}

/// Controlled address editor: path changes from folder navigation stay visible.
pub(in crate::ui) fn address(
    label: &'static str,
    draft: Signal<String>,
    readonly: impl Fn() -> bool + 'static,
    submit: impl Fn(&str) + 'static,
) -> impl IntoElement {
    nsh_base::input()
        .label(label)
        .placeholder(label.to_owned())
        .auto_correct(false)
        .auto_capitalize(AutoCapitalize::None)
        .auto_focus(true)
        .select_text_on_focus(true)
        .readonly(readonly)
        .value(move || draft.get())
        .on_change(move |value: &str| draft.set(value.to_owned()))
        .on_submit(submit)
        .px_2()
        .py_2()
        .min_h(|| px(theme().number("control-field").unwrap_or(36.0)))
        .rounded(|| theme().radius)
        .text_sm()
        .text_color(|| theme().foreground)
        .bg(|| theme().background)
        .focus(|s| s.bg(field_surface))
}

/// One native single-line editor and a keyboard-equivalent primary action.
pub(in crate::ui) fn command_line(
    label: &'static str,
    placeholder: &'static str,
    draft: Signal<String>,
    error: Signal<Option<&'static str>>,
    submit: impl Fn() + Copy + 'static,
) -> impl IntoElement {
    view()
        .gap_2()
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .child(
                    crate::ui::icon::Icon::Terminal
                        .view()
                        .size(px(18.))
                        .text_color(|| theme().muted_foreground),
                )
                .child(
                    text(label)
                        .text_sm()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(|| theme().foreground),
                )
                .child(
                    nsh_base::input()
                        .test_id("quick-address")
                        .label(label)
                        .placeholder(placeholder.to_owned())
                        .auto_focus(true)
                        .auto_correct(false)
                        .auto_capitalize(AutoCapitalize::None)
                        .default_value(draft.get_untracked())
                        .submit_behavior(SubmitBehavior::Submit)
                        .on_change(move |s: &str| {
                            draft.set(s.to_owned());
                            error.set(None);
                        })
                        .on_submit(move |s: &str| {
                            draft.set(s.to_owned());
                            submit()
                        })
                        .accessibility_state(move || AccessibilityState {
                            invalid: error.get().is_some(),
                            ..Default::default()
                        })
                        .accessibility_description(move || {
                            SharedString::from(error.get().unwrap_or_default())
                        })
                        .flex_1()
                        .min_w(px(0.))
                        .px_3()
                        .py_2()
                        .min_h(|| px(theme().number("control-field").unwrap_or(36.)))
                        .text_sm()
                        .rounded(|| theme().radius)
                        .bg(|| theme().background)
                        .text_color(|| theme().foreground)
                        .focus(|s| s.bg(field_surface)),
                )
                .child(super::action(
                    "quick-next",
                    || super::tr("Next", "下一步"),
                    || super::ActionStyle::Primary,
                    move || draft.with(|s| s.trim().is_empty()),
                    submit,
                )),
        )
        .child(when(
            move || error.get().is_some(),
            move || {
                text(move || error.get().unwrap_or_default())
                    .accessibility_live_region(|| nsh_core::LiveRegion::Polite)
                    .text_sm()
                    .text_color(|| theme().destructive)
            },
        ))
}
