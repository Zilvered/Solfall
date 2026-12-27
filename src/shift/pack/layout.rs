//! Pack positions reference inventory stacks. They never own stock or its provenance.
use serde::{Deserialize, Serialize};
use solfall_sim::{Inventory, Item, Recipe};
use std::collections::BTreeSet;

pub(in crate::shift) const PAGE_SIZE: usize = 10 * 6;
const ITEMS: usize = Item::ALL.len();
// Allow a spare page for manual placement, but bound indices from a damaged save.
const MAX_SLOTS: usize = (ITEMS.div_ceil(PAGE_SIZE) + 1) * PAGE_SIZE;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(in crate::shift) struct Layout {
    slots: Vec<Option<Item>>,
    locked: BTreeSet<usize>,
    pub(in crate::shift) auto_sort: bool,
    pub(in crate::shift) shortcuts: [Option<Item>; 10],
    pub(in crate::shift) pinned: Option<Recipe>,
}

impl Layout {
    pub(in crate::shift) fn pages(&self) -> usize {
        self.slots.len().div_ceil(PAGE_SIZE).max(1)
    }

    /// A locked slot keeps its reference even when the inventory count is zero.
    pub(in crate::shift) fn item(&self, slot: usize) -> Option<Item> {
        self.slots.get(slot).copied().flatten()
    }

    pub(in crate::shift) fn locked(&self, slot: usize) -> bool {
        self.locked.contains(&slot)
    }

    pub(in crate::shift) fn toggle_lock(&mut self, slot: usize) {
        if self.item(slot).is_some() && !self.locked.remove(&slot) {
            self.locked.insert(slot);
        }
    }

    pub(in crate::shift) fn move_slot(&mut self, from: usize, to: usize) -> bool {
        if from == to
            || to >= MAX_SLOTS
            || self.item(from).is_none()
            || self.locked(from)
            || self.locked(to)
        {
            return false;
        }
        if to >= self.slots.len() {
            self.slots.resize(to + 1, None);
        }
        self.slots.swap(from, to);
        self.trim();
        self.auto_sort = false;
        true
    }

    pub(in crate::shift) fn reconcile(&mut self, bag: &Inventory) {
        let mut pending = [false; ITEMS];
        for (item, _) in bag.iter() {
            pending[item as usize] = true;
        }
        self.arrange(pending, self.auto_sort);
    }

    pub(in crate::shift) fn sort(&mut self) {
        let mut pending = [false; ITEMS];
        for &item in self.slots.iter().flatten() {
            pending[item as usize] = true;
        }
        self.arrange(pending, true);
    }

    fn arrange(&mut self, mut pending: [bool; ITEMS], sort: bool) {
        // For duplicate references prefer the first locked position, then the first
        // occupied one. Leave manual gaps available for newly acquired stacks.
        self.slots.truncate(MAX_SLOTS);
        let mut reserved = [false; ITEMS];
        self.locked.retain(|&index| {
            let Some(&Some(item)) = self.slots.get(index) else {
                return false;
            };
            pending[item as usize] = false;
            !std::mem::replace(&mut reserved[item as usize], true)
        });
        for (index, slot) in self.slots.iter_mut().enumerate() {
            if let Some(item) = *slot
                && !self.locked.contains(&index)
                && (sort || !std::mem::take(&mut pending[item as usize]))
            {
                *slot = None;
            }
        }

        let mut missing = Item::ALL
            .iter()
            .copied()
            .filter(|&item| pending[item as usize]);
        for slot in &mut self.slots {
            if slot.is_none() {
                *slot = missing.next();
            }
        }
        self.slots.extend(missing.map(Some));
        self.trim();
    }

