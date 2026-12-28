use super::*;
use Proof::*;
#[derive(Clone, Copy, Eq, PartialEq, Debug, Serialize, Deserialize)]
pub(super) enum Proof {
    Pair(u64),
    Mined,
    Receipt(u64),
    Conveyed,
}
#[derive(Default, Clone, Eq, PartialEq, Debug, Serialize, Deserialize)]
struct Stack {
    count: u32,
    marks: VecDeque<Proof>,
}

#[derive(Default, Clone, Eq, PartialEq, Debug, Serialize, Deserialize)]
pub struct Inventory(BTreeMap<Item, Stack>);
impl Inventory {
    pub fn iter(&self) -> impl Iterator<Item = (Item, u32)> + '_ {
        self.0.iter().map(|(key, v)| (*key, v.count))
    }
    pub fn get(&self, item: Item) -> u32 {
        self.0.get(&item).map_or(0, |v| v.count)
    }
    /// Finished copper from the crusher trial, even after a recipe change.
    pub fn has_trial_ingot(&self) -> bool {
        matches!(self.mark(Item::Copper), Some(Pair(_)))
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    pub fn add(&mut self, item: Item, n: u32) {
        self.put(item, n, None)
    }
    pub(super) fn put(&mut self, item: Item, n: u32, proof: Option<Proof>) {
        if n == 0 {
            return;
        }
        let v = self.0.entry(item).or_default();
        v.count = n.checked_add(v.count).expect("inventory overflow");
        if let Some(p) = proof {
            v.marks.resize(v.marks.len() + n as usize, p)
        }
    }
    pub fn take(&mut self, item: Item, n: u32) -> bool {
        if n == 0 {
            return true;
        }
        let Some(v) = self.0.get_mut(&item) else {
            return false;
        };
        match v.count.checked_sub(n) {
            None => return false,
            Some(0) => {
                self.0.remove(&item);
            }
            Some(left) => {
                v.count = left;
                v.marks.drain(..v.marks.len().min(n as usize));
            }
        }
        true
    }
    /// Move a carried stack without spending its trial proof or marking it
    /// collected a second time. Used for physical drops and recovery.
    pub fn move_stack(&mut self, to: &mut Self, item: Item, n: u32) -> bool {
        if n == 0 || n > self.get(item) || to.get(item).checked_add(n).is_none() {
            return false;
        }
        self.transfer(to, item, n);
        true
    }

    pub fn valid_drop(&self) -> bool {
        self.valid() && self.0.len() == 1 && self.proofs().all(|(i, _)| i == Item::CrushedCopper)
    }

    pub(super) fn transfer(&mut self, to: &mut Self, item: Item, n: u32) {
        assert!(n != 0 && self.get(item) >= n);
        to.add(item, n);
        if item == Item::CrushedCopper {
            let dest = &mut to.0.get_mut(&item).unwrap().marks;
            dest.extend(self.0[&item].marks.iter().copied().take(n as usize));
        }
        self.take(item, n);
    }
    /// Split off a product stack before applying the player's collection rules.
    pub(super) fn split_to(&mut self, to: &mut Self, item: Item, n: u32) {
        let stack = &self.0[&item];
        assert!(n > 0 && n <= stack.count);
        to.add(item, n);
        to.0.get_mut(&item)
            .unwrap()
            .marks
            .extend(stack.marks.iter().copied().take(n as usize));
        self.take(item, n);
    }
    pub(super) fn drain_to(&mut self, to: &mut Self, progress: &mut Progress) {
        for (i, v) in std::mem::take(self).0 {
            to.add(i, v.count);
            if progress.copper_trial {
                continue;
            }
            for p in v.marks {
                let Pair(serial) = p else { continue };
                match i {
                    Item::CrushedCopper => to.0.get_mut(&i).unwrap().marks.push_back(p),
                    Item::Copper if !progress.halves.insert(serial) => {
                        progress.halves.clear();
                        progress.copper_trial = true;
                        break;
                    }
                    _ => {}
                }
            }
        }
    }
    pub(super) fn mark(&self, item: Item) -> Option<Proof> {
        self.0.get(&item)?.marks.front().copied()
    }
    pub(super) fn marked(&self, item: Item) -> usize {
        self.0.get(&item).map_or(0, |v| v.marks.len())
    }
    pub(super) fn proofs(&self) -> impl Iterator<Item = (Item, Proof)> + '_ {
        self.0
            .iter()
            .flat_map(|(&i, v)| std::iter::repeat(i).zip(v.marks.iter().copied()))
    }
    pub(super) fn valid(&self) -> bool {
        use Item::*;
        self.0
            .values()
            .all(|v| v.count != 0 && v.marks.len() <= v.count as usize)
            && self.proofs().all(|pair| {
                matches!(
                    pair,
                    (Copper | CrushedCopper, Pair(_))
                        | (RawIron | RawCopper, Mined)
                        | (Coil, Receipt(_))
                        | (SteelPlate | CopperWire, Conveyed)
                )
            })
    }
    pub fn has(&self, bill: Bill, batches: u32) -> bool {
        self.check(bill, batches).is_ok()
    }
    pub(super) fn check(&self, bill: Bill, batches: u32) -> Result<(), String> {
        if batches == 0 {
            return Err("Choose at least one batch".into());
        }
        for &(i, units) in bill {
            let n = batches.checked_mul(units).ok_or("Batch too large")?;
            self.require(i, n)?;
        }
        Ok(())
    }
    pub(super) fn require(&self, i: Item, n: u32) -> Result<(), String> {
        let deficit = n.saturating_sub(self.get(i));
        if deficit == 0 {
            Ok(())
        } else {
            Err(format!("Need {deficit} more {}", i.name()))
        }
    }
    pub(super) fn pay(&mut self, bill: Bill, batches: u32) {
        debug_assert!(self.has(bill, batches));
        for &(i, cost) in bill {
            assert!(self.take(i, batches * cost))
        }
    }
    pub(super) fn refund(&mut self, bill: Bill) {
        for &(i, count) in bill {
            self.add(i, count)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Item::{Copper, CrushedCopper};

    #[test]
    fn only_a_matching_pair_completes_the_receipt_even_after_the_first_is_spent() {
        let mut progress = Progress::default();
        let mut bag = Inventory::default();
        let mut tray = Inventory::default();
        tray.add(Copper, 8);
        tray.drain_to(&mut bag, &mut progress);
        assert_eq!(progress.paired_ingots(), 0);
        for id in [7, 9] {
            tray.put(Copper, 1, Some(Pair(id)));
            tray.drain_to(&mut bag, &mut progress);
            assert_eq!(progress.paired_ingots(), 1);
        }
        assert!(bag.take(Copper, 10));
        let mut pile = Inventory::default();
        pile.put(CrushedCopper, 1, Some(Pair(11)));
        assert!(!progress.other_half(&pile, CrushedCopper));
        pile.put(CrushedCopper, 1, Some(Pair(9)));
        assert!(progress.other_half(&pile, CrushedCopper));
        assert!(!progress.other_half(&pile, Copper));
        tray.put(Copper, 1, Some(Pair(7)));
        assert!(progress.other_half(&tray, Copper));
        tray.drain_to(&mut bag, &mut progress);
        assert_eq!(progress.paired_ingots(), 2);
        assert!(!progress.other_half(&pile, CrushedCopper));
    }
}
