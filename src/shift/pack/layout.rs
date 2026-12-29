//! Physical stack positions over the factory's single inventory ledger. A gesture
//! only moves allocations. Production and transfers still spend real stock.
use crate::shift::build_menu::Blueprint;
use serde::{Deserialize, Serialize};
use solfall_sim::{Inventory, Item, Recipe};
use std::collections::{BTreeMap, BTreeSet};

pub(in crate::shift) const PAGE_SIZE: usize = 50;
// Never let a corrupt or modded save allocate billions of slots. Unallocated
// goods stay in the ledger and become available as space opens up.
pub(in crate::shift) const BAR: usize = 200 * PAGE_SIZE;
pub(in crate::shift) const OFF: usize = BAR + 10;

pub(in crate::shift) fn durability(item: Item) -> u32 {
    item.durability()
}

pub(in crate::shift) fn limit(item: Item) -> u32 {
    if durability(item) > 0 || item == Item::Hammer {
        1
    } else {
        64
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(in crate::shift) struct Layout {
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub(super) chests: BTreeMap<solfall_sim::Id, super::chest::Chest>,
    // Keep the original slot and shortcut keys readable on older worlds.
    slots: Vec<Option<Item>>,
    locked: BTreeSet<usize>,
    pub(in crate::shift) auto_sort: bool,
    pub(in crate::shift) shortcuts: [Option<Item>; 10],
    pub(in crate::shift) builds: [Option<Blueprint>; 10],
    offhand: Option<Item>,
    pub(in crate::shift) selected: usize,
    pub(in crate::shift) pinned: Option<Recipe>,
    pub(super) favorites: BTreeSet<Item>,
    pub(super) manual_refill: bool,
    counts: BTreeMap<usize, u32>,
    wear: BTreeMap<usize, u32>,
}

impl Layout {
    pub(in crate::shift) fn pages(&self) -> usize {
        self.slots.len().div_ceil(PAGE_SIZE).max(1)
    }

    pub(in crate::shift) fn hand(&self) -> usize {
        BAR + self.selected
    }

    pub(in crate::shift) fn held(&self) -> Option<Item> {
        self.stock(self.hand())
    }

    pub(in crate::shift) fn item(&self, slot: usize) -> Option<Item> {
        match slot {
            OFF => self.offhand,
            BAR..OFF => self.shortcuts[slot - BAR],
            _ => self.slots.get(slot).copied().flatten(),
        }
    }

    pub(in crate::shift) fn stock(&self, slot: usize) -> Option<Item> {
        self.item(slot).filter(|_| self.count(slot) > 0)
    }

    pub(in crate::shift) fn count(&self, slot: usize) -> u32 {
        self.counts.get(&slot).copied().unwrap_or_default()
    }

    pub(in crate::shift) fn wear(&self, slot: usize) -> u32 {
        self.wear.get(&slot).copied().unwrap_or_default()
    }

    pub(in crate::shift) fn damage(&mut self, slot: usize, value: u32) {
        if value == 0 {
            self.wear.remove(&slot);
        } else {
            self.wear.insert(slot, value);
        }
    }

    pub(in crate::shift) fn scale_wear(&mut self, factor: u32) {
        for wear in self.wear.values_mut() {
            *wear = wear.saturating_mul(factor);
        }
    }

    pub(in crate::shift) fn locked(&self, slot: usize) -> bool {
        self.locked.contains(&slot) || self.reserved(slot)
    }

    pub(in crate::shift) fn locked_count(&self, item: Item) -> u32 {
        self.locked
            .iter()
            .copied()
            .filter(|&slot| self.item(slot) == Some(item))
            .map(|slot| self.count(slot))
            .sum()
    }

    pub(super) fn reserved(&self, slot: usize) -> bool {
        (BAR..OFF).contains(&slot) && self.builds[slot - BAR].is_some()
    }

    pub(in crate::shift) fn blueprint(&self, index: usize) -> Option<Blueprint> {
        self.builds.get(index).copied().flatten()
    }

    pub(in crate::shift) fn clear_build(&mut self, slot: usize) -> bool {
        self.reserved(slot)
            && !self.locked.contains(&slot)
            && self.builds[slot - BAR].take().is_some()
    }

    // Only a deliberate drop or number swap may displace a construction
    // shortcut. Sorting, restocking and quick moves still skip it.
    pub(super) fn assign(&mut self, from: usize, to: usize) -> bool {
        if self.stock(from).is_some() && !self.locked(from) {
            self.clear_build(to);
        }
        self.move_slot(from, to)
    }

    pub(super) fn room(&self, slot: usize, item: Item) -> u32 {
        if slot > OFF || self.locked.contains(&slot) || self.item(slot).is_some_and(|i| i != item) {
            return 0;
        }
        limit(item).saturating_sub(self.count(slot))
    }

    // Plan every destination before debiting the station. An explicit drop
    // can replace a build binding, a quick transfer leaves bindings alone.
    pub(super) fn delivery(
        &self,
        item: Item,
        count: u32,
        destination: Option<usize>,
    ) -> Result<Vec<(usize, u32)>, String> {
        if count == 0 || count > limit(item) {
            return Err("Choose one stack".into());
        }
        if let Some(slot) = destination {
            if self.room(slot, item) < count {
                return Err("Choose a free or matching slot".into());
            }
            return Ok(vec![(slot, count)]);
        }
        self.distribute(item, count, self.free_slots())
    }

    fn free_slots(&self) -> impl Iterator<Item = usize> {
        (0..OFF).filter(|&i| self.item(i).is_none() && !self.reserved(i))
    }

    fn distribute(
        &self,
        item: Item,
        count: u32,
        empty: impl Iterator<Item = usize>,
    ) -> Result<Vec<(usize, u32)>, String> {
        let mut left = count;
        let mut plan = Vec::new();
        let matching = self
            .counts
            .keys()
            .copied()
            .filter(|&i| self.item(i) == Some(item));
        for slot in matching.chain(empty) {
            let n = self.room(slot, item).min(left);
            if n > 0 {
                plan.push((slot, n));
                left -= n;
                if left == 0 {
                    return Ok(plan);
                }
            }
        }
        Err("Free a slot in your pack".into())
    }

    // Share one stream of free slots across all the hearth's returned stacks.
    // Plan first so even a full pack can't cause a partial return.
    pub(super) fn return_hearth(&mut self, station: &solfall_sim::Station) -> Result<(), String> {
        let mut totals = BTreeMap::new();
        for (item, count) in station.input.iter().chain(station.output.iter()) {
            *totals.entry(item).or_insert(0) += count;
        }
        let mut plans = Vec::new();
        {
            let mut empty = self.free_slots();
            for (item, count) in totals {
                plans.push((item, self.distribute(item, count, &mut empty)?));
            }
        }
        for (item, plan) in plans {
            for (slot, n) in plan {
                self.put(slot, Some(item), self.count(slot) + n, 0);
            }
        }
        if self.auto_sort {
            self.sort();
        }
        Ok(())
    }

    pub(super) fn receive(&mut self, item: Item, plan: &[(usize, u32)], explicit: bool) {
        for &(slot, n) in plan {
            self.clear_build(slot);
            self.put(slot, Some(item), self.count(slot) + n, 0);
        }
        if explicit {
            self.auto_sort = false;
        } else if self.auto_sort {
            self.sort();
        }
    }

    /// A construction shortcut is a reservation, never an item in the ledger.
    /// Move the existing stack intact or reject the whole operation.
    pub(in crate::shift) fn bind(
        &mut self,
        index: usize,
        build: Option<Blueprint>,
    ) -> Result<(), &'static str> {
        let slot = BAR + index;
        if self.locked.contains(&slot) {
            return Err("Unlock this stack in the pack first");
        }
        if build.is_some() && self.item(slot).is_some() {
            let free = (0..BAR)
                .find(|&n| self.item(n).is_none())
                .ok_or("Free a pack slot first")?;
            if !self.move_slot(slot, free) {
                return Err("Cannot move the stack into the pack");
            }
        }
        self.builds[index] = build;
        Ok(())
    }

    pub(in crate::shift) fn toggle_lock(&mut self, slot: usize) {
        if self.item(slot).is_some() && !self.locked.remove(&slot) {
            self.locked.insert(slot);
        }
    }

    fn put(&mut self, slot: usize, item: Option<Item>, count: u32, wear: u32) {
        let item = if count == 0 && !self.locked(slot) {
            None
        } else {
            item
        };
        match slot {
            OFF => self.offhand = item,
            BAR..OFF => self.shortcuts[slot - BAR] = item,
            _ => {
                if slot >= self.slots.len() {
                    self.slots.resize(slot + 1, None);
                }
                self.slots[slot] = item;
            }
        }
        if count == 0 {
            self.counts.remove(&slot);
        } else {
            self.counts.insert(slot, count);
        }
        self.damage(slot, if count == 0 { 0 } else { wear });
    }

    pub(in crate::shift) fn remove(&mut self, slot: usize, amount: u32) {
        self.put(
            slot,
            self.item(slot),
            self.count(slot).saturating_sub(amount),
            self.wear(slot),
        );
        self.trim();
    }

    pub(in crate::shift) fn move_slot(&mut self, from: usize, to: usize) -> bool {
        if from == to || from > OFF || to > OFF || self.locked(from) || self.locked(to) {
            return false;
        }
        let a = (self.item(from), self.count(from), self.wear(from));
        let b = (self.item(to), self.count(to), self.wear(to));
        if a.0.is_none() && b.0.is_none() {
            return false;
        }
        self.put(to, a.0, a.1, a.2);
        self.put(from, b.0, b.1, b.2);
        self.trim();
        self.auto_sort = false;
        true
    }

    pub(super) fn pour(&mut self, from: usize, to: usize, amount: u32) -> u32 {
        let Some(item) = self.stock(from) else {
            return 0;
        };
        if from == to
            || to > OFF
            || self.locked(from)
            || self.locked(to)
            || self.item(to).is_some_and(|i| i != item)
        {
            return 0;
        }
        let n = amount
            .min(self.count(from))
            .min(limit(item) - self.count(to));
        if n > 0 {
            self.put(to, Some(item), self.count(to) + n, self.wear(from));
            self.remove(from, n);
            self.auto_sort = false;
        }
        n
    }

    pub(in crate::shift) fn find(&self, item: Item) -> Option<usize> {
        self.counts
            .keys()
            .copied()
            .find(|&i| self.item(i) == Some(item))
    }

    pub(in crate::shift) fn equip(&mut self, item: Item) {
        if let Some(index) = (BAR..OFF).find(|&n| self.stock(n) == Some(item)) {
            self.selected = index - BAR;
        } else if let Some(src) = self
            .counts
            .keys()
            .copied()
            .find(|&i| self.item(i) == Some(item) && !self.locked(i))
            && let Some(dest) = (BAR..OFF).find(|&i| self.item(i).is_none() && !self.locked(i))
            && self.move_slot(src, dest)
        {
            self.selected = dest - BAR;
        }
    }

    pub(in crate::shift) fn restore_tool(&mut self, item: Item, wear: u32) -> bool {
        if let Some(free) = (0..BAR).find(|&i| self.item(i).is_none()) {
            self.put(free, Some(item), 1, wear);
            true
        } else {
            false
        }
    }

    pub(in crate::shift) fn replace(&mut self, slot: usize, item: Item) {
        if self.manual_refill || self.count(slot) > 0 || self.reserved(slot) {
            return;
        }
        if let Some(from) =
            (0..self.slots.len()).find(|&i| !self.locked(i) && self.stock(i) == Some(item))
        {
            self.put(slot, Some(item), self.count(from), self.wear(from));
            self.remove(from, self.count(from));
        }
    }

    pub(in crate::shift) fn migrate_references(&mut self) {
        // Old worlds stored a single reference per material. Duplicate
        // reservations were invalid then, but legal with split stacks.
        let mut reserved = BTreeSet::new();
        self.locked = std::mem::take(&mut self.locked)
            .into_iter()
            .filter(|&i| self.item(i).is_some_and(|k| reserved.insert(k)))
            .collect();
    }

    pub(in crate::shift) fn reconcile(&mut self, bag: &Inventory) {
        self.slots.truncate(BAR);
        self.selected = self.selected.min(9);
        // If a save contains conflicting reservations, real stock wins.
        for (item, build) in self.shortcuts.iter().zip(&mut self.builds) {
            if item.is_some() {
                *build = None;
            }
        }
        self.counts.retain(|&i, _| i <= OFF);
        self.wear.retain(|&i, _| i <= OFF);
        let mut pending = [0; Item::ALL.len()];
        for (item, n) in bag.iter() {
            pending[item as usize] = n;
        }
        self.locked = std::mem::take(&mut self.locked)
            .into_iter()
            .filter(|&i| i <= OFF && self.item(i).is_some())
            .collect();
        let legacy = self.counts.is_empty();
        // Preserve the equipped and reserved stacks first. Before counted
        // stacks existed, each shortcut was just a reference into the pack.
        for slot in (BAR..=OFF)
            .chain(self.locked.iter().copied().filter(|&i| i < BAR))
            .chain((0..self.slots.len()).filter(|&i| !self.locked(i)))
            .collect::<Vec<_>>()
        {
            let Some(item) = self.item(slot) else {
                self.counts.remove(&slot);
                self.wear.remove(&slot);
                continue;
            };
            let left = &mut pending[item as usize];
            // An empty lock is a reservation for new stock. Taking from an
            // existing stack here would move a worn spare and reset its wear.
            let available = if legacy {
                limit(item)
            } else {
                self.count(slot)
            };
            let n = available.min(limit(item)).min(*left);
            *left -= n;
            let wear = self.wear(slot).min(durability(item).saturating_sub(1));
            self.put(slot, Some(item), n, wear);
        }
        self.counts.retain(|&i, _| i >= BAR || i < self.slots.len());
        self.wear.retain(|i, _| self.counts.contains_key(i));
        let mut added = false;
        let mut free = 0;
        for &item in Item::ALL {
            let mut left = pending[item as usize];
            if left == 0 {
                continue;
            }
            added = true;
            for i in (BAR..=OFF).chain(0..self.slots.len()) {
                if self.item(i) == Some(item) && self.count(i) < limit(item) {
                    let n = left.min(limit(item) - self.count(i));
                    self.put(i, Some(item), self.count(i) + n, self.wear(i));
                    left -= n;
                    if left == 0 {
                        break;
                    }
                }
            }
            while left > 0 && free < BAR {
                if self.item(free).is_none() {
                    let n = left.min(limit(item));
                    self.put(free, Some(item), n, 0);
                    left -= n;
                }
                free += 1;
            }
        }
        self.trim();
        if added && self.auto_sort {
            self.sort();
        }
    }

    pub(in crate::shift) fn sort(&mut self) {
        let mut stacks = Vec::new();
        for i in 0..self.slots.len() {
            if !self.locked(i)
                && let Some(item) = self.stock(i)
            {
                stacks.push((item, self.count(i), self.wear(i)));
                self.put(i, None, 0, 0);
            }
        }
        stacks.sort_by_key(|s| s.0);
        let mut dest = 0;
        for (item, mut n, wear) in stacks {
            while n > 0 {
                while self.locked(dest)
                    || self
                        .item(dest)
                        .is_some_and(|a| a != item || self.count(dest) == limit(item))
                {
                    dest += 1;
                }
                let take = n.min(limit(item) - self.count(dest));
                self.put(dest, Some(item), self.count(dest) + take, wear);
                n -= take;
            }
        }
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
        layout.reconcile(&bag);
        assert_eq!(layout.slots, [Some(Wood), Some(Stone)]);
        assert!(!layout.move_slot(0, 0));
        assert!(!layout.move_slot(0, usize::MAX));
        assert!(!layout.move_slot(9, 8));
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
        assert_eq!(layout.shortcuts[0], None);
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
        assert_eq!(restored.slots.iter().flatten().count(), 6);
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
        layout.slots.resize(BAR + 1, None);
        layout.slots[BAR] = Some(Pick);
        layout.locked.insert(OFF + 1);
        layout.migrate_references();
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
        let end = BAR - 1;
        assert!(layout.move_slot(0, end));
        layout.toggle_lock(end);
        layout.sort();
        layout.reconcile(&bag);
        assert_eq!(layout.pages(), BAR / PAGE_SIZE);
        assert_eq!(layout.item(end), Some(Item::ALL[0]));
        assert_eq!(layout.slots.iter().flatten().count(), Item::ALL.len());
        layout.toggle_lock(end);
        assert!(layout.move_slot(end, Item::ALL.len() - 1));
        assert_eq!(layout.pages(), Item::ALL.len().div_ceil(PAGE_SIZE));
    }

    #[test]
    fn empty_reserved_stacks_survive_sort_and_reload_without_minting_stock() {
        let mut bag = Inventory::default();
        bag.add(Wood, 95);
        let mut l = Layout::default();
        l.reconcile(&bag);
        assert_eq!((l.count(0), l.count(1)), (64, 31));
        l.toggle_lock(0);
        l.toggle_lock(1);
        bag.take(Wood, 95);
        l.reconcile(&bag);
        l.sort();
        let mut l: Layout = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
        l.reconcile(&bag);
        assert!(l.locked(0) && l.locked(1));
        assert_eq!(l.count(0) + l.count(1), 0);
        bag.add(Wood, 73);
        l.reconcile(&bag);
        assert_eq!((l.count(0), l.count(1)), (64, 9));
    }

    #[test]
    fn equip_skips_a_locked_tool_without_transferring_its_wear() {
        let mut l = Layout::default();
        l.reconcile(&stock(&[Pick, Pick]));
        l.damage(0, 85);
        l.toggle_lock(0);
        l.damage(1, 7);
        l.equip(Pick);
        assert_eq!(l.held(), Some(Pick));
        assert_eq!(l.wear(l.hand()), 7);
        assert!(l.locked(0));
        assert_eq!(l.stock(0), Some(Pick));
        assert_eq!(l.wear(0), 85);
        assert_eq!(l.stock(1), None);
    }

    #[test]
    fn empty_locked_hand_does_not_reset_a_worn_spare_or_recovered_pick() {
        let mut bag = stock(&[Pick, Pick]);
        let mut l = Layout::default();
        l.reconcile(&bag);
        l.equip(Pick);
        l.toggle_lock(BAR);
        l.manual_refill = true;
        let spare = (0..BAR).find(|&i| l.stock(i) == Some(Pick)).unwrap();
        l.damage(spare, 59);
        l.remove(BAR, 1);
        assert!(bag.take(Pick, 1));
        l.replace(BAR, Pick);
        l.reconcile(&bag);
        assert_eq!(l.held(), None);
        assert_eq!(l.wear(spare), 59);
        assert!(l.restore_tool(Pick, 31));
        bag.add(Pick, 1);
        l.reconcile(&bag);
        assert_eq!(l.held(), None);
        assert_eq!(l.wear(spare), 59);
        assert!((0..BAR).any(|i| l.stock(i) == Some(Pick) && l.wear(i) == 31));
    }

    #[test]
    fn worn_tools_keep_identity_across_sort_swaps_and_optional_replacement() {
        let mut bag = stock(&[Pick, Pick, Stone]);
        let mut l = Layout::default();
        l.reconcile(&bag);
        l.equip(Pick);
        l.damage(BAR, 37);
        l.equip(Pick);
        assert_eq!(l.stock(BAR + 1), None);
        assert!(l.move_slot(BAR, OFF));
        l.sort();
        let spare = l.find(Pick).unwrap();
        assert_eq!(l.wear(OFF), 37);
        assert_eq!(l.wear(spare), 0);
        l.move_slot(OFF, BAR);
        l.remove(BAR, 1);
        bag.take(Pick, 1);
        l.manual_refill = true;
        l.replace(BAR, Pick);
        assert_eq!(l.held(), None);
        l.manual_refill = false;
        l.replace(BAR, Pick);
        l.reconcile(&bag);
        assert_eq!(l.held(), Some(Pick));
        assert_eq!(l.wear(BAR), 0);
        assert_eq!(l.count(spare), 0);
    }

    #[test]
    fn repeated_pours_sorts_and_swaps_conserve_each_material() {
        let mut bag = Inventory::default();
        for (i, n) in [(Wood, 182), (Stone, 110), (Coal, 18), (Pick, 2)] {
            bag.add(i, n);
        }
        let mut l = Layout::default();
        l.reconcile(&bag);
        for n in 0..280 {
            let position = |i: usize| if i % 11 < 3 { BAR + i % 11 } else { i % 15 };
            let a = position(n);
            let b = position(n * 13 + 7);
            if n % 4 == 0 {
                l.move_slot(a, b);
            } else {
                l.pour(a, b, (n % 35) as u32 + 1);
            }
            if n % 19 == 0 {
                l.sort();
            }
            if n % 27 == 0 {
                l.toggle_lock(b);
            }
            for (item, expected) in bag.iter() {
                let count: u32 = l
                    .counts
                    .keys()
                    .copied()
                    .filter(|&i| l.stock(i) == Some(item))
                    .map(|i| l.count(i))
                    .sum();
                assert_eq!(count, expected);
            }
            let before = l.clone();
            l.reconcile(&bag);
            assert_eq!(l, before);
        }
    }
}