    fn trim(&mut self) {
        while self.slots.last() == Some(&None) {
            self.slots.pop();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Item::{Coal, Pick, Stone, Wood};

    fn stock(items: &[Item]) -> Inventory {
        let mut bag = Inventory::default();
        for &item in items {
            bag.add(item, 1);
        }
        bag
    }

    #[test]
    fn moves_swap_or_leave_gaps_and_only_a_successful_move_disables_auto_sort() {
        let mut bag = stock(&[Stone, Wood, Wood]);
        let mut layout = Layout::default();
        assert!(!layout.auto_sort);
        layout.auto_sort = true;
        layout.shortcuts[0] = Some(Stone);
        layout.reconcile(&bag);
        assert_eq!(layout.slots, [Some(Wood), Some(Stone)]);
        assert!(!layout.move_slot(0, 0));
        assert!(!layout.move_slot(0, usize::MAX));
        assert!(!layout.move_slot(9, 0));
        assert!(layout.auto_sort);
        assert!(layout.move_slot(0, 1));
        assert!(!layout.auto_sort);
        assert_eq!(layout.slots, [Some(Stone), Some(Wood)]);
        assert!(layout.move_slot(1, 59));
        layout.reconcile(&bag);
        assert_eq!(layout.item(59), Some(Wood));
        assert_eq!(layout.item(1), None);
        bag.add(Coal, 2);
        layout.reconcile(&bag);
        assert_eq!(layout.item(1), Some(Coal));
        layout.sort();
        assert_eq!(layout.slots, [Some(Wood), Some(Stone), Some(Coal)]);
        assert!(!layout.auto_sort);
        assert_eq!(layout.shortcuts[0], Some(Stone));
    }

    #[test]
    fn locked_item_keeps_its_place_when_spent_sorted_reloaded_and_replenished() {
        let mut bag = stock(&[Pick, Stone]);
        let mut layout = Layout::default();
        layout.reconcile(&bag);
        assert!(layout.move_slot(1, 13));
        layout.toggle_lock(13);
        assert!(!layout.move_slot(13, 1));
        assert!(!layout.move_slot(0, 13));
        assert!(bag.take(Pick, 1));
        layout.reconcile(&bag);
        layout.sort();
        assert_eq!(layout.item(13), Some(Pick));
        layout.auto_sort = true;
        layout.shortcuts[9] = Some(Pick);
        layout.pinned = Some(Recipe::Pick);
        let mut restored: Layout =
            serde_json::from_slice(&serde_json::to_vec(&layout).unwrap()).unwrap();
        restored.reconcile(&bag);
        assert_eq!(restored, layout);
        bag.add(Wood, 1);
        bag.add(Pick, 4);
        restored.reconcile(&bag);
        assert_eq!(restored.item(0), Some(Wood));
        assert_eq!(restored.item(1), Some(Stone));
        assert_eq!(restored.item(13), Some(Pick));
        assert_eq!(restored.slots.iter().flatten().count(), 3);
        restored.toggle_lock(13);
        restored.reconcile(&bag);
        assert_eq!(restored.item(2), Some(Pick));
        assert!(!restored.locked(13));
    }

    #[test]
    fn malformed_positions_prefer_the_first_lock_and_never_create_stock() {
        let bag = stock(&[Wood, Coal]);
        let mut layout: Layout = serde_json::from_value(serde_json::json!({
            "slots": ["Wood", "Stone", null, "Wood", "Wood"],
            "locked": [2, 3, 4, usize::MAX],
        }))
        .unwrap();
        layout.slots.resize(MAX_SLOTS + 1, None);
        layout.slots[MAX_SLOTS] = Some(Pick);
        layout.locked.insert(MAX_SLOTS);
        layout.reconcile(&bag);
        assert_eq!(layout.slots, [Some(Coal), None, None, Some(Wood)]);
        assert_eq!(layout.locked, BTreeSet::from([3]));
        assert_eq!(bag, stock(&[Wood, Coal]));
    }

    #[test]
    fn overflow_stays_accessible_and_trims_only_unused_trailing_pages() {
        let bag = stock(Item::ALL);
        let mut layout = Layout::default();
        assert_eq!(layout.pages(), 1);
        layout.reconcile(&bag);
        let end = MAX_SLOTS - 1;
        assert!(layout.move_slot(0, end));
        layout.toggle_lock(end);
        layout.sort();
        layout.reconcile(&bag);
        assert_eq!(layout.pages(), MAX_SLOTS / PAGE_SIZE);
        assert_eq!(layout.item(end), Some(Item::ALL[0]));
        assert_eq!(layout.slots.iter().flatten().count(), Item::ALL.len());
        layout.toggle_lock(end);
        assert!(layout.move_slot(end, Item::ALL.len() - 1));
        assert_eq!(layout.pages(), Item::ALL.len().div_ceil(PAGE_SIZE));
    }
}
