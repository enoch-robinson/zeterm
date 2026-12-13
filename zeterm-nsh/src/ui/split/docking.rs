//! Reuse the removed divider's identity: pane ids can already belong to live cuts.
use super::Tree;
use crate::ui::controls::tr;
use nsh_core::geometry::Axis;

#[derive(Clone, Copy, PartialEq)]
pub(in crate::ui) enum Zone {
    Center,
    Left,
    Right,
    Top,
    Bottom,
}

impl Zone {
    pub(in crate::ui) fn at(x: f32, y: f32) -> Self {
        let (zone, distance) = [
            (Self::Left, x),
            (Self::Right, 1. - x),
            (Self::Top, y),
            (Self::Bottom, 1. - y),
        ]
        .into_iter()
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .unwrap();
        if distance < 0.2 { zone } else { Self::Center }
    }

    pub(in crate::ui) fn preview(self) -> (f32, f32, f32, f32, &'static str) {
        match self {
            Self::Center => (0., 0., 1., 1., tr("Swap panes", "交换窗格")),
            Self::Left => (0., 0., 0.5, 1., tr("Move left", "移至左侧")),
            Self::Right => (0.5, 0., 0.5, 1., tr("Move right", "移至右侧")),
            Self::Top => (0., 0., 1., 0.5, tr("Move above", "移至上方")),
            Self::Bottom => (0., 0.5, 1., 0.5, tr("Move below", "移至下方")),
        }
    }
}

impl Tree {
    fn parent_cut(&self, pane: u64) -> Option<u64> {
        match self {
            Self::Leaf(_) => None,
            Self::Cut { id, children, .. } if children.contains(&Self::Leaf(pane)) => Some(*id),
            Self::Cut { children, .. } => children.iter().find_map(|child| child.parent_cut(pane)),
        }
    }

    fn leaf_mut(&mut self, pane: u64, depth: usize) -> Option<&mut Self> {
        if depth >= 16 {
            return None;
        }
        match self {
            Self::Leaf(id) if *id == pane => Some(self),
            Self::Leaf(_) => None,
            Self::Cut { children, .. } => children
                .iter_mut()
                .find_map(|child| child.leaf_mut(pane, depth + 1)),
        }
    }

    fn redock(&self, source: u64, target: u64, zone: Zone) -> Option<Self> {
        if source == target || zone == Zone::Center {
            return None;
        }
        let id = self.parent_cut(source)?;
        let mut next = self.clone();
        next.remove(source);
        let leaf = next.leaf_mut(target, 0)?;
        let axis = if matches!(zone, Zone::Left | Zone::Right) {
            Axis::Horizontal
        } else {
            Axis::Vertical
        };
        let mut children = [Self::Leaf(source), Self::Leaf(target)];
        if matches!(zone, Zone::Right | Zone::Bottom) {
            children.swap(0, 1);
        }
        *leaf = Self::Cut {
            id,
            axis,
            ratio: 0.5,
            children: Box::new(children),
        };
        Some(next)
    }
}

impl super::Splits {
    pub(in crate::ui) fn redock(self, source: u64, target: u64, zone: Zone) -> bool {
        if !self.visible(source) || !self.visible(target) {
            return false;
        }
        let next = self.groups.with_untracked(|trees| {
            trees
                .iter()
                .enumerate()
                .find_map(|(i, tree)| tree.redock(source, target, zone).map(|next| (i, next)))
        });
        if let Some((index, tree)) = next {
            self.groups.update(|trees| trees[index] = tree);
            true
        } else {
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn moving_a_pane_reuses_its_parent_not_its_own_id() {
        let mut tree = Tree::Leaf(1);
        tree.divide(1, 2, Axis::Horizontal);
        tree.divide(2, 3, Axis::Vertical);
        let moved = tree.redock(2, 1, Zone::Top).unwrap();
        assert_eq!(moved.parent_cut(2), Some(3));
        assert_eq!(moved.parent_cut(3), Some(2));
        let Tree::Cut { children, .. } = moved else {
            panic!("lost root")
        };
        assert_eq!(children[1], Tree::Leaf(3));
        let Tree::Cut { children, axis, .. } = &children[0] else {
            panic!("missing split")
        };
        assert_eq!(*axis, Axis::Vertical);
        assert_eq!(**children, [Tree::Leaf(2), Tree::Leaf(1)]);
        assert!(tree.redock(2, 4, Zone::Left).is_none());
    }
}
