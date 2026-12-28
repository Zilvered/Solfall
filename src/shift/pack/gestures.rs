//! The cursor reserves part of a real stack. Closing a window or cancelling
//! midway leaves the unplaced remainder at its origin.
use super::{
    Action, Grab, Op, Pack, Quantity, Source, StationInput,
    layout::{BAR, OFF, limit},
};
use bevy::prelude::*;
use solfall_sim::Item;

#[derive(Default)]
pub(super) struct Stroke {
    quick: bool,
    right: bool,
    pickup: Option<usize>,
    targets: Vec<usize>,
}

impl Action {
    fn input(self) -> bool {
        matches!(self, Self::Load | Self::Supply(_))
    }

    pub(super) fn position(self) -> Option<usize> {
        match self {
            Self::Slot(n) => Some(n),
            Self::Shortcut(n) => Some(BAR + n),
            _ => None,
        }
    }
}

impl Pack {
    pub(super) fn accessible(&self, slot: usize) -> bool {
        slot >= BAR
            || (!self.book && (self.layout.item(slot).is_none() || self.visible(slot).is_some()))
    }

    pub(super) fn pickup(&mut self, slot: usize, right: bool, pointer: bool) {
        if self.layout.locked(slot) || !self.accessible(slot) {
            return;
        }
        if let Some(item) = self.layout.stock(slot) {
            let n = self.layout.count(slot);
            self.grab = Some(Grab {
                slot,
                item,
                amount: if right { n.div_ceil(2) } else { n },
                pointer,
            });
        }
    }

    fn place(&mut self, to: usize, amount: u32, swap: bool) {
        let Some(mut g) = self.grab else { return };
        if self.layout.stock(g.slot) != Some(g.item) || self.layout.count(g.slot) < g.amount {
            self.grab = None;
            return;
        }
        if !self.accessible(to) || self.layout.locked(to) {
            return;
        }
        if to == g.slot {
            g.amount = g.amount.saturating_sub(amount);
        } else if self.layout.stock(to).is_none_or(|i| i == g.item) {
            g.amount -= self.layout.pour(g.slot, to, amount.min(g.amount));
        } else if swap && g.amount == self.layout.count(g.slot) && self.layout.move_slot(g.slot, to)
        {
            self.pickup(g.slot, false, g.pointer);
            return;
        }
        self.grab = (g.amount != 0).then_some(g);
        if to < BAR {
            self.cursor = to;
        }
    }

    pub(super) fn drop_at(&mut self, target: Option<Action>) {
        if let Some(to) = target.and_then(Action::position) {
            self.place(to, u32::MAX, true);
        } else if let Some(port) = target.filter(|a| a.input()) {
            self.load_cursor(port, false);
        } else {
            self.grab = None;
        }
    }

    fn load_cursor(&mut self, port: Action, one: bool) {
        if let Some(g) = self.grab {
            // A large inlet accepts any matching material. A named row
            // accepts only the item shown, never a different valid input.
            if port != Action::Load && self.input_item(port) != Some(g.item) {
                self.request = Some(StationInput::Message("Drop on the matching material"));
                return;
            }
            self.source = Some(Source::Pack(g.slot));
            self.transfer(Op::Load(
                g.item,
                Quantity::Stack(if one { 1 } else { g.amount }),
            ));
        }
    }

    fn quick(&mut self, from: usize, count: u32) {
        let Some(item) = self.layout.stock(from) else {
            return;
        };
        if self.layout.locked(from) {
            return;
        }
        let mut n = count.min(self.layout.count(from));
        if self.machine.is_some() {
            self.source = Some(Source::Pack(from));
            self.transfer(Op::Load(item, Quantity::Stack(n)));
            return;
        }
        let targets = if from < BAR { BAR..OFF } else { 0..BAR };
        for empty in [false, true] {
            for to in targets.clone() {
                if self.layout.item(to).is_none() == empty {
                    n -= self.layout.pour(from, to, n);
                    if n == 0 {
                        return;
                    }
                }
            }
        }
    }

    fn matching(&mut self, slot: usize, item: Item, shift: bool) {
        if shift && self.machine.is_some() {
            self.transfer(Op::Load(item, Quantity::Stack(self.unlocked_count(item))));
            return;
        }
        let range = (0..self.layout.pages() * super::PAGE_SIZE).chain(BAR..=OFF);
        for i in range {
            if shift && ((slot < BAR) != (i < BAR)) {
                continue;
            }
            if self.layout.stock(i) != Some(item) {
                continue;
            }
            if shift {
                self.quick(i, u32::MAX);
            } else {
                self.layout.pour(i, slot, u32::MAX);
                if self.layout.count(slot) == limit(item) {
                    break;
                }
            }
        }
        if !shift {
            self.pickup(slot, false, true);
        }
    }

    pub(in crate::shift) fn unlocked_count(&self, item: Item) -> u32 {
        (0..self.layout.pages() * super::PAGE_SIZE)
            .chain(BAR..=OFF)
            .filter(|&i| !self.layout.locked(i) && self.layout.stock(i) == Some(item))
            .map(|i| self.layout.count(i))
            .sum()
    }

