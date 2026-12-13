//! Only Apply changes the terminal theme and family. The specimen
//! never consumes session data or resolves colors from a running pane.
use crate::ui::{
    controls::{self, ActionStyle, tr},
    palette,
    terminal::fonts,
    zoom::Zoom,
};
use nsh_base::theme;
use nsh_core::prelude::*;

#[derive(Clone, Copy)]
struct Draft {
    family: Signal<String>,
    scheme: Signal<String>,
}

impl Draft {
    fn color(self, index: usize) -> AdaptiveColor {
        self.scheme.with(|name| palette::preview(name, index))
    }

    fn sample(self, zoom: Zoom) -> impl IntoElement {
        let mut strip = view()
            .flex_row()
            .gap_1()
            .accessibility_elements_hidden(true);
        for i in 1..=6 {
            strip = strip.child(
                view()
                    .size(px(9.0))
                    .rounded_full()
                    .bg(move || self.color(i)),
            );
        }
        view()
            .p_4()
            .gap_3()
            .rounded(|| px(theme().number("radius-panel").unwrap_or(12.0)))
            .border_1()
            .border_color(|| theme().border)
            .bg(move || self.color(17))
            .child(
                view()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(
                        text(tr("Preview", "预览"))
                            .flex_1()
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(move || self.color(16)),
                    )
                    .child(strip),
            )
            .child(
                view()
                    .gap_1()
                    .font_family(move || {
                        self.family.with(|f| {
                            if f.is_empty() {
                                theme()
                                    .font_mono
                                    .clone()
                                    .unwrap_or_else(|| "monospace".into())
                            } else {
                                SharedString::from(format!("{f}, monospace"))
                            }
                        })
                    })
                    .text_size(move || px(zoom.points()))
                    .line_height(move || nsh_core::LineHeight::from(zoom.line_height()))
                    .text_color(move || self.color(16))
                    .child(
                        view()
                            .flex_row()
                            .flex_wrap()
                            .child(text("dev ").text_color(move || self.color(2)))
                            .child(text("~/app ").text_color(move || self.color(4)))
                            .child(text("❯ git status")),
                    )
                    .child(text("Aa  0O  1lI  {}  中文")),
            )
    }
}

fn picker(
    id: &'static str,
    label: &'static str,
    default: &'static str,
    names: Vec<String>,
    value: Signal<String>,
) -> impl IntoElement {
    let items = std::iter::once((String::new(), default.to_owned()))
        .chain(
            names
                .into_iter()
                .filter(|s| !s.is_empty())
                .map(|s| (s.clone(), s)),
        )
        .collect();
    view().flex_1().min_w(px(0.0)).child(controls::select_field(
        id,
        label,
        items,
        move || value.get(),
        move |name| value.set(name),
        |name| format!("item:{name}").into(),
    ))
}

pub(super) fn editor(zoom: Zoom) -> impl IntoElement {
    let draft = Draft {
        family: signal(fonts::current()),
        scheme: signal(palette::current()),
    };
    let failed = signal(false);
    let dirty = move || {
        failed.get()
            || draft.family.get() != fonts::current()
            || draft.scheme.get() != palette::current()
    };
    let save = move || {
        let family = fonts::apply(draft.family.get_untracked());
        let scheme = palette::apply(draft.scheme.get_untracked());
        failed.set(!family || !scheme);
    };
    view()
        .gap_3()
        .child(
            view()
                .flex_row()
                .gap_3()
                .child(picker(
                    "terminal-palette",
                    tr("Terminal theme", "终端主题"),
                    tr("Match appearance", "跟随界面"),
                    palette::PRESETS.iter().map(|n| n.to_string()).collect(),
                    draft.scheme,
                ))
                .child(picker(
                    "terminal-family",
                    tr("Font family", "等宽字体"),
                    tr("System mono", "系统等宽字体"),
                    fonts::families(),
                    draft.family,
                )),
        )
        .child(draft.sample(zoom))
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .child(
                    text(move || {
                        if failed.get() {
                            tr("Could not save. Try again.", "保存失败，请重试。")
                        } else if dirty() {
                            tr("Not applied yet", "尚未应用")
                        } else {
                            tr("For all sessions", "用于所有会话")
                        }
                    })
                    .flex_1()
                    .text_xs()
                    .text_color(move || {
                        if failed.get() {
                            theme().destructive
                        } else {
                            theme().muted_foreground
                        }
                    }),
                )
                .child(controls::secondary(
                    "terminal-defaults",
                    tr("Defaults", "恢复默认"),
                    move || {
                        draft.family.set(String::new());
                        draft.scheme.set(String::new());
                    },
                ))
                .child(controls::action(
                    "terminal-apply",
                    move || {
                        if dirty() {
                            tr("Apply", "应用")
                        } else {
                            tr("Applied", "已应用")
                        }
                    },
                    move || {
                        if dirty() {
                            ActionStyle::Primary
                        } else {
                            ActionStyle::Quiet
                        }
                    },
                    move || !dirty(),
                    save,
                )),
        )
}
