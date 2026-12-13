mod close;
mod manage;
mod menu;
mod reorder;
mod runtime;
mod view;

use runtime::Slot;
pub(super) use runtime::{launch, toggle_shell};

use super::{
    controls::{self, tr},
    split::{Saved, Tree},
    terminal::{Terminal, TerminalApi},
    workspace::Desk,
};
use nsh_core::{
    element::{ComponentRef, create_root},
    prelude::*,
};

#[derive(Clone, Copy)]
pub(super) struct Pane {
    pub id: u64,
    pub owner: Owner,
    size: Signal<Option<portable_pty::PtySize>>,
    ssh_label: Signal<Option<String>>,
    pub account: Stored<String>,
    slot: Signal<Slot>,
    pub status: Signal<String>,
    pub transfer: super::files::Transfer,
    alias: Signal<String>,
    pinned: Signal<bool>,
    tab_frame: Signal<Bounds<Points>>,
    pub confirming: Signal<bool>,
    pub dialog: controls::PendingDialog,
    pub handle: ComponentRef<Terminal>,
    open_button: ElementRef,
}

impl PartialEq for Pane {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

impl Pane {
    fn new(id: u64, slot: Slot) -> Self {
        let (_, pane) = create_root(|| Self {
            id,
            owner: Owner::current(),
            size: signal(None),
            ssh_label: signal(None),
            account: stored(String::new()),
            slot: signal_with(slot, SignalEquals::Never),
            transfer: super::files::Transfer::new(),
            status: signal(tr("Ready", "就绪").to_owned()),
            alias: signal(String::new()),
            pinned: signal(false),
            tab_frame: signal(Bounds::default()),
            confirming: signal(false),
            dialog: signal_with(None, SignalEquals::Never),
            handle: component_ref(),
            open_button: element_ref(),
        });
        pane
    }

    pub fn remote(self) -> bool {
        self.ssh_label.with(Option::is_some)
    }

