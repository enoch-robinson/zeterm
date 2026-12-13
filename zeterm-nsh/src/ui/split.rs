//! Keep geometry independent from the lifetime of keyed terminal surfaces.
mod docking;
mod saved;
use super::controls::{divider::divider, tr};
pub(super) use docking::Zone;
use nsh_core::{geometry::Axis, prelude::*};
pub(super) use saved::Saved;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}
const FULL: Rect = Rect {
    x: 0.,
    y: 0.,
    w: 1.,
    h: 1.,
};

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) enum Tree {
    Leaf(u64),
    Cut {
        id: u64,
        #[serde(with = "saved::Direction")]
        axis: Axis,
        ratio: f32,
        children: Box<[Tree; 2]>,
    },
}

impl Tree {
    pub fn max_id(&self) -> u64 {
        match self {
            Self::Leaf(id) => *id,
            Self::Cut { id, children, .. } => {
                (*id).max(children[0].max_id()).max(children[1].max_id())
            },
        }
    }

    fn contains(&self, id: u64) -> bool {
        match self {
            Self::Leaf(n) => *n == id,
            Self::Cut { children, .. } => children.iter().any(|child| child.contains(id)),
        }
    }

    // Prefer the pane beside the removed leaf, not the first visible tab.
    fn sibling(&self, id: u64) -> Option<u64> {
        let Self::Cut { children, .. } = self else {
            return None;
        };
        for i in 0..2 {
            if children[i] == Self::Leaf(id) {
                let mut other = &children[1 - i];
                while let Self::Cut { children, .. } = other {
                    other = &children[i];
                }
                if let Self::Leaf(next) = other {
                    return Some(*next);
                }
            }
        }
        children.iter().find_map(|child| child.sibling(id))
    }

    fn swap_leaves(&mut self, a: u64, b: u64) {
        match self {
            Self::Leaf(id) if *id == a => *id = b,
            Self::Leaf(id) if *id == b => *id = a,
            Self::Leaf(_) => {},
            Self::Cut { children, .. } => children.iter_mut().for_each(|c| c.swap_leaves(a, b)),
        }
    }

    fn divide(&mut self, target: u64, new: u64, axis: Axis) -> bool {
        match self {
            Self::Leaf(id) if *id == target => {
                *self = Self::Cut {
                    id: new,
                    axis,
                    ratio: 0.5,
                    children: Box::new([Self::Leaf(target), Self::Leaf(new)]),
                };
                true
            },
            Self::Leaf(_) => false,
            Self::Cut { children, .. } => children
                .iter_mut()
                .any(|child| child.divide(target, new, axis)),
        }
    }

    fn remove(&mut self, id: u64) {
        if let Self::Cut { children, .. } = self {
            for i in 0..2 {
                if children[i] == Self::Leaf(id) {
                    *self = children[1 - i].clone();
                    return;
                }
                children[i].remove(id);
            }
        }
    }

    // The second child grows when the first child's share decreases. Carry
    // the nearest matching cut down the path, even when it is at its limit.
    fn resize_target(
        &self,
        pane: u64,
        axis: Axis,
        grow: bool,
        inherited: Option<(u64, f32)>,
    ) -> Option<(u64, f32)> {
        match self {
            Self::Leaf(id) if *id == pane => inherited,
            Self::Leaf(_) => None,
            Self::Cut {
                id,
                axis: direction,
                ratio,
                children,
            } => children.iter().enumerate().find_map(|(index, child)| {
                let target = if *direction == axis {
                    let step = if grow == (index == 0) { 0.05 } else { -0.05 };
                    let next = (*ratio + step).clamp(0.2, 0.8);
                    (next != *ratio).then_some((*id, next))
                } else {
                    inherited
                };
                child.resize_target(pane, axis, grow, target)
            }),
        }
    }

    fn adjust(&mut self, cut: Option<u64>, value: f32) {
        if let Self::Cut {
            id,
            ratio,
            children,
            ..
        } = self
        {
            if cut.is_none_or(|n| n == *id) {
                *ratio = value.clamp(0.2, 0.8);
            }
            for child in children.iter_mut() {
                child.adjust(cut, value);
            }
        }
    }

