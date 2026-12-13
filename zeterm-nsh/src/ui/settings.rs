mod specimen;
use nsh_base::theme;
use nsh_core::prelude::*;

use super::{
    appearance::{self, Preference},
    controls::{self, tr},
    workspace::Desk,
};

pub fn preferences(desk: Desk, preference: Preference) -> impl IntoElement {
    let zoom = desk.zoom;
    let step = move |id, label| {
        controls::actions::quiet(
            id,
            move || label,
            || false,
            move || !zoom.can_apply(id),
            move || zoom.apply(id),
        )
    };
    let query = signal(String::new());
    let filter = signal(0usize);
    let groups = [
        (
            "appearance light dark system theme 外观 浅色 深色 系统 主题",
            tr("Appearance", "外观"),
        ),
        (
            "terminal theme font family size colors preview 终端 主题 字体 字号 配色 预览 等宽",
            tr("Terminal", "终端"),
        ),
        (
            "layout window title bar assets sidebar pin 布局 窗口栏 资产 侧栏 固定",
            tr("Layout", "布局"),
        ),
    ];
    let matches = move |index: usize| {
        (filter.get() == 0 || filter.get() == index + 1)
            && query.with(|q| {
                q.split_whitespace()
                    .all(|part| groups[index].0.contains(part))
            })
    };
    let mut navigation = view().gap_1().child(controls::field(
        "settings-search",
        tr("Search settings", "搜索设置"),
        false,
        true,
        String::new(),
        move |value| {
            query.set(value.to_lowercase());
            filter.set(0);
        },
        || {},
    ));
    for (idx, id) in [
        "settings-all",
        "settings-appearance",
        "settings-terminal",
        "settings-layout",
    ]
    .into_iter()
    .enumerate()
    {
        let label = if idx == 0 {
            tr("All settings", "全部设置")
        } else {
            groups[idx - 1].1
        };
        navigation = navigation.child(controls::actions::category(
            id,
            label,
            move || filter.get() == idx,
            move || filter.set(idx),
        ));
    }
    let section = move |idx: usize| {
        view()
            .gap_3()
            .p_3()
            .style_when(move || !matches(idx), |s| s.hidden())
    };
    let wide = || window().width.0 >= 800. * nsh_core::element::font_scale();
    view()
        .gap_4()
        .style_when(wide, |s| s.flex_row())
        .child(navigation.style_when(wide, |s| s.w(|| px((window().width.0 * 0.2).min(200.)))))
        .child(
            view()
                .gap_3()
                .min_w(px(0.))
                .style_when(wide, |s| s.flex_1())
                .child(when(
                    move || !(0..3).any(matches),
                    || {
                        text(tr("No matching settings", "没有匹配的设置"))
                            .text_sm()
                            .text_color(|| theme().muted_foreground)
                    },
                ))
                .child(
                    section(0).child(
                        view()
                            .flex_row()
                            .flex_wrap()
                            .items_center()
                            .gap_2()
                            .child(
                                text(tr("Appearance", "外观"))
                                    .text_sm()
                                    .font_weight(FontWeight::MEDIUM)
                                    .flex_1(),
                            )
                            .child(appearance::switch(preference, || {}, "settings-")),
                    ),
                )
                .child(
                    section(1)
                        .child(when(super::terminal::fonts::loaded, move || {
                            specimen::editor(zoom)
                        }))
                        .child(
                            view()
                                .flex_row()
                                .flex_wrap()
                                .gap_2()
                                .items_center()
                                .child(
                                    text(tr("Terminal font size", "终端字号"))
                                        .text_sm()
                                        .flex_1(),
                                )
                                .child(
                                    text(move || format!("{} pt", zoom.points()))
                                        .text_sm()
                                        .tabular_nums(),
                                )
                                .child(step("smaller", tr("Smaller", "减小")))
                                .child(step("larger", tr("Larger", "增大")))
                                .child(step("reset-size", tr("Reset", "还原"))),
                        )
                        .child(when(
                            move || zoom.unsaved.get(),
                            || {
                                text(tr("Font size not saved", "字号未保存"))
                                    .text_sm()
                                    .text_color(move || theme().destructive)
                            },
                        )),
                )
                .child(
                    section(2)
                        .child(
                            view()
                                .flex_row()
                                .items_center()
                                .flex_wrap()
                                .gap_2()
                                .child(text(tr("Assets sidebar", "资产侧栏")).text_sm().flex_1())
                                .child(controls::actions::quiet(
                                    "pin-assets",
                                    move || {
                                        if desk.pinned.get() {
                                            tr("Unpin", "取消固定")
                                        } else {
                                            tr("Pin", "固定")
                                        }
                                    },
                                    move || desk.pinned.get(),
                                    || false,
                                    move || desk.toggle_pin(),
                                )),
                        )
                        .child(when(
                            move || desk.pinned.get() && !desk.docked.get(),
                            || {
                                text(tr(
                                    "The sidebar will return when 80 columns fit.",
                                    "终端可容纳 80 列时，侧栏将自动恢复。",
                                ))
                                .text_sm()
                                .text_color(move || theme().muted_foreground)
                            },
                        ))
                        .child(when(
                            move || desk.pin_unsaved.get(),
                            || {
                                text(tr("Sidebar preference not saved", "侧栏设置未保存"))
                                    .text_sm()
                                    .text_color(move || theme().destructive)
                            },
                        ))
                        .child(super::chrome::preference()),
                ),
        )
}
