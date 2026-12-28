//! Physical chest positions are presentation preferences. The station's
//! output ledger owns all goods, including belt delivery credit.
use super::{
    Factory, Grab, Id, Item, Pack, Port, Snapshot, Source,
    layout::limit,
    machine::{STORAGE_SLOTS, Slot},
};
use serde::{Deserialize, Serialize};
use solfall_sim::{CRATE_CAPACITY, Inventory};
use std::collections::BTreeMap;

// Even with one unit in each slot a valid chest can never need more.
// Sparse saved positions never size an allocation or drive an unbounded loop.
const MAX_SLOTS: usize =
    (Item::ALL.len() * CRATE_CAPACITY as usize).div_ceil(STORAGE_SLOTS) * STORAGE_SLOTS;
pub(super) const CHANGED: &str = "Storage changed   ·   Pick up the stack again";

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub(super) struct Chest(BTreeMap<usize, (Item, u32)>);

impl Chest {
    pub(super) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    // Keep manually placed stacks first. Only new goods from belts and
    // quick moves top up partial stacks before using empty slots.
    fn reconcile(&mut self, stock: &Inventory) {
        let mut new = [0; Item::ALL.len()];
        for (item, count) in stock.iter() {
            new[item as usize] = count.min(CRATE_CAPACITY);
        }
        self.0.retain(|&index, (item, count)| {
            if index >= MAX_SLOTS {
                return false;
            }
            let left = &mut new[*item as usize];
            *count = (*count).min(limit(*item)).min(*left);
            *left -= *count;
            *count > 0
        });
        for (item, count) in self.0.values_mut() {
            let left = &mut new[*item as usize];
            let n = (limit(*item) - *count).min(*left);
            *count += n;
            *left -= n;
        }
        let mut empty = 0;
        for &item in Item::ALL {
            let mut left = new[item as usize];
            while left > 0 && empty < MAX_SLOTS {
                if let std::collections::btree_map::Entry::Vacant(place) = self.0.entry(empty) {
                    let n = left.min(limit(item));
                    place.insert((item, n));
                    left -= n;
                }
                empty += 1;
            }
        }
    }

    pub(super) fn pages(&self) -> usize {
        let end = self
            .0
            .last_key_value()
            .map_or(0, |(&i, _)| i.min(MAX_SLOTS - 1) + 1);
        // Expose an empty page of drop targets when every page is full.
        (end + usize::from(self.0.len() == end))
            .min(MAX_SLOTS)
            .div_ceil(STORAGE_SLOTS)
            .max(1)
    }

    pub(super) fn slot(&self, i: usize) -> Option<Slot> {
        self.0.get(&i).map(|&(item, count)| Slot {
            item,
            count,
            fuel: false,
        })
    }

    pub(super) fn room(&self, i: usize, item: Item) -> u32 {
        if i >= MAX_SLOTS {
            return 0;
        }
        match self.0.get(&i) {
            Some(&(other, n)) if item == other => limit(item).saturating_sub(n),
            Some(_) => 0,
            None => limit(item),
        }
    }

    pub(super) fn add(&mut self, i: usize, item: Item, n: u32) {
        self.0.entry(i).or_insert((item, 0)).1 += n;
    }

    pub(super) fn remove(&mut self, i: usize, n: u32) {
        if let Some((_, count)) = self.0.get_mut(&i) {
            *count -= n;
            if *count == 0 {
                self.0.remove(&i);
            }
        }
    }

    fn rearrange(
        &mut self,
        from: usize,
        to: usize,
        g: Grab,
        one: bool,
    ) -> Result<u32, &'static str> {
        let Some(source) = self
            .slot(from)
            .filter(|s| s.item == g.item && s.count >= g.amount)
        else {
            return Err(CHANGED);
        };
        let n = if one { 1 } else { g.amount };
        if from == to {
            return Ok(n);
        }
        if let Some(other) = self.slot(to).filter(|s| s.item != g.item)
            && !one
            && source.count == g.amount
        {
            self.0.insert(from, (other.item, other.count));
            self.0.insert(to, (source.item, source.count));
            return Ok(n);
        }
        let n = self.room(to, g.item).min(n);
        if n == 0 {
            return Err("Choose a free or matching storage slot");
        }
        self.remove(from, n);
        self.add(to, g.item, n);
        Ok(n)
    }

    #[cfg(feature = "dev-mcp")]
    pub(super) fn report(&self) -> Vec<(usize, &'static str, u32)> {
        self.0
            .iter()
            .map(|(&index, &(item, count))| (index, item.name(), count))
            .collect()
    }
}

impl Pack {
    pub(super) fn refresh_machine(&mut self, f: &Factory, id: Option<Id>) {
        self.machine = id.and_then(|id| Snapshot::read(f, id));
        if let Some(id) = id
            && self.storage()
        {
            self.layout
                .chests
                .entry(id)
                .or_default()
                .reconcile(&f.stations[&id].output);
        }
    }

    pub(super) fn chest(&self) -> Option<&Chest> {
        let m = self.machine.as_ref()?;
        if !m.kind.storage() {
            return None;
        }
        self.layout.chests.get(&m.id)
    }

    pub(super) fn in_storage(&self, row: usize) -> u32 {
        let Some(stack) = self.supply(row) else {
            return 0;
        };
        let held = self.grab.filter(|g| {
            g.item == stack.item &&
                matches!(g.source, Source::Output(_, Some(index)) if index == self.stock_index(row))
        });
        stack.count.saturating_sub(held.map_or(0, |g| g.amount))
    }

    pub(super) fn sync_chest(&mut self, f: &Factory, port: Port) -> Result<&mut Chest, String> {
        let s = f
            .stations
            .get(&port.id)
            .filter(|s| s.kind == port.kind && s.kind.storage())
            .ok_or(CHANGED)?;
        let chest = self.layout.chests.entry(port.id).or_default();
        chest.reconcile(&s.output);
        Ok(chest)
    }

    pub(super) fn arrange(&mut self, to: usize, one: bool) {
        let Some(mut g) = self.grab else { return };
        let Source::Output(port, Some(from)) = g.source else {
            return;
        };
        let result = self
            .layout
            .chests
            .get_mut(&port.id)
            .filter(|_| self.machine.as_ref().is_some_and(|m| m.port() == port))
            .ok_or(CHANGED)
            .and_then(|c| c.rearrange(from, to, g, one));
        match result {
            Ok(n) => {
                g.amount -= n;
                self.grab = (g.amount > 0).then_some(g);
            }
            Err(reason) => {
                if reason == CHANGED {
                    self.grab = None;
                }
                self.request = Some(super::StationInput::Message(reason));
            }
        }
    }
}

#[test]
fn malformed_saved_positions_cannot_expand_the_grid_or_create_stock() {
    use Item::{Stone, Wood};
    let mut chest = Chest(BTreeMap::from([
        (0, (Stone, 1)),
        (2, (Wood, u32::MAX)),
        (3, (Wood, 64)),
        (usize::MAX, (Wood, 100)),
    ]));
    let mut stock = Inventory::default();
    stock.add(Wood, 66);
    chest.reconcile(&stock);
    assert_eq!(chest.0, BTreeMap::from([(2, (Wood, 64)), (3, (Wood, 2))]));
    assert_eq!(chest.pages(), 1);
    stock.add(Wood, 70);
    chest.reconcile(&stock);
    assert_eq!(
        chest.0,
        BTreeMap::from([(0, (Wood, 8)), (2, (Wood, 64)), (3, (Wood, 64))])
    );
    chest.reconcile(&Inventory::default());
    assert!(chest.is_empty());
}
