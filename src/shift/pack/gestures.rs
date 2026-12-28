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
    pickup: Option<Action>,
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
                source: Source::Pack(slot),
                item,
                amount: if right { n.div_ceil(2) } else { n },
                pointer,
            });
        }
    }

    pub(super) fn pick_output(&mut self, one: bool, quick: bool) {
        let Some(m) = &self.machine else { return };
        let Some(item) = m.output.filter(|_| m.output_count > 0) else {
            self.request = Some(StationInput::Message("Nothing ready to collect"));
            return;
        };
        let amount = m.output_count.min(limit(item));
        if one {
            self.transfer(Op::TakeOutput(item, 1));
        } else if quick {
            self.transfer(Op::TakeOutput(item, amount));
        } else {
            // Leave the stock and delivery credit at the station until drop.
            self.grab = Some(Grab {
                source: Source::Output(m.port(), None),
                item,
                amount,
                pointer: true,
            });
        }
    }

    pub(super) fn output_held(&self) -> bool {
        self.grab
            .is_some_and(|g| matches!(g.source, Source::Output(..)))
    }

    pub(super) fn available_output(&self) -> u32 {
        let Some(m) = &self.machine else { return 0 };
        let held = self
            .grab
            .filter(|g| Some(g.item) == m.output && g.source == Source::Output(m.port(), None));
        m.output_count.saturating_sub(held.map_or(0, |g| g.amount))
    }

    pub(super) fn place(&mut self, to: usize, amount: u32, swap: bool) {
        let Some(mut g) = self.grab else { return };
        if !self.accessible(to) {
            return;
        }
        if let Source::Output(port, _) = g.source {
            if self.machine.as_ref().is_none_or(|m| m.port() != port) {
                self.grab = None;
                self.request = Some(StationInput::Message("Station or recipe changed"));
                return;
            }
            let count = g.amount.min(amount).min(self.layout.room(to, g.item));
            if count == 0 {
                self.request = Some(StationInput::Message("Choose a free or matching slot"));
                return;
            }
            self.destination = Some(to);
            self.transfer(Op::TakeOutput(g.item, count));
            return;
        }
        let Source::Pack(from) = g.source else { return };
        if self.layout.locked(from)
            || self.layout.stock(from) != Some(g.item)
            || self.layout.count(from) < g.amount
        {
            self.grab = None;
            return;
        }
        self.layout.clear_build(to);
        if self.layout.locked(to) {
            return;
        }
        if to == from {
            g.amount = g.amount.saturating_sub(amount);
        } else if self
            .layout
            .stock(to)
            .is_none_or(|i| i == g.item && limit(i) > 1)
        {
            g.amount -= self.layout.pour(from, to, amount.min(g.amount));
        } else if swap && g.amount == self.layout.count(from) && self.layout.move_slot(from, to) {
            self.pickup(from, false, g.pointer);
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
            let mut amount = if one { 1 } else { g.amount };
            if let Action::Supply(i) = port
                && let Some(chest) = self.chest()
            {
                let to = self.stock_index(i);
                if self.output_held() {
                    self.arrange(to, one);
                    return;
                }
                amount = amount.min(chest.room(to, g.item));
                if amount == 0 {
                    self.request = Some(StationInput::Message(
                        "Choose a free or matching storage slot",
                    ));
                    return;
                }
                self.destination = Some(to);
            }
            if !matches!(g.source, Source::Pack(_)) {
                self.request = Some(StationInput::Message("Place the output in your pack first"));
                return;
            }
            // Named machine rows accept only the item shown.
            if !self.storage() && port != Action::Load && self.input_item(port) != Some(g.item) {
                self.request = Some(StationInput::Message("Drop on the matching material"));
                return;
            }
            self.source = Some(g.source);
            self.transfer(Op::Load(g.item, Quantity::Stack(amount)));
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
        if stroke.pickup.is_some() || stroke.targets.contains(&slot) {
            return;
        }
        if !stroke.quick
            && self.grab.is_some_and(|g| g.source == Source::Pack(slot))
            && !stroke.targets.is_empty()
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
        // Scrolling can put another chest page under the same visible cell.
        let changed_page = matches!((self.grab, action),
            (Some(Grab { source: Source::Output(_,Some(index)), .. }), Some(Action::Supply(row)))
            if self.stock_index(row)!=index);
        if stroke.pickup.is_some() && action == stroke.pickup && !changed_page {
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
        // Dragging a real stack is a direct move. Only a stack already
        // carried when the button went down paints intermediate slots.
        let slot = action.and_then(Action::position);
        if stroke.pickup.is_some()
            || self.output_held()
            || slot.is_some_and(|i| self.layout.reserved(i))
        {
            if let Some(to) = slot {
                self.place(to, if stroke.right { 1 } else { g.amount }, !stroke.right);
            } else {
                self.grab = None;
            }
            // A direct left drag finishes at release. Any remainder or
            // swapped tool stays in the original slot with its own wear.
            if stroke.pickup.is_some() && !stroke.right && matches!(g.source, Source::Pack(_)) {
                self.grab = None;
            }
            return;
        }
        if stroke.targets.len() == 1 {
            self.place(
                stroke.targets[0],
                if stroke.right { 1 } else { g.amount },
                !stroke.right,
            );
            return;
        }
        let targets: Vec<_> = stroke
            .targets
            .into_iter()
            .filter(|&to| {
                g.source != Source::Pack(to)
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
            if action == Some(Action::Output) {
                self.last_click = None;
                self.stroke = None;
                if self.grab.take().is_none() {
                    self.pick_output(right, shift);
                    if self.output_held() {
                        self.stroke = Some(Stroke {
                            pickup: action,
                            ..default()
                        });
                    }
                }
            } else if let Some(n) = slot
                && self.accessible(n)
            {
                if right && self.grab.is_none() && self.layout.clear_build(n) {
                    self.last_click = None;
                    self.stroke = None;
                    return;
                }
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
                let match_stacks = !(right || self.output_held() || (shift && self.storage()));
                if match_stacks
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
                let quick = shift && !self.output_held();
                let pickup = !quick && self.grab.is_none();
                if quick {
                    self.grab = None;
                }
                if pickup {
                    self.pickup(n, right, true);
                }
                self.stroke = Some(Stroke {
                    quick,
                    right,
                    pickup: action.filter(|_| pickup),
                    targets: Vec::new(),
                });
            } else if let Some(port) = action.filter(|a| a.input()) {
                self.last_click = None;
                if self.grab.is_some() {
                    self.load_cursor(port, right);
                } else {
                    self.click_input(port, right, shift);
                    if self.output_held() {
                        self.stroke = Some(Stroke {
                            pickup: action,
                            ..default()
                        });
                    }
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
                if let Some(machine) = &self.machine {
                    let from_output = machine.kind.storage()
                        || (machine.output == Some(item) && machine.output_count > 0);
                    self.transfer(if from_output {
                        Op::TakeOutput(item, 1)
                    } else {
                        Op::TakeInput(item)
                    });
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
            if self.storage() {
                self.page_stock(if wheel > 0. { -1 } else { 1 });
            } else {
                self.click_input(port, wheel > 0., false);
            }
        } else if hover == Some(Action::Output) {
            self.choose(Action::Output, true);
        } else {
            self.page(if wheel > 0. { -1 } else { 1 });
        }
    }
}
