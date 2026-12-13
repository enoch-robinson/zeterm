//! Bounded per-row search. Copy one batch at a time; match off the UI thread.
use super::{Term, TerminalApi, text_width};
use crate::ui::{
    controls::{self, Material, tr},
    icon::Icon,
};
use nsh_base::{TerminalEmulator, theme};
use nsh_core::prelude::*;
use std::time::Duration;

#[derive(Clone, Copy, PartialEq)]
pub(super) struct Hit {
    pub row: usize,
    pub column: usize,
    pub width: usize,
}

const LIMIT: usize = 1000;
const BATCH: usize = 96;

fn compile(query: &str, pattern: bool, case_sensitive: bool) -> Option<regex::Regex> {
    if query.len() > 4096 {
        return None;
    }
    let literal;
    let expression = if pattern {
        query
    } else {
        literal = regex::escape(query);
        &literal
    };
    regex::RegexBuilder::new(expression)
        .case_insensitive(!case_sensitive)
        .size_limit(2 << 20)
        .dfa_size_limit(1 << 20)
        .build()
        .ok()
}

fn matches_in(rows: &[String], first: usize, matcher: &regex::Regex, hits: &mut Vec<Hit>) {
    for (offset, text) in rows.iter().enumerate() {
        let mut previous = 0;
        let mut column = 0;
        for found in matcher.find_iter(text).filter(|m| !m.is_empty()) {
            column += text_width(&text[previous..found.start()]);
            let width = text_width(found.as_str());
            hits.push(Hit {
                row: first + offset,
                column,
                width,
            });
            previous = found.end();
            column += width;
            if hits.len() > LIMIT {
                return;
            }
        }
    }
}

// The effect owns this task. A query or grid revision cancels its continuation;
// a worker already running can only finish its private batch, never publish it.
async fn search(
    term: Term,
    needle: String,
    pattern: bool,
    case_sensitive: bool,
) -> Option<Vec<Hit>> {
    timer(Duration::from_millis(120)).await;
    let mut matcher = blocking(move || compile(&needle, pattern, case_sensitive))
        .await
        .ok()??;
    let count = term.emu.borrow().line_count();
    let mut hits = Vec::new();
    for first in (0..count).step_by(BATCH) {
        let rows = {
            let grid = term.emu.borrow();
            let end = (first + BATCH).min(count).min(grid.line_count());
            (first..end)
                .map(|row| grid.line(row).text())
                .collect::<Vec<_>>()
        };
        (matcher, hits) = blocking(move || {
            matches_in(&rows, first, &matcher, &mut hits);
            (matcher, hits)
        })
        .await
        .ok()?;
        if hits.len() > LIMIT {
            break;
        }
    }
    Some(hits)
}

impl TerminalApi {
    pub(in crate::ui) fn find_panel(&self, close: impl Fn() + Copy + 'static) -> View {
        let query = signal(String::new());
        let pattern = signal(false);
        let case_sensitive = signal(true);
        let invalid = signal(false);
        let results = signal(Some(Vec::<Hit>::new()));
        let index = signal(0usize);
        let term = self.term.clone();
        let mark = term.hit;
        let list = term.list;
        cleanup(move || mark.set(None));
        effect(move || {
            let needle = query.get();
            invalid.set(false);
            index.set(0);
            if needle.is_empty() {
                results.set(Some(vec![]));
                return;
            }
            term.rev.get();
            results.set(None);
            let task = search(term.clone(), needle, pattern.get(), case_sensitive.get());
            let _scan = spawn(async move {
                let found = task.await;
                invalid.set(found.is_none());
                results.set(Some(found.unwrap_or_default()));
            });
        });
        effect(move || {
            let hit = results.with(|v| v.as_ref()?.get(index.get()).copied());
            mark.set(hit);
            if let Some(hit) = hit {
                list.scroll_to_index(
                    hit.row as u32,
                    nsh_core::geometry::Percentage(0.5),
                    px(0.),
                    false,
                );
            }
        });
        let count = move || results.with(|v| v.as_ref().map_or(0, Vec::len).min(LIMIT));
        let step = move |back: bool| {
            let n = count();
            if n > 0 {
                index.update(|i| *i = (*i + if back { n - 1 } else { 1 }) % n);
            }
        };
        on_key_with(
            "escape",
            KeyOptions {
                when: nsh_core::keymap::When::Always,
                ..Default::default()
            },
            move |_| close(),
        );
        let toggle =
            move |id: &'static str, label: &'static str, icon: Icon, state: Signal<bool>| {
                controls::actions::icon_button(
                    label,
                    icon.view(),
                    move || state.get(),
                    || false,
                    move || state.update(|v| *v = !*v),
                )
                .test_id(id)
            };
        let nav = move |back| {
            controls::icon_action(
                if back {
                    tr("Previous match", "上一个匹配")
                } else {
                    tr("Next match", "下一个匹配")
                },
                Icon::Chevron
                    .view()
                    .rotate(deg(if back { -90. } else { 90. })),
                move || count() == 0,
                move || step(back),
            )
        };
        view()
            .absolute()
            .right_3()
            .top_2()
            .flex_row()
            .items_center()
            .gap_1()
            .frame(controls::Frame::Overlay)
            .lit("popover", "panel-base")
            .shadow_md()
            .child(
                view()
                    .w(|| px(220. * nsh_core::element::font_scale().min(1.5)))
                    .child(controls::name_field(
                        String::new(),
                        "terminal-find",
                        tr("Find in terminal", "在终端中查找"),
                        move |v| query.set(v.to_owned()),
                        move || step(false),
                    )),
            )
            .child(toggle(
                "find-case",
                tr("Match case", "区分大小写"),
                Icon::MatchCase,
                case_sensitive,
            ))
            .child(toggle(
                "find-regex",
                tr("Regular expression", "正则表达式"),
                Icon::Regex,
                pattern,
            ))
            .child(
                text(move || {
                    if query.with(String::is_empty) {
                        return String::new();
                    }
                    if invalid.get() {
                        return tr("Invalid query", "查询无效").into();
                    }
                    if results.with(Option::is_none) {
                        return "…".into();
                    }
                    let n = count();
                    if n == 0 {
                        return tr("No matches", "无匹配").into();
                    }
                    format!(
                        "{} / {}{}",
                        index.get() + 1,
                        n,
                        if results.with(|v| v.as_ref().is_some_and(|h| h.len() > LIMIT)) {
                            "+"
                        } else {
                            ""
                        }
                    )
                })
                .min_w(|| px(76. * nsh_core::element::font_scale()))
                .text_center()
                .text_xs()
                .text_color(move || {
                    if invalid.get() {
                        theme().destructive
                    } else {
                        theme().muted_foreground
                    }
                }),
            )
            .child(nav(true))
            .child(nav(false))
            .child(controls::actions::dismiss(
                "close-find",
                tr("Close search", "关闭查找"),
                close,
            ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn literal_and_regex_use_cell_positions_and_skip_empty_matches() {
        let rows = ["中A. e\u{301}aX".to_owned()];
        let mut hits = vec![];
        matches_in(&rows, 96, &compile("A.", false, true).unwrap(), &mut hits);
        assert_eq!(hits.len(), 1);
        assert_eq!((hits[0].row, hits[0].column, hits[0].width), (96, 2, 2));
        hits.clear();
        matches_in(&rows, 96, &compile("^|a.", true, false).unwrap(), &mut hits);
        assert_eq!(hits.iter().map(|h| h.column).collect::<Vec<_>>(), [2, 6]);
        assert!(compile("[", true, false).is_none());
    }
}