    fn visit(&mut self, slot: usize) {
        if !self.accessible(slot) || self.layout.locked(slot) {
            return;
        }
        let Some(stroke) = &mut self.stroke else {
            return;
        };
        if stroke.pickup == Some(slot) || stroke.targets.contains(&slot) {
            return;
        }
        if !stroke.quick && self.grab.is_some_and(|g| g.slot == slot) && !stroke.targets.is_empty()
        {
            return;
        }
        stroke.targets.push(slot);
        if stroke.quick {
            self.quick(slot, u32::MAX);
        }
    }

    fn release(&mut self, action: Option<Action>) {
        let Some(stroke) = self.stroke.take() else {
            return;
        };
        if stroke.quick {
            return;
        }
        if let Some(port) = action.filter(|a| a.input()) {
            self.load_cursor(port, stroke.right);
            if stroke.pickup.is_some() {
                self.grab = None;
            }
            return;
        }
        if action.is_none() {
            self.grab = None;
            return;
        }
        let Some(g) = self.grab else { return };
        if stroke.targets.len() == 1 {
            self.place(
                stroke.targets[0],
                if stroke.right { 1 } else { g.amount },
                !stroke.right,
            );
            // A direct drag swaps both slots. A click with a carried stack keeps the displaced item on the cursor.
            if stroke.pickup.is_some() && self.grab.is_some_and(|next| next.item != g.item) {
                self.grab = None;
            }
            return;
        }
        let targets: Vec<_> = stroke
            .targets
            .into_iter()
            .filter(|&to| {
                to != g.slot
                    && self.layout.item(to).is_none_or(|t| t == g.item)
                    && self.layout.count(to) < limit(g.item)
            })
            .collect();
        if targets.is_empty() {
            return;
        }
        let amount = if stroke.right {
            1
        } else {
            (g.amount / targets.len() as u32).max(1)
        };
        for to in targets {
            self.place(to, amount, false);
        }
    }

    pub(super) fn pointer(
        &mut self,
        action: Option<Action>,
        mouse: &ButtonInput<MouseButton>,
        shift: bool,
        tick: u64,
    ) {
        use MouseButton::*;
        let right = mouse.just_pressed(Right);
        let slot = action.and_then(Action::position);
        if mouse.just_pressed(Left) || right {
            self.typing = false;
            if let Some(n) = slot
                && self.accessible(n)
            {
                if n < BAR {
                    self.cursor = n;
                }
                self.uses = false;
                self.variant = 0;
                if self.machine.is_some() && self.layout.locked(n) && self.layout.item(n).is_some()
                {
                    self.last_click = None;
                    self.stroke = None;
                    self.request = Some(StationInput::Message("Stack locked   ·   L to unlock"));
                    return;
                }
                if !right
                    && let Some((last, item, was_shift, when)) = self.last_click.take()
                    && n == last
                    && shift == was_shift
                    && tick.saturating_sub(when) <= 5
                    && (self.layout.stock(n) == Some(item)
                        || (shift && self.layout.stock(n).is_none()))
                {
                    self.matching(n, item, shift);
                    self.stroke = None;
                    return;
                }
                self.last_click = self
                    .layout
                    .stock(n)
                    .filter(|_| !right)
                    .map(|i| (n, i, shift, tick));
                let pickup = !shift && self.grab.is_none();
                if shift {
                    self.grab = None;
                }
                if pickup {
                    self.pickup(n, right, true);
                }
                self.stroke = Some(Stroke {
                    quick: shift,
                    right,
                    pickup: pickup.then_some(n),
                    targets: Vec::new(),
                });
            } else if let Some(port) = action.filter(|a| a.input()) {
                if self.grab.is_some() {
                    self.load_cursor(port, right);
                } else {
                    self.click_input(port, right, shift);
                }
            } else if let Some(a) = action {
                self.choose(a, right);
            } else {
                self.grab = None;
            }
        }
        if self.stroke.is_some()
            && let Some(n) = slot
        {
            self.visit(n);
        }
        if mouse.just_released(Left) || mouse.just_released(Right) {
            self.release(action);
        }
    }

    pub(super) fn scroll(&mut self, hover: Option<Action>, wheel: f32) {
        if wheel == 0. {
            return;
        }
        if let Some(n) = hover.and_then(Action::position)
            && self.accessible(n)
        {
            if wheel < 0. {
                self.quick(n, 1);
            } else if let Some(item) = self.layout.stock(n) {
                if self.machine.is_some() {
                    self.transfer(Op::Withdraw(item));
                } else {
                    let sources = if n < BAR { BAR..OFF } else { 0..BAR };
                    if let Some(from) = sources
                        .into_iter()
                        .find(|&i| self.layout.stock(i) == Some(item) && !self.layout.locked(i))
                    {
                        self.layout.pour(from, n, 1);
                    }
                }
            }
        } else if let Some(port) = hover.filter(|a| a.input()) {
            let stored = matches!(port, Action::Supply(_))
                && self
                    .machine
                    .as_ref()
                    .is_some_and(|m| m.kind == solfall_sim::StationKind::Crate);
            self.click_input(port, (wheel > 0.) != stored, false);
        } else if hover == Some(Action::Collect) {
            self.choose(Action::Collect, true);
        } else {
            self.page(if wheel > 0. { -1 } else { 1 });
        }
    }
}
