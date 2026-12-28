use super::{Page, Stat};
use solfall_console::{
    Action,
    inventory::{self, Command, Sweep},
};
use solfall_sim::{Factory, Id};

pub(super) fn page(f: &Factory, id: Id) -> Result<Page, String> {
    let mut panel = inventory::panel(f, Some(id))?;
    let station = &f.stations[&id];
    let ready = station
        .output
        .iter()
        .map(|(_, n)| u64::from(n))
        .sum::<u64>();
    let mut insertable = 0;
    for row in &mut panel.rows {
        if let Some(button) = row.buttons.first()
            && matches!(button.action, Action::Inventory(Command::Insert { .. }))
            && button.disabled.is_none()
        {
            insertable += 1;
            row.hint =
                Some("Shift-drag loads stacks. Right-click or scroll down moves one.".into());
        }
    }

    // Keep compatible stacks together in pack order. Manual pickup can void
    // delivery credit and returning inputs can cancel a batch.
    panel.rows.sort_by_key(|row| {
        let Some(button) = row.buttons.first() else {
            return 5;
        };
        match button.action {
            Action::Inventory(Command::AutoFeed(_) | Command::DepositMatching(_))
                if button.disabled.is_none() =>
            {
                0
            }
            Action::Inventory(Command::Insert { .. }) if button.disabled.is_none() => 1,
            Action::Inventory(Command::TakeOutput { .. }) => 2,
            Action::Inventory(Command::ReturnInputs { .. }) => 3,
            _ => 4,
        }
    });

    Ok(Page {
        panel,
        stats: [
            Stat::new("Pack stacks", f.inventory.iter().count().to_string()),
            Stat::new("Loadable stacks", insertable.to_string()),
            Stat::new("Output", ready.to_string()),
        ],
    })
}

#[derive(Default)]
pub(super) struct QuickTransfer(Sweep);

impl QuickTransfer {
    pub(super) fn visit(&mut self, command: Action) -> Option<Action> {
        let Action::Inventory(command) = command else {
            return None;
        };
        self.0.visit(command).map(Action::Inventory)
    }

    pub(super) fn clear(&mut self) {
        self.0.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use solfall_console::apply;
    use solfall_sim::{BUFFER, Item::*, StationKind, Tile};

    fn station(kind: StationKind) -> (Factory, Id) {
        let mut f = Factory::default();
        for &(item, n) in kind.cost() {
            f.inventory.add(item, n);
        }
        let id = f.place(kind, Tile::default()).unwrap();
        (f, id)
    }

    #[test]
    fn drag_moves_only_compatible_stacks_once_and_respects_capacity() {
        let (mut f, id) = station(StationKind::Hearth);
        f.inventory.add(RawTin, 2);
        f.inventory.add(RawCopper, BUFFER + 1);
        f.inventory.add(Coal, 4);
        let before = f.inventory.clone();
        let view = page(&f, id).unwrap();
        assert_eq!(view.stats[1].value, "2");
        let mut drag = QuickTransfer::default();
        for row in &view.panel.rows {
            for button in &row.buttons {
                if let Some(action) = drag.visit(button.action) {
                    apply(&mut f, action).unwrap();
                }
            }
        }
        assert_eq!(f.inventory.get(RawCopper), 1);
        assert_eq!(f.inventory.get(RawTin), 2);
        assert_eq!(f.inventory.get(Coal), 0);
        let view = page(&f, id).unwrap();
        assert_eq!(view.stats[1].value, "0");
        let refund = view.panel.rows[0].buttons[0].action;
        assert!(drag.visit(refund).is_none());
        apply(&mut f, refund).unwrap();
        assert_eq!(f.inventory, before);
        let first = page(&f, id).unwrap().panel.rows[1].buttons[0].action;
        assert!(drag.visit(first).is_none());
        drag.clear();
        assert!(drag.visit(first).is_some());
    }

    #[test]
    fn pickup_is_explicit_and_preserves_the_warning() {
        let (mut f, id) = station(StationKind::Crate);
        f.inventory.add(Coil, 6);
        f.insert(id, Coil, 6).unwrap();
        let view = page(&f, id).unwrap();
        assert_eq!(view.stats[2].value, "6");
        let row = view
            .panel
            .rows
            .iter()
            .find(|r| {
                r.buttons.first().is_some_and(|b| {
                    matches!(b.action, Action::Inventory(Command::TakeOutput { .. }))
                })
            })
            .unwrap();
        assert!(row.hint.as_deref().unwrap().contains("credit"));
        let collect = row.buttons[0].action;
        assert!(QuickTransfer::default().visit(collect).is_none());
        apply(&mut f, collect).unwrap();
        assert_eq!(f.inventory.get(Coil), 1);
        assert_eq!(page(&f, id).unwrap().stats[2].value, "5");
    }
}
