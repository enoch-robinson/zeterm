//! Closed-tab history retains only local presentation metadata, never a pane or its output.
use super::{Desk, Pane, Sessions, Slot, runtime};
use nsh_core::prelude::*;

#[derive(Clone, PartialEq)]
pub(super) struct Closed {
    name: String,
    pinned: bool,
    index: usize,
}

impl Sessions {
    pub(in crate::ui) fn can_reopen(self) -> bool {
        self.closed.with(|v| !v.is_empty())
    }

    pub(in crate::ui) fn reopen(self, desk: Desk) {
        if self.modal() || desk.panel_open() {
            return;
        }
        let Some(entry) = self.closed.with_untracked(|v| v.last().cloned()) else {
            return;
        };
        let pane = self.allocate(Slot::Restored);
        batch(|| {
            self.closed.update(|v| {
                v.pop();
            });
            pane.alias.set(entry.name);
            pane.pinned.set(entry.pinned);
            desk.focus_mode.set(false);
            let welcome = desk.initial.get_untracked();
            desk.initial.set(false);
            self.panes.update(|v| {
                if welcome {
                    v.clear();
                }
                let boundary = v.partition_point(|p| p.pinned.get_untracked());
                let at = if entry.pinned {
                    entry.index.min(boundary)
                } else {
                    entry.index.clamp(boundary, v.len())
                };
                v.insert(at, pane);
            });
            self.activate(pane);
        });
        let _focus = request_animation_frame(move |_| {
            if self.active.get_untracked() == pane
                && pane.waiting()
                && !self.modal()
                && !desk.panel_open()
            {
                pane.focus();
            }
        });
    }

    pub(in crate::ui) fn close_tab(self, desk: Desk, pane: Pane) {
        if self.modal()
            || desk.panel_open()
            || desk.initial.get_untracked()
            || !self.panes.with_untracked(|v| v.contains(&pane))
            || pane.action_disabled()
        {
            return;
        }
        if pane.removable() {
            self.finish_close(desk, pane);
        } else if pane.current().is_some() {
            self.select(pane);
            pane.owner
                .run(|| runtime::request_close(pane, desk, self, true));
        }
    }

    // Completion can be delayed by process shutdown. Remove by identity, even
    // if the user has already switched to another terminal.
    pub(super) fn finish_close(self, desk: Desk, pane: Pane) {
        let Some(index) = self
            .panes
            .with_untracked(|v| v.iter().position(|p| *p == pane))
        else {
            return;
        };
        if !pane.removable() {
            return;
        }
        let selected = self.active.get_untracked() == pane;
        let sibling = self.splits.sibling(pane.id);
        let next = self.panes.with_untracked(|v| {
            v.iter()
                .copied()
                .find(|p| Some(p.id) == sibling)
                .or_else(|| v.get(index + 1).copied())
                .or_else(|| index.checked_sub(1).map(|i| v[i]))
        });
        batch(|| {
            if !pane.remote() {
                self.closed.update(|v| {
                    if v.len() == 16 {
                        v.remove(0);
                    }
                    v.push(Closed {
                        name: pane.alias.get_untracked(),
                        pinned: pane.pinned.get_untracked(),
                        index,
                    });
                });
            }
            self.splits.remove(pane.id);
            if let Some(next) = next {
                self.panes.update(|v| {
                    v.remove(index);
                });
                if selected {
                    self.activate(next);
                } else {
                    self.save();
                }
            } else {
                let empty = self.allocate(Slot::Idle);
                self.panes.set(vec![empty]);
                self.activate(empty);
                desk.focus_mode.set(false);
                desk.initial.set(true);
            }
        });
        if selected
            && let Some(next) = next
            && !desk.panel_open()
        {
            next.focus();
        }
    }
}