    fn layout(&self, rect: Rect, out: &mut Layout, show: bool) {
        match self {
            Self::Leaf(id) => out.panes.push((*id, rect, show)),
            Self::Cut {
                id,
                axis,
                ratio,
                children,
            } => {
                let mut a = rect;
                let mut b = rect;
                if *axis == Axis::Horizontal {
                    a.w *= *ratio;
                    b.x += a.w;
                    b.w -= a.w;
                } else {
                    a.h *= *ratio;
                    b.y += a.h;
                    b.h -= a.h;
                }
                if show {
                    out.handles.push(Handle {
                        id: *id,
                        axis: *axis,
                        rect: b,
                        ratio: *ratio,
                    });
                }
                children[0].layout(a, out, show);
                children[1].layout(b, out, show);
            },
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
struct Handle {
    id: u64,
    axis: Axis,
    rect: Rect,
    ratio: f32,
}

#[derive(Default, PartialEq)]
struct Layout {
    panes: Vec<(u64, Rect, bool)>,
    handles: Vec<Handle>,
}

#[derive(Clone, Copy)]
pub(super) struct Splits {
    pub groups: Signal<Vec<Tree>>,
    layout: Memo<Layout>,
}

impl Splits {
    pub fn new(
        active: Signal<super::sessions::Pane>,
        saved: Vec<Tree>,
        focus_mode: Signal<bool>,
    ) -> Self {
        let groups = signal(saved);
        let layout = computed(move || {
            let id = active.get().id;
            let mut out = Layout::default();
            groups.with(|trees| {
                for tree in trees {
                    tree.layout(FULL, &mut out, tree.contains(id));
                }
            });
            if focus_mode.get() {
                out.handles.clear();
                out.panes.retain(|(n, _, _)| *n != id);
                for (_, _, shown) in &mut out.panes {
                    *shown = false;
                }
            }
            if out.handles.is_empty() {
                out.panes.push((id, FULL, true));
            }
            out
        });
        Self { groups, layout }
    }

    pub fn visible(self, id: u64) -> bool {
        self.layout
            .with(|l| l.panes.iter().any(|(n, _, shown)| *n == id && *shown))
    }

    pub fn rect(self, id: u64) -> Rect {
        self.layout.with(|l| {
            l.panes
                .iter()
                .find(|(n, _, _)| *n == id)
                .map_or(FULL, |(_, r, _)| *r)
        })
    }

    pub fn pane_at(self, x: f32, y: f32) -> Option<u64> {
        self.layout.with(|layout| {
            layout.panes.iter().find_map(|(id, r, shown)| {
                (*shown && (r.x..r.x + r.w).contains(&x) && (r.y..r.y + r.h).contains(&y))
                    .then_some(*id)
            })
        })
    }

    pub fn swap(self, a: u64, b: u64) -> bool {
        if a == b || !self.visible(a) || !self.visible(b) {
            return false;
        }
        self.groups.update(|groups| {
            if let Some(tree) = groups.iter_mut().find(|t| t.contains(a) && t.contains(b)) {
                tree.swap_leaves(a, b);
            }
        });
        true
    }

    pub fn grouped(self) -> bool {
        self.layout.with(|l| !l.handles.is_empty())
    }

    pub fn divide(self, target: u64, new: u64, axis: Axis) {
        self.groups.update(|groups| {
            if !groups.iter_mut().any(|g| g.divide(target, new, axis)) {
                let mut tree = Tree::Leaf(target);
                tree.divide(target, new, axis);
                groups.push(tree);
            }
        });
    }

    pub fn sibling(self, id: u64) -> Option<u64> {
        self.groups
            .with_untracked(|groups| groups.iter().find_map(|g| g.sibling(id)))
    }

    pub fn remove(self, id: u64) {
        self.groups.update(|groups| {
            for group in groups.iter_mut() {
                group.remove(id);
            }
            groups.retain(|g| matches!(g, Tree::Cut { .. }));
        });
    }

    pub fn reset(self, id: u64, detach: bool) {
        self.groups.update(|groups| {
            if detach {
                groups.retain(|g| !g.contains(id));
            } else if let Some(group) = groups.iter_mut().find(|g| g.contains(id)) {
                group.adjust(None, 0.5);
            }
        });
    }

    pub fn resize_target(self, pane: u64, axis: Axis, grow: bool) -> Option<(u64, f32)> {
        self.groups.with(|groups| {
            groups
                .iter()
                .find_map(|tree| tree.resize_target(pane, axis, grow, None))
        })
    }

    pub fn move_divider(self, id: u64, ratio: f32) {
        self.groups.update(|trees| {
            for tree in trees {
                tree.adjust(Some(id), ratio);
            }
        });
    }

    pub fn handles(
        self,
        frame: Signal<Bounds<Points>>,
        save: impl Fn() + Copy + 'static,
    ) -> impl IntoElement {
        each(
            move || self.layout.with(|l| l.handles.clone()),
            |h| h.id,
            move |item, _| {
                let Handle { axis, id, .. } = item.get_untracked();
                let side = axis == Axis::Horizontal;
                let origin = signal((0.5_f32, 1.0_f32));

                let drag = move |by: &Points| {
                    let (ratio, length) = origin.get_untracked();
                    if length > 0. {
                        let raw = ratio + by.0 / length;
                        let snapped = [1. / 3., 0.5, 2. / 3.]
                            .into_iter()
                            .find(|target| (raw - target).abs() * length <= 6.)
                            .unwrap_or(raw);
                        self.move_divider(id, snapped);
                    }
                };
                view()
                    .absolute()
                    .left(move || Length::from(relative(item.get().rect.x)))
                    .top(move || Length::from(relative(item.get().rect.y)))
                    .w(move || {
                        Length::from(if side {
                            relative(0.)
                        } else {
                            relative(item.get().rect.w)
                        })
                    })
                    .h(move || {
                        Length::from(if side {
                            relative(item.get().rect.h)
                        } else {
                            relative(0.)
                        })
                    })
                    .child(divider(
                        axis,
                        tr("Resize terminal panes", "调整终端分屏"),
                        move || {
                            let h = item.get_untracked();
                            let part = if side { h.rect.w } else { h.rect.h };
                            origin.set((
                                h.ratio,
                                (if side {
                                    frame.get_untracked().size.width.0
                                } else {
                                    frame.get_untracked().size.height.0
                                }) * part
                                    / (1. - h.ratio),
                            ));
                        },
                        drag,
                        save,
                    ))
            },
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keyboard_resize_uses_nearest_matching_cut_even_at_a_limit() {
        use Axis::{Horizontal, Vertical};
        let mut tree = Tree::Leaf(1);
        tree.divide(1, 2, Horizontal);
        tree.divide(2, 3, Horizontal);
        tree.divide(3, 4, Vertical);
        let target = |tree: &Tree, pane, axis, grow| tree.resize_target(pane, axis, grow, None);
        assert_eq!(target(&tree, 4, Horizontal, true), Some((3, 0.45)));
        assert_eq!(target(&tree, 2, Horizontal, true), Some((3, 0.55)));
        assert_eq!(target(&tree, 4, Vertical, false), Some((4, 0.55)));
        assert_eq!(target(&tree, 1, Vertical, true), None);
        assert_eq!(target(&tree, 5, Horizontal, true), None);
        tree.adjust(Some(3), 0.22);
        assert_eq!(target(&tree, 4, Horizontal, true), Some((3, 0.2)));
        tree.adjust(Some(3), 0.2);
        assert_eq!(target(&tree, 4, Horizontal, true), None);
        assert_eq!(target(&tree, 2, Horizontal, false), None);
        assert_eq!(target(&tree, 4, Horizontal, false), Some((3, 0.25)));
    }

    #[test]
    fn removing_nested_panes_preserves_other_splits_and_drag_targets() {
        let mut tree = Tree::Leaf(1);
        assert!(tree.divide(1, 2, Axis::Horizontal));
        assert!(tree.divide(1, 3, Axis::Vertical));
        assert!(tree.divide(2, 4, Axis::Vertical));
        tree.adjust(Some(2), 0.625);
        tree.adjust(Some(4), 0.25);
        tree.remove(2);
        let mut out = Layout::default();
        tree.layout(FULL, &mut out, true);
        assert_eq!(out.handles.len(), 2);
        assert_eq!(
            out.panes[2],
            (
                4,
                Rect {
                    x: 0.625,
                    y: 0.,
                    w: 0.375,
                    h: 1.
                },
                true
            )
        );
        tree.adjust(Some(2), 0.5);
        tree.remove(1);
        tree.remove(4);
        assert_eq!(tree, Tree::Leaf(3));
    }
}
