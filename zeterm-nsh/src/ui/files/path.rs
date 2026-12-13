//! Both columns navigate committed paths; typed paths stay separate until listed.
use super::{
    Browser, Icon,
    controls::{self, Control},
    tr,
};
use nsh_base::{button, theme};
use nsh_core::prelude::*;
use std::path::Path;

fn name(path: &str, remote: bool) -> &str {
    if remote {
        path.rsplit('/')
            .next()
            .filter(|s| !s.is_empty())
            .unwrap_or("/")
    } else {
        Path::new(path)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or(path)
    }
}

fn parent(path: &str, remote: bool) -> Option<&str> {
    if remote {
        let (prefix, _) = path.trim_end_matches('/').rsplit_once('/')?;
        Some(if prefix.is_empty() { "/" } else { prefix })
    } else {
        Path::new(path).parent()?.to_str()
    }
}

pub(super) fn bar(browser: Browser, remote: bool, label: &'static str) -> impl IntoElement {
    let edit = browser.addressing;
    let open_editor = move || edit.set(true);
    view()
        .flex_row()
        .items_center()
        .min_w(px(0.))
        .min_h(|| {
            px(theme()
                .number("control-field")
                .unwrap_or(36.)
                .max(20. * nsh_core::element::font_scale() + 16.))
        })
        .rounded(|| theme().radius)
        .bg(|| theme().background)
        .child(dynamic(move || {
            if edit.get() {
                return view()
                    .flex_row()
                    .flex_1()
                    .items_center()
                    .child(view().flex_1().min_w(px(0.)).child(controls::address(
                        label,
                        browser.draft,
                        move || browser.blocked(),
                        move |path| browser.open((!path.is_empty()).then(|| path.to_owned())),
                    )))
                    .child(controls::icon_action(
                        tr("Cancel path edit", "取消编辑路径"),
                        Icon::Cancel.view(),
                        move || browser.blocked(),
                        move || {
                            browser.draft.set(browser.path().unwrap_or_default());
                            edit.set(false);
                        },
                    ));
            }
            let path = browser.path().unwrap_or_default();
            let limit = if nsh_core::element::font_scale() > 1.5 {
                1
            } else {
                2
            };
            let mut ancestors = Vec::new();
            let mut next = parent(&path, remote);
            while let Some(folder) = next {
                if ancestors.len() == limit {
                    break;
                }
                ancestors.push(folder);
                next = parent(folder, remote);
            }
            let mut row = view()
                .flex_row()
                .flex_1()
                .min_w(px(0.))
                .items_center()
                .px_1();
            if next.is_some() {
                row = row.child(text("…").text_sm().text_color(|| theme().muted_foreground));
            }
            for folder in ancestors.into_iter().rev() {
                let target = folder.to_owned();
                row = row
                    .child(
                        button()
                            .compact()
                            .px_2()
                            .min_w(px(0.))
                            .max_w(relative(0.25))
                            .justify_center()
                            .rounded(|| theme().radius)
                            .feedback()
                            .accessibility_label(target.clone())
                            .disabled(move || browser.blocked())
                            .on_press(move || browser.open(Some(target.clone())))
                            .child(
                                text(name(folder, remote).to_owned())
                                    .truncate()
                                    .text_sm()
                                    .text_color(|| theme().muted_foreground),
                            ),
                    )
                    .child(
                        Icon::Chevron
                            .view()
                            .size(px(12.))
                            .flex_shrink_0()
                            .text_color(|| theme().muted_foreground),
                    );
            }
            row.child(
                button()
                    .compact()
                    .px_2()
                    .flex_1()
                    .min_w(px(0.))
                    .flex_row()
                    .items_center()
                    .gap_1()
                    .rounded(|| theme().radius)
                    .feedback()
                    .accessibility_label(format!("{label}: {path}"))
                    .disabled(move || browser.blocked())
                    .on_press(open_editor)
                    .child(
                        text(if path.is_empty() {
                            label.to_owned()
                        } else {
                            name(&path, remote).to_owned()
                        })
                        .flex_1()
                        .truncate()
                        .text_sm()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(|| theme().foreground),
                    )
                    .child(
                        Icon::Edit
                            .view()
                            .size(px(16.))
                            .text_color(|| theme().muted_foreground),
                    ),
            )
        }))
}
