use crate::{Bill, Item};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, VecDeque};

/// Only proofs need identity. Keep ordinary goods as counts, including on long-running lines.
/// A marked unit is part of its stack, never a second spendable copy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(super) enum Proof {
    Pair(u64),
    Mined,
    Receipt(u64),
    Conveyed,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
struct Stack {
    count: u32,
    marks: VecDeque<Proof>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Inventory(BTreeMap<Item, Stack>);

impl Inventory {
    pub fn get(&self, item: Item) -> u32 {
        self.0.get(&item).map_or(0, |s| s.count)
    }

    pub fn iter(&self) -> impl Iterator<Item = (Item, u32)> + '_ {
        self.0.iter().map(|(&item, s)| (item, s.count))
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn add(&mut self, item: Item, n: u32) {
        if n > 0 {
            let stack = self.0.entry(item).or_default();
            stack.count = stack.count.checked_add(n).expect("inventory overflow");
        }
    }

    pub fn take(&mut self, item: Item, n: u32) -> bool {
        if self.get(item) < n {
            return false;
        }
        if n > 0 {
            let stack = self.0.get_mut(&item).unwrap();
            stack.count -= n;
            stack.marks.drain(..(n as usize).min(stack.marks.len()));
            if stack.count == 0 {
                self.0.remove(&item);
            }
        }
        true
    }

    pub fn has(&self, bill: Bill, batches: u32) -> bool {
        self.check(bill, batches).is_ok()
    }

    pub(super) fn check(&self, bill: Bill, batches: u32) -> Result<(), String> {
        if batches == 0 {
            return Err("Choose at least one batch".into());
        }
        for &(item, n) in bill {
            let cost = n.checked_mul(batches).ok_or("Batch too large")?;
            if self.get(item) < cost {
                return Err(format!(
                    "Need {} more {}",
                    cost - self.get(item),
                    item.name()
                ));
            }
        }
        Ok(())
    }

    pub(super) fn pay(&mut self, bill: Bill, batches: u32) {
        debug_assert!(self.has(bill, batches));
        for &(item, n) in bill {
            assert!(self.take(item, n * batches));
        }
    }

    pub(super) fn refund(&mut self, bill: Bill) {
        for &(item, n) in bill {
            self.add(item, n);
        }
    }

    pub(super) fn marked(&self, item: Item) -> usize {
        self.0.get(&item).map_or(0, |s| s.marks.len())
    }

    pub(super) fn mark(&self, item: Item) -> Option<Proof> {
        self.0.get(&item)?.marks.front().copied()
    }

    pub(super) fn put(&mut self, item: Item, n: u32, proof: Option<Proof>) {
        self.add(item, n);
        if let Some(mark) = proof {
            self.0
                .get_mut(&item)
                .unwrap()
                .marks
                .extend(std::iter::repeat_n(mark, n as usize));
        }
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

    /// Crushed copper keeps its trial provenance until smelting. Finished ingot
    /// refunds from a belt-fed wiremill are ordinary copper in the backpack.
    pub(super) fn transfer(&mut self, to: &mut Self, item: Item, n: u32) {
        assert!(self.get(item) >= n && n > 0);
        to.add(item, n);
        if item == Item::CrushedCopper {
            let pairs = self.0[&item].marks.iter().take(n as usize);
            to.0.get_mut(&item).unwrap().marks.extend(pairs.copied());
        }
        assert!(self.take(item, n));
    }

    pub(super) fn drain_to(&mut self, to: &mut Self, progress: &mut crate::Progress) {
        for (item, stack) in std::mem::take(&mut self.0) {
            to.add(item, stack.count);
            if progress.copper_trial {
                continue;
            }
            for mark in stack.marks {
                if let Proof::Pair(batch) = mark {
                    if item == Item::Copper {
                        if !progress.halves.insert(batch) {
                            progress.copper_trial = true;
                            progress.halves.clear();
                            break;
                        }
                    } else if item == Item::CrushedCopper {
                        to.0.get_mut(&item).unwrap().marks.push_back(mark);
                    }
                }
            }
        }
    }

    pub(super) fn proofs(&self) -> impl Iterator<Item = (Item, Proof)> + '_ {
        self.0
            .iter()
            .flat_map(|(&i, s)| s.marks.iter().map(move |&p| (i, p)))
    }

    pub(super) fn valid(&self) -> bool {
        self.0.iter().all(|(i, s)| {
            s.count > 0
                && s.count as usize >= s.marks.len()
                && s.marks.iter().all(|m| match m {
                    Proof::Pair(_) => matches!(i, Item::Copper | Item::CrushedCopper),
                    Proof::Mined => matches!(i, Item::RawCopper | Item::RawIron),
                    Proof::Receipt(_) => *i == Item::Coil,
                    Proof::Conveyed => matches!(i, Item::CopperWire | Item::SteelPlate),
                })
        })
    }
}
