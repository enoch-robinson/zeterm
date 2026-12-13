//! A bounded, versioned description of local geometry, never terminal contents.
use super::{Axis, Tree};
use nsh_core::storage::Storage;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};

const KEY: &str = "localLayoutV1";
const MAX_PANES: usize = 64;
const MAX_BYTES: usize = 16 * 1024;

#[derive(Serialize, Deserialize)]
#[serde(remote = "Axis")]
pub(super) enum Direction {
    Horizontal,
    Vertical,
}

#[derive(Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(in crate::ui) struct Saved {
    pub ids: Vec<u64>,
    pub selected: u64,
    pub groups: Vec<Tree>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub names: BTreeMap<u64, String>,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub pinned: usize,
}

fn is_zero(value: &usize) -> bool {
    *value == 0
}

impl Saved {
    pub fn valid_name(value: &str) -> bool {
        value.chars().count() <= 48
            && !value.chars().any(|c| {
                c.is_control() || matches!(c,'\u{2028}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
            })
    }

    fn plain_single(&self) -> bool {
        self.ids.len() == 1 && self.names.is_empty() && self.pinned == 0
    }
    pub fn load() -> Option<Self> {
        Self::decode(&Storage::get_item(KEY)?)
    }

    fn decode(raw: &str) -> Option<Self> {
        if raw.len() > MAX_BYTES {
            return None;
        }
        let saved: Self = serde_json::from_str(raw).ok()?;
        saved.valid().then_some(saved)
    }

    fn valid(&self) -> bool {
        let mut leaves = self.ids.iter().copied().collect::<HashSet<_>>();
        let mut cuts = HashSet::new();
        (1..=MAX_PANES).contains(&self.ids.len())
            && !self.plain_single()
            && self.pinned <= self.ids.len()
            && self.names.iter().all(|(id, name)| {
                leaves.contains(id)
                    && !name.is_empty()
                    && name.trim() == name
                    && Self::valid_name(name)
            })
            && leaves.len() == self.ids.len()
            && leaves.contains(&self.selected)
            && self.ids.iter().all(|id| (1..=u32::MAX as u64).contains(id))
            && self.groups.iter().all(|tree| {
                matches!(tree, Tree::Cut { .. }) && check(tree, 0, &mut leaves, &mut cuts)
            })
    }

    pub fn store(&self) -> bool {
        if self.ids.is_empty() || self.plain_single() {
            Storage::remove_item(KEY);
            return true;
        }
        if !self.valid() {
            return false;
        }
        serde_json::to_string(self)
            .is_ok_and(|value| value.len() <= MAX_BYTES && Storage::set_item(KEY, value).is_ok())
    }
}

// A divider can outlive the pane that donated its ID. Its identity must
// stay unique among dividers, but it need not still belong to a live leaf.
fn check(tree: &Tree, depth: usize, leaves: &mut HashSet<u64>, cuts: &mut HashSet<u64>) -> bool {
    match tree {
        Tree::Leaf(id) => leaves.remove(id),
        Tree::Cut {
            id,
            ratio,
            children,
            ..
        } => {
            depth < 16
                && (1..=u32::MAX as u64).contains(id)
                && cuts.insert(*id)
                && (0.2..=0.8).contains(ratio)
                && children
                    .iter()
                    .all(|child| check(child, depth + 1, leaves, cuts))
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn removed_divider_donor_and_standalone_tab_round_trip() {
        let mut tree = Tree::Leaf(1);
        tree.divide(1, 2, Axis::Horizontal);
        tree.divide(2, 3, Axis::Vertical);
        tree.remove(2);
        tree.adjust(Some(2), 0.625);
        let layout = Saved {
            ids: vec![1, 3, 4],
            selected: 3,
            groups: vec![tree],
            names: Default::default(),
            pinned: 0,
        };
        let encoded = serde_json::to_string(&layout).unwrap();
        assert_eq!(Saved::decode(&encoded), Some(layout));
    }

    #[test]
    fn malformed_or_ambiguous_layout_never_creates_panes() {
        let valid = r#"{"ids":[1,2],"selected":1,"groups":[{"Cut":{"id":2,"axis":"Horizontal","ratio":0.5,"children":[{"Leaf":1},{"Leaf":2}]}}]}"#;
        assert!(Saved::decode(valid).is_some());
        for raw in [
            valid.replace("[1,2]", "[1,1]"),
            valid.replace("0.5", "1.1"),
            valid.replace("Leaf\":2", "Leaf\":1"),
            valid.replace("Leaf\":2", "Leaf\":9"),
            valid.replace("selected\":1", "selected\":7"),
            valid.replace("Horizontal", "unknown"),
            valid.replace("\"groups\"", "\"command\":\"unexpected\",\"groups\""),
            valid.replace("\"groups\"", "\"pinned\":3,\"groups\""),
            valid.replace("\"groups\"", "\"names\":{\"9\":\"ghost\"},\"groups\""),
            valid.replace("\"groups\"", "\"names\":{\"1\":\"ab\\u202ecd\"},\"groups\""),
            valid.repeat(MAX_BYTES),
            valid[..valid.len() - 1].to_owned(),
        ] {
            assert!(Saved::decode(&raw).is_none());
        }
    }
}
