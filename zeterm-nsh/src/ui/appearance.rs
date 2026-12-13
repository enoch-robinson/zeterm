use super::{
    controls::{Control, Frame, Material, base, tr},
    icon::Icon,
};
use nsh_base::{radio, radio_group, theme};
use nsh_core::element::input_modality;
use nsh_core::geometry::Axis;
use nsh_core::platform::InputModality;
use nsh_core::prelude::*;
use nsh_core::storage::Storage;

const PREFERENCE: &str = "appearance";
const SEGMENT: f32 = 48.0;

#[derive(Clone, Copy)]
pub struct Preference {
    pub choice: Signal<Appearance>,
    unsaved: Signal<bool>,
}

impl Preference {
    pub fn load() -> Self {
        let saved = match Storage::get_item(PREFERENCE).as_deref() {
            Some("light") => Appearance::Light,
            Some("dark") => Appearance::Dark,
            _ => Appearance::System,
        };
        let choice = signal(saved);
        let unsaved = signal(false);
        set_color_scheme(saved);
        Self { choice, unsaved }
    }

    pub fn apply(self, mode: Appearance) {
        let key = match mode {
            Appearance::Light => "light",
            Appearance::Dark => "dark",
            Appearance::System => "system",
        };
        self.choice.set(mode);
        set_color_scheme(mode);
        self.unsaved
            .set(Storage::set_item(PREFERENCE, key).is_err());
    }
}

pub fn switch(
    preference: Preference,
    on_pointer_change: impl Fn() + Copy + 'static,
    prefix: &'static str,
) -> impl IntoElement {
    let Preference { choice, unsaved } = preference;
    let option = move |mode, key: &'static str, label: &'static str, icon: Icon| {
        let selected = move || choice.get() == mode;
        let ink = move || {
            if selected() {
                theme().primary
            } else {
                theme().muted_foreground
            }
        };
        radio()
            .test_id(&format!("{prefix}{key}"))
            .accessibility_label(move || {
                let name = if mode == Appearance::System && selected() {
                    if dark() {
                        tr("System · dark", "跟随系统 · 深色")
                    } else {
                        tr("System · light", "跟随系统 · 浅色")
                    }
                } else {
                    label
                };
                Some(SharedString::from(name))
            })
            .tooltip(super::controls::hint(label))
            .checked(selected)
            .w(px(SEGMENT))
            .h(px(28.0))
            .rounded(move || theme().radius)
            .flex_row()
            .gap_1()
            .items_center()
            .justify_center()
            .feedback()
            .on_change(move |_: &bool| {
                preference.apply(mode);
                if input_modality() == Some(InputModality::Pointer) {
                    on_pointer_change();
                }
            })
            .child(icon.view().text_color(ink))
            .when(mode == Appearance::System, |r| {
                r.child(when(selected, move || {
                    Icon::system_indicator().text_color(ink)
                }))
            })
    };

    view()
        .flex_shrink_0()
        .items_center()
        .child(
            radio_group()
                .accessibility_label(tr("Appearance", "外观"))
                .axis(Axis::Horizontal)
                .flex_row()
                .frame(Frame::Segment)
                .bg(move || theme().background)
                .child(
                    view()
                        .absolute()
                        .left(|| Frame::Segment.inset(&theme()))
                        .top(|| Frame::Segment.inset(&theme()))
                        .pointer_events(PointerEvents::None)
                        .w(px(SEGMENT))
                        .h(px(28.0))
                        .bg(move || theme().popover)
                        .rounded(move || theme().radius)
                        .shadow_sm()
                        .transition_transform()
                        .duration(base)
                        .ease_in_out()
                        .translate_x(move || {
                            px(match choice.get() {
                                Appearance::Light => 0.0,
                                Appearance::Dark => SEGMENT,
                                Appearance::System => 2.0 * SEGMENT,
                            })
                        }),
                )
                .child(option(
                    Appearance::Light,
                    "light",
                    tr("Light", "浅色"),
                    Icon::Sun,
                ))
                .child(option(
                    Appearance::Dark,
                    "dark",
                    tr("Dark", "深色"),
                    Icon::Moon,
                ))
                .child(option(
                    Appearance::System,
                    "system",
                    tr("System", "跟随系统"),
                    Icon::System,
                )),
        )
        .child(when(
            move || unsaved.get(),
            || {
                text(tr("Theme not saved", "外观设置未保存"))
                    .text_color(move || theme().destructive)
                    .text_xs()
            },
        ))
}
