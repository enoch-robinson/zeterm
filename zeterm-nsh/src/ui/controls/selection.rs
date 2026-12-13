//! Selection keys belong to one immutable collection snapshot. Replace or
//! filter the collection only after clearing its selection.
use super::{icon_action, tr};
use crate::ui::icon::Icon;
use nsh_base::theme;
use nsh_core::prelude::*;
use std::collections::BTreeSet;

#[derive(Clone, Copy)]
pub(in crate::ui) struct Selection(Signal<BTreeSet<usize>>);

impl Selection {
    pub fn new() -> Self {
        Self(signal(BTreeSet::new()))
    }
    pub fn keys(self) -> BTreeSet<usize> {
        self.0.get_untracked()
    }
    pub fn len(self) -> usize {
        self.0.with(BTreeSet::len)
    }
    pub fn contains(self, key: usize) -> bool {
        self.0.with(|s| s.contains(&key))
    }
    pub fn clear(self) {
        self.0.set(BTreeSet::new());
    }
    pub fn toggle(self, key: usize) {
        self.0.update(|s| {
            if !s.remove(&key) {
                s.insert(key);
            }
        });
    }

    /// A compact bar for a bounded operation. Never silently select a prefix.
    pub fn bar(
        self,
        id: &'static str,
        visible: Memo<Vec<usize>>,
        capacity: impl Fn() -> usize + Copy + 'static,
        cancel: impl Fn() + 'static,
        review: impl Fn() + 'static,
        ready: impl Fn() -> bool + Copy + 'static,
    ) -> impl IntoElement {
        let over = move || self.len() > capacity();
        self.toolbar(id, visible, capacity, cancel)
            .child(super::action(
                id,
                || tr("Review…", "复核…"),
                || super::ActionStyle::Primary,
                move || self.len() == 0 || over() || !ready(),
                review,
            ))
    }

    pub fn toolbar(
        self,
        id: &'static str,
        visible: Memo<Vec<usize>>,
        capacity: impl Fn() -> usize + Copy + 'static,
        cancel: impl Fn() + 'static,
    ) -> View {
        let all = move || self.len() > 0 && self.len() == visible.with(Vec::len);
        let over = move || self.len() > capacity();
        view()
            .flex_row()
            .items_center()
            .flex_1()
            .gap_1()
            .child(icon_action(
                tr("Exit selection", "退出多选"),
                Icon::Cancel.view(),
                || false,
                cancel,
            ))
            .child(
                text(move || format!("{} / {}", self.len(), capacity()))
                    .tabular_nums()
                    .text_xs()
                    .text_color(move || {
                        if over() {
                            theme().destructive
                        } else {
                            theme().foreground
                        }
                    })
                    .tooltip(super::hint(tr("Selected / available", "已选 / 可选数量"))),
            )
            .child(view().flex_1())
            .child(super::actions::secondary_when(
                format!("{id}-all"),
                move || {
                    if all() {
                        tr("Clear", "清空")
                    } else {
                        tr("All", "全选")
                    }
                },
                move || visible.with(Vec::is_empty),
                move || {
                    if all() {
                        self.clear()
                    } else {
                        self.0.set(visible.with(|v| v.iter().copied().collect()))
                    }
                },
            ))
    }
}