    pub fn focus(self) {
        if self.slot.with_untracked(Slot::restored) {
            self.open_button.focus();
        } else if let Some(api) = self.handle.api::<TerminalApi>() {
            api.focus();
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Sessions {
    closed: Signal<Vec<close::Closed>>,
    gap: Signal<Option<reorder::Gap>>,
    renaming: Signal<bool>,
    pub finding: Signal<bool>,
    pub surface: Signal<Bounds<Points>>,
    pub drop_preview: Signal<Option<(u64, super::split::Zone)>>,
    pub splits: super::split::Splits,
    pub panes: Signal<Vec<Pane>>,
    pub active: Signal<Pane>,
    pub unsaved: Signal<bool>,
    pub generation: Signal<u64>,
    last_local: Signal<u64>,
    next: Signal<u64>,
    root: Owner,
}

impl Sessions {
    pub fn new(desk: Desk) -> Self {
        let saved = Saved::load();
        let restoring = saved.is_some();
        let Saved {
            ids,
            selected,
            groups,
            mut names,
            pinned,
        } = saved.unwrap_or(Saved {
            ids: vec![1],
            selected: 1,
            groups: vec![],
            names: Default::default(),
            pinned: 0,
        });
        let next = ids
            .iter()
            .copied()
            .chain(groups.iter().map(super::split::Tree::max_id))
            .max()
            .unwrap_or_default()
            + 1;
        let initial = if restoring {
            Slot::Restored
        } else {
            Slot::Idle
        };
        let panes: Vec<_> = ids
            .into_iter()
            .enumerate()
            .map(|(i, id)| {
                let pane = Pane::new(id, initial.clone());
                pane.pinned.set(i < pinned);
                if let Some(name) = names.remove(&id) {
                    pane.alias.set(name);
                }
                pane
            })
            .collect();
        let chosen = *panes
            .iter()
            .find(|p| p.id == selected)
            .expect("validated active pane");
        let active = signal(chosen);
        if restoring {
            desk.initial.set(false);
            let _focus = request_animation_frame(move |_| {
                if active.get_untracked() == chosen && chosen.slot.with_untracked(Slot::restored) {
                    chosen.focus();
                }
            });
        }
        let all = Self {
            closed: signal(Vec::new()),
            gap: signal(None),
            renaming: signal(false),
            finding: signal(false),
            surface: signal(Bounds::default()),
            drop_preview: signal(None),
            splits: super::split::Splits::new(active, groups, desk.focus_mode),
            panes: signal(panes),
            active,
            unsaved: signal(false),
            generation: signal(0),
            last_local: signal(selected),
            next: signal(next),
            root: Owner::current(),
        };
        effect(move || {
            let pane = all.active.get();
            desk.size.set(pane.size.get().unwrap_or_default());
            let progress = pane.ready().then(|| pane.transfer.summary(false)).flatten();
            let mut status = progress.unwrap_or_else(|| pane.status.get());
            let background = all.panes.with(|panes| {
                panes
                    .iter()
                    .filter(|p| **p != pane && p.transfer.active())
                    .count()
            });
            if background > 0 {
                status = format!(
                    "{} {background} · {status}",
                    tr("Background transfers:", "后台传输：")
                );
            }
            let issues: usize = all
                .panes
                .with(|v| v.iter().map(|p| p.transfer.attention()).sum());
            if issues > 0 {
                status = format!(
                    "{issues} {} · {status}",
                    if issues == 1 {
                        tr("needs review", "项待检查")
                    } else {
                        tr("need review", "项待检查")
                    }
                );
            }
            desk.status.set(status);
            desk.ready.set(pane.ready());
        });
        all
    }

    pub fn save(self) {
        // A restored leaf always offers a local shell. Never restore an SSH
        // pane as one, including when it has local split siblings.
        let local: Vec<_> = self.panes.with_untracked(|panes| {
            panes
                .iter()
                .filter(|p| p.ssh_label.with_untracked(Option::is_none))
                .copied()
                .collect()
        });
        let ids: Vec<_> = local.iter().map(|p| p.id).collect();
        let selected = self.last_local.get_untracked();
        let saved = Saved {
            pinned: local
                .iter()
                .take_while(|p| p.pinned.get_untracked())
                .count(),
            names: local
                .iter()
                .filter_map(|p| {
                    p.alias
                        .with_untracked(|s| (!s.is_empty()).then(|| (p.id, s.clone())))
                })
                .collect(),
            selected: if ids.contains(&selected) {
                selected
            } else {
                ids.first().copied().unwrap_or_default()
            },
            groups: self
                .splits
                .groups
                .get_untracked()
                .into_iter()
                .filter_map(|tree| local_tree(tree, &ids))
                .filter(|tree| matches!(tree, Tree::Cut { .. }))
                .collect(),
            ids,
        };
        self.unsaved.set(!saved.store());
    }

    pub fn modal(self) -> bool {
        self.renaming.get_untracked()
            || self.active.get_untracked().dialog.get_untracked().is_some()
    }

    pub fn receive_focus(self, pane: Pane) {
        if !self.modal() && self.splits.visible(pane.id) {
            self.activate(pane);
        }
    }

    pub(in crate::ui) fn activate(self, pane: Pane) {
        if pane != self.active.get_untracked() {
            self.finding.set(false);
            self.generation.update(|n| *n += 1);
            if pane.ssh_label.with_untracked(Option::is_none) {
                self.last_local.set(pane.id);
            }
            self.active.set(pane);
            self.save();
        }
    }

    fn select(self, pane: Pane) {
        if !self.modal() {
            self.activate(pane);
            pane.focus();
        }
    }

    pub fn add(self, desk: Desk, axis: Option<nsh_core::geometry::Axis>) {
        if self.modal() {
            return;
        }
        if desk.initial.get_untracked() {
            launch(self.active.get_untracked(), desk, self);
            return;
        }
        desk.focus_mode.set(false);
        let pane = self.allocate(Slot::AwaitingSize);
        if let Some(axis) = axis {
            self.splits
                .divide(self.active.get_untracked().id, pane.id, axis);
        }
        self.panes.update(|v| v.push(pane));
        self.select(pane);
    }

    fn allocate(self, slot: Slot) -> Pane {
        let id = self.next.get_untracked();
        self.next.set(id + 1);
        self.root.run(|| Pane::new(id, slot))
    }

    pub fn attach_ssh(
        self,
        desk: Desk,
        session: crate::local::Session,
        output: async_channel::Receiver<crate::local::Output>,
        label: String,
        account: String,
    ) -> u64 {
        let reuse = desk.initial.get_untracked();
        let pane = if reuse {
            self.active.get_untracked()
        } else {
            self.allocate(Slot::Idle)
        };
        batch(|| {
            desk.initial.set(false);
            pane.account.replace(account);
            pane.ssh_label.set(Some(label));
            pane.status
                .set(tr("Opening SSH terminal…", "正在打开 SSH 终端…").into());
            pane.slot.set(Slot::Mounting(session, output));
            if !reuse {
                self.panes.update(|v| v.push(pane));
                self.select(pane);
            }
        });
        // The welcome pane may already have reported its first layout.
        pane.mount_ssh(desk, self);
        pane.id
    }

    fn neighbor(self, back: bool) -> Pane {
        let active = self.active.get_untracked();
        self.panes.with_untracked(|v| {
            let at = v.iter().position(|p| *p == active).unwrap_or(0);
            v[if back {
                (at + v.len() - 1) % v.len()
            } else {
                (at + 1) % v.len()
            }]
        })
    }
}

fn local_tree(tree: Tree, ids: &[u64]) -> Option<Tree> {
    match tree {
        Tree::Leaf(id) => ids.contains(&id).then_some(Tree::Leaf(id)),
        Tree::Cut {
            id,
            axis,
            ratio,
            children,
        } => {
            let [a, b] = *children;
            match (local_tree(a, ids), local_tree(b, ids)) {
                (Some(a), Some(b)) => Some(Tree::Cut {
                    id,
                    axis,
                    ratio,
                    children: Box::new([a, b]),
                }),
                (a, b) => a.or(b),
            }
        },
    }
}

#[cfg(test)]
mod tests {
    use super::{Tree, local_tree};
    use nsh_core::geometry::Axis;

    #[test]
    fn restoring_mixed_splits_keeps_only_local_geometry() {
        let split = |id, left, right| Tree::Cut {
            id,
            axis: Axis::Horizontal,
            ratio: 0.625,
            children: Box::new([left, right]),
        };
        let mixed = split(2, split(3, Tree::Leaf(1), Tree::Leaf(3)), Tree::Leaf(2));
        assert_eq!(
            local_tree(mixed.clone(), &[2, 3]),
            Some(split(2, Tree::Leaf(3), Tree::Leaf(2)))
        );
        assert_eq!(local_tree(mixed, &[]), None);
    }
}
