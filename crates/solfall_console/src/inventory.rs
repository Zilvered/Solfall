//! Pack and station transfers. Counts and available space are read again on click.
use crate::{Button, Panel, Row, station_at};
use solfall_sim::{FUELS, Factory, Id, Item, Recipe, Station, StationKind};

/// A retrofit can reuse an ID. An old command must still address the same port.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Port {
    pub id: Id,
    pub kind: StationKind,
    pub recipe: Option<Recipe>,
}

impl From<&Station> for Port {
    fn from(s: &Station) -> Self {
        Self {
            id: s.id,
            kind: s.kind,
            recipe: s.recipe,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Quantity {
    One,
    Half,
    Stack(u32),
    Max,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    Insert {
        port: Port,
        item: Item,
        quantity: Quantity,
    },
    AutoFeed(Port),
    DepositMatching(Port),
    TakeOutput {
        port: Port,
        item: Item,
        count: u32,
    },
    TakeInput {
        port: Port,
        item: Item,
    },
    ReturnInputs {
        port: Port,
        steps_running: u64,
    },
}

/// State for one Shift-drag. Clear at release or when closing the panel.
/// Rows can disappear or reorder when a carried stack reaches zero.
#[derive(Default)]
pub struct Sweep {
    port: Option<Port>,
    seen: Vec<Item>,
}

impl Sweep {
    pub fn clear(&mut self) {
        self.port = None;
        self.seen.clear();
    }

    pub fn visit(&mut self, command: Command) -> Option<Command> {
        let Command::Insert { port, item, .. } = command else {
            return None;
        };
        if self.port != Some(port) {
            self.seen.clear();
            self.port = Some(port);
        }
        if self.seen.contains(&item) {
            return None;
        }
        self.seen.push(item);
        Some(Command::Insert {
            port,
            item,
            quantity: Quantity::Max,
        })
    }
}

/// Use the same admission rules for pack hints and actual manual transfers.
pub fn input_room(s: &Station, item: Item) -> Result<u32, String> {
    // Match the field's Store action. Crates cannot preserve tool wear or
    // carry the link between a pail and its water.
    if s.kind.storage() {
        match item {
            tool if tool.durability() > 0 => return Err("Keep hand tools in your pack".into()),
            Item::Pail => return Err("Keep the water pail in your pack".into()),
            Item::Water => return Err("Use the pail to fill a boiler".into()),
            _ => {}
        }
    }
    // Factory::insert can switch an idle recipe. A pack gesture must not.
    if !s.accepts(item) {
        return Err(if s.recipe.is_some() {
            format!("This recipe doesn't use {}", item.name())
        } else {
            format!("{} doesn't use {}", s.kind.name(), item.name())
        });
    }
    match s.space(item) {
        0 if s.kind == StationKind::Boiler && item == Item::Water => {
            Err("Less than 1 L free".into())
        }
        0 => Err(format!("{} storage full", item.name())),
        n => Ok(n),
    }
}

fn can_feed(
    f: &Factory,
    s: &Station,
    unlocked: Option<&dyn Fn(Item) -> u32>,
) -> Result<(), String> {
    // Auto-feed can select a different recipe if the current one has no stock.
    let inputs = match s.recipe {
        Some(r) => {
            if !r
                .inputs()
                .iter()
                .any(|&(i, _)| s.input.get(i) > 0 || f.inventory.get(i) > 0)
            {
                return Err(format!("No ingredients for {}", r.name()));
            }
            r.inputs()
        }
        None if s.kind == StationKind::Boiler => &[(Item::Water, 1)][..],
        None => return Err("No automatic feed at this station".into()),
    };
    let carried = |item: Item| f.inventory.get(item) > 0 && unlocked.is_none_or(|n| n(item) > 0);
    let mut full = None;
    for &(item, _) in inputs {
        if carried(item) {
            if s.space(item) > 0 {
                return Ok(());
            }
            full = Some(item);
        }
    }
    if matches!(s.kind, StationKind::Hearth | StationKind::Boiler) {
        // The panel doesn't know which stacks are locked. Keep Fill available
        // if an alternative has room. On click only the first unlocked fuel
        // counts, following the order in Factory::auto_feed_available.
        let mut fuels = FUELS
            .into_iter()
            .filter(|&i| carried(i) && !inputs.iter().any(|&(ingredient, _)| ingredient == i));
        if let Some(fuel) = fuels.next() {
            if s.input.get(fuel) < 8 || (unlocked.is_none() && fuels.any(|i| s.input.get(i) < 8)) {
                return Ok(());
            }
            return Err(format!("{} at automatic fill limit · 8", fuel.name()));
        }
    }
    match full {
        Some(item) => input_room(s, item).map(|_| ()),
        None if s.kind == StationKind::Boiler => Err("Pack needs water or fuel".into()),
        None => Err("Pack has no matching supplies".into()),
    }
}

fn can_return(s: &Station) -> Result<(), String> {
    if s.kind == StationKind::ResearchBench {
        return Err("Research manages sample returns".into());
    }
    if s.input.is_empty() {
        return Err("No inputs to return".into());
    }
    if s.recipe.is_some() && s.fraction() > 0. && !s.paused {
        return Err("Pause before cancelling the current batch".into());
    }
    Ok(())
}

pub fn apply(factory: &mut Factory, command: Command) -> Result<(), String> {
    apply_available(factory, command, |_| u32::MAX)
}

/// The game can reserve locked slots without duplicating the station's
/// acceptance, capacity and stale-port rules in the UI.
pub fn apply_available(
    factory: &mut Factory,
    command: Command,
    unlocked: impl Fn(Item) -> u32,
) -> Result<(), String> {
    let port = match command {
        Command::Insert { port, .. }
        | Command::TakeInput { port, .. }
        | Command::DepositMatching(port)
        | Command::AutoFeed(port)
        | Command::TakeOutput { port, .. }
        | Command::ReturnInputs { port, .. } => port,
    };
    let s = station_at(factory, port.id)?;
    if Port::from(s) != port {
        return Err("Station or recipe changed".into());
    }
    match command {
        Command::Insert { item, quantity, .. } => {
            let carried = factory.inventory.get(item).min(unlocked(item));
            if carried == 0 {
                if factory.inventory.get(item) > 0 {
                    return Err(format!("Unlock {} in your pack", item.name()));
                }
                return Err(format!("No {} in pack", item.name()));
            }
            let requested = match quantity {
                Quantity::One => 1,
                Quantity::Half => carried.div_ceil(2),
                Quantity::Max => carried,
                Quantity::Stack(amount) => carried.min(amount),
            };
            let n = requested.min(input_room(s, item)?);
            factory.insert(port.id, item, n)
        }
        Command::DepositMatching(_) => {
            if !s.kind.storage() {
                return Err("Choose a storage crate".into());
            }
            let stock: Vec<_> = s
                .output
                .iter()
                .filter_map(|(item, _)| {
                    let n = factory
                        .inventory
                        .get(item)
                        .min(unlocked(item))
                        .min(input_room(s, item).ok()?);
                    (n > 0).then_some((item, n))
                })
                .collect();
            if stock.is_empty() {
                return Err("No unlocked matches with free space".into());
            }
            for (item, n) in stock {
                let n = n.min(factory.stations[&port.id].space(item));
                if n > 0 {
                    factory.insert(port.id, item, n)?;
                }
            }
            Ok(())
        }
        Command::AutoFeed(_) => {
            can_feed(factory, s, Some(&unlocked))?;
            factory.auto_feed_available(port.id, unlocked)
        }
        Command::TakeOutput { item, count, .. } => {
            if count > 64 {
                return Err("Pick up one stack at a time".into());
            }
            factory.take_output(port.id, item, count)
        }
        Command::TakeInput { item, .. } => factory.take_input(port.id, item),
        Command::ReturnInputs { steps_running, .. } => {
            // A live machine can advance between drawing a button and
            // clicking it. Give the player the remedy before checking age.
            can_return(s)?;
            // Boiler activity advances during warm-up. Returning spare fuel
            // there cannot cancel a recipe or drain the hot tank.
            if s.recipe.is_some() && steps_running != s.steps_running {
                return Err("Batch progress changed".into());
            }
            factory.unload(port.id)
        }
    }
}

pub fn panel(factory: &Factory, target: Option<Id>) -> Result<Panel, String> {
    let station = target.map(|id| station_at(factory, id)).transpose()?;
    let mut panel = Panel::new("Inventory", station.map_or("Pack", |s| s.kind.name()));
    if let Some(s) = station {
        let port = Port::from(s);
        if s.kind.storage() && !s.output.is_empty() {
            panel.rows.push(
                Row::new("Quick deposit", "Only items already stored").button(Button::new(
                    "Matching",
                    Command::DepositMatching(port),
                    Ok(()),
                )),
            );
        }
        if s.kind == StationKind::Boiler || s.recipe.is_some() {
            let detail = s.recipe.map_or_else(
                || format!("Water  {:.2} / 4 L", s.water_litres()),
                |r| r.name().to_owned(),
            );
            panel.rows.push(
                Row::new("Supply", detail)
                    .button(Button::new(
                        "Fill",
                        Command::AutoFeed(port),
                        can_feed(factory, s, None),
                    ))
                    .hint("Shift-drag across pack rows to transfer matching stacks."),
            );
        }
        for (item, n) in s.input.iter() {
            let mut row = Row::new(item.name(), format!("Input  {n}")).item(item);
            if s.kind != StationKind::ResearchBench {
                row = row.button(Button::new(
                    "Take one",
                    Command::TakeInput { port, item },
                    Ok(()),
                ));
            }
            panel.rows.push(row);
        }
        if !s.input.is_empty() && s.kind != StationKind::ResearchBench {
            let detail = if s.recipe.is_some() && s.fraction() > 0. {
                "Cancels the unfinished batch"
            } else {
                "Unspent stock"
            };
            panel
                .rows
                .push(Row::new("Inputs", detail).button(Button::new(
                    "Return inputs",
                    Command::ReturnInputs {
                        port,
                        steps_running: s.steps_running,
                    },
                    can_return(s),
                )));
        }
        let label = if s.kind.storage() { "Stored" } else { "Output" };
        for (item, n) in s.output.iter() {
            panel.rows.push(
                Row::new(item.name(), format!("{label}  {n}"))
                    .item(item)
                    .button(Button::new(
                        "Take one",
                        Command::TakeOutput {
                            port,
                            item,
                            count: 1,
                        },
                        Ok(()),
                    ))
                    .hint(match item {
                        Item::Coil => "Coil pickup can void delivery credit",
                        Item::RawCopper | Item::RawIron => "Ore pickup can void delivery credit",
                        _ => "Take one from this stack",
                    }),
            );
        }
    }
    if factory.inventory.is_empty() {
        panel.rows.push(Row::new("Pack", "Empty"));
    }
    for (item, n) in factory.inventory.iter() {
        let mut row = Row::new(item.name(), format!("Pack  {n}")).item(item);
        if let Some(s) = station.filter(|s| s.accepts(item)) {
            let space = input_room(s, item);
            for (label, quantity) in [
                ("One", Quantity::One),
                ("Half", Quantity::Half),
                ("Max", Quantity::Max),
            ] {
                row = row.button(Button::new(
                    label,
                    Command::Insert {
                        port: s.into(),
                        item,
                        quantity,
                    },
                    space.clone().map(|_| ()),
                ));
            }
        }
        panel.rows.push(row);
    }
    Ok(panel)
}

#[cfg(test)]
mod tests {
    use super::*;
    use solfall_sim::{BUFFER, CRATE_CAPACITY, HZ, Item::*, StationKind::*, Study, Tile};

    fn place(f: &mut Factory, kind: StationKind) -> Port {
        for &(item, n) in kind.cost() {
            f.inventory.add(item, n);
        }
        let id = f
            .place(kind, Tile::new(f.stations.len() as i32, 0, 0))
            .unwrap();
        (&f.stations[&id]).into()
    }

    fn insert(port: Port, item: Item, quantity: Quantity) -> Command {
        Command::Insert {
            port,
            item,
            quantity,
        }
    }

    #[test]
    fn one_half_and_sweep_respect_capacity_and_item_identity() {
        let mut f = Factory::default();
        let port = place(&mut f, Hearth);
        f.inventory.add(RawCopper, 126);
        apply(&mut f, insert(port, RawCopper, Quantity::One)).unwrap();
        apply(&mut f, insert(port, RawCopper, Quantity::Half)).unwrap();
        assert_eq!(f.stations[&port.id].input.get(RawCopper), BUFFER);
        assert_eq!(f.inventory.get(RawCopper), 62);
        let view = panel(&f, Some(port.id)).unwrap();
        assert!(view.rows.iter().any(|r| r.item == Some(RawCopper)
            && !r.buttons.is_empty()
            && r.buttons.iter().all(|b| b.disabled.is_some())));
        let mut sweep = Sweep::default();
        let transfer = insert(port, RawCopper, Quantity::One);
        assert!(apply(&mut f, sweep.visit(transfer).unwrap()).is_err());
        f.unload(port.id).unwrap();
        assert!(sweep.visit(transfer).is_none());
        sweep.clear();
        apply(&mut f, sweep.visit(transfer).unwrap()).unwrap();
        assert_eq!(f.stations[&port.id].input.get(RawCopper), BUFFER);
        assert!(
            sweep
                .visit(Command::TakeOutput {
                    port,
                    item: Copper,
                    count: 1
                })
                .is_none()
        );
    }

    #[test]
    fn fill_distinguishes_missing_stock_full_ports_and_fuel_limit() {
        let mut f = Factory::default();
        place(&mut f, Workbench);
        let port = place(&mut f, Boiler);
        let blocked = |f: &Factory| {
            panel(f, Some(port.id)).unwrap().rows[0].buttons[0]
                .disabled
                .clone()
        };
        assert!(blocked(&f).unwrap().contains("needs water"));
        f.inventory.add(Coal, 9);
        apply(&mut f, Command::AutoFeed(port)).unwrap();
        assert!(blocked(&f).unwrap().contains("limit"));
        f.inventory.add(Water, 1);
        assert_eq!(blocked(&f), None);
        let h = place(&mut f, Hearth);
        f.inventory.add(RawCopper, BUFFER + 1);
        f.insert(h.id, RawCopper, BUFFER).unwrap();
        f.insert(h.id, Coal, 1).unwrap();
        assert!(
            apply(&mut f, Command::AutoFeed(h))
                .unwrap_err()
                .contains("full")
        );
    }

    #[test]
    fn crate_keeps_pick_pail_and_water_in_the_pack() {
        let mut f = Factory::default();
        let port = place(&mut f, Crate);
        for item in [
            Pick, Axe, Shovel, IronPick, IronAxe, IronShovel, Pail, Water, Hammer,
        ] {
            f.inventory.add(item, 1);
        }
        let before = f.clone();
        let view = panel(&f, Some(port.id)).unwrap();
        let mut sweep = Sweep::default();
        for (item, reason) in [
            (Pick, "hand tools"),
            (Axe, "hand tools"),
            (Shovel, "hand tools"),
            (IronPick, "hand tools"),
            (IronAxe, "hand tools"),
            (IronShovel, "hand tools"),
            (Pail, "water pail"),
            (Water, "boiler"),
        ] {
            let row = view.rows.iter().find(|r| r.item == Some(item)).unwrap();
            assert_eq!(row.buttons.len(), 3);
            for button in &row.buttons {
                let message = button.disabled.as_ref().unwrap();
                assert!(message.contains(reason));
                assert_eq!(&crate::apply(&mut f, button.action).unwrap_err(), message);
            }
            let dragged = sweep.visit(insert(port, item, Quantity::One)).unwrap();
            assert!(apply(&mut f, dragged).is_err());
        }
        assert_eq!(f, before);
        apply(&mut f, insert(port, Hammer, Quantity::One)).unwrap();
        assert_eq!(f.stations[&port.id].output.get(Hammer), 1);
    }

    #[test]
    fn automatic_fill_cannot_bypass_a_locked_supply_stack() {
        let mut f = Factory::default();
        let port = place(&mut f, Hearth);
        f.inventory.add(RawCopper, 4);
        f.inventory.add(Coal, 1);
        f.inventory.add(Wood, 3);
        let unlocked = |i| match i {
            RawCopper => 2,
            Wood => 0,
            _ => u32::MAX,
        };
        apply_available(&mut f, Command::AutoFeed(port), unlocked).unwrap();
        assert_eq!(f.inventory.get(RawCopper), 2);
        assert_eq!(f.stations[&port.id].input.get(RawCopper), 2);
        assert_eq!(f.stations[&port.id].input.get(Coal), 1);
        assert_eq!(f.inventory.get(Wood), 3);
        let before = f.clone();
        assert!(apply_available(&mut f, Command::AutoFeed(port), |_| 0).is_err());
        assert_eq!(f, before);
    }

    #[test]
    fn fill_skips_a_locked_fuel_even_if_its_own_buffer_is_at_the_limit() {
        let mut f = Factory::default();
        let port = place(&mut f, Hearth);
        f.inventory.add(RawCopper, 1);
        f.insert(port.id, RawCopper, 1).unwrap();
        f.inventory.add(Coal, 9);
        f.insert(port.id, Coal, 8).unwrap();
        f.inventory.add(Wood, 3);
        let view = panel(&f, Some(port.id)).unwrap();
        assert_eq!(view.rows[0].buttons[0].disabled, None);
        // Do not spend the next fuel just because the first fuel is full.
        assert!(
            apply(&mut f, Command::AutoFeed(port))
                .unwrap_err()
                .contains("limit")
        );
        apply_available(&mut f, Command::AutoFeed(port), |i| {
            if i == Coal { 0 } else { u32::MAX }
        })
        .unwrap();
        assert_eq!(f.inventory.get(Coal), 1);
        assert_eq!(f.stations[&port.id].input.get(Wood), 3);
    }

    #[test]
    fn matching_deposit_and_single_withdrawal_preserve_unrelated_and_locked_stock() {
        let mut f = Factory::default();
        let port = place(&mut f, Crate);
        f.inventory.add(Wood, 20);
        f.inventory.add(Stone, 5);
        f.insert(port.id, Wood, 1).unwrap();
        apply_available(&mut f, Command::DepositMatching(port), |_| 7).unwrap();
        assert_eq!(f.inventory.get(Stone), 5);
        assert_eq!(f.inventory.get(Wood), 12);
        assert_eq!(f.stations[&port.id].output.get(Wood), 8);
        apply(
            &mut f,
            Command::TakeOutput {
                port,
                item: Wood,
                count: 1,
            },
        )
        .unwrap();
        assert_eq!(f.inventory.get(Wood), 13);
        assert_eq!(f.stations[&port.id].output.get(Wood), 7);
        f.validate().unwrap();
    }

    #[test]
    fn crate_handles_mixed_stacks_and_collects_exactly_once() {
        let mut f = Factory::default();
        let port = place(&mut f, Crate);
        f.inventory.add(Clay, CRATE_CAPACITY + 1);
        f.inventory.add(Stone, 3);
        let before = f.inventory.clone();
        for item in [Clay, Stone] {
            apply(&mut f, insert(port, item, Quantity::Max)).unwrap();
        }
        assert_eq!(f.inventory.get(Clay), 1);
        assert_eq!(f.stations[&port.id].output.get(Stone), 3);
        let stone = Command::TakeOutput {
            port,
            item: Stone,
            count: 3,
        };
        apply(&mut f, stone).unwrap();
        assert!(apply(&mut f, stone).is_err());
        assert_eq!(f.stations[&port.id].output.get(Clay), CRATE_CAPACITY);
        assert!(
            apply(
                &mut f,
                Command::TakeOutput {
                    port,
                    item: Clay,
                    count: 65
                }
            )
            .is_err()
        );
        for _ in 0..CRATE_CAPACITY / 64 {
            apply(
                &mut f,
                Command::TakeOutput {
                    port,
                    item: Clay,
                    count: 64,
                },
            )
            .unwrap();
        }
        assert_eq!(f.inventory, before);
    }

    #[test]
    fn transfers_never_change_recipes_or_cross_a_retrofit() {
        let mut f = Factory::default();
        place(&mut f, Workbench);
        let port = place(&mut f, Hearth);
        f.inventory.add(RawTin, 2);
        f.inventory.add(Coal, 1);
        let before = f.clone();
        assert!(apply(&mut f, insert(port, RawTin, Quantity::Max)).is_err());
        assert!(apply(&mut f, Command::AutoFeed(port)).is_err());
        assert_eq!(f, before);
        for &(i, n) in Boiler.upgrade_cost() {
            f.inventory.add(i, n);
        }
        f.upgrade(port.id, Boiler).unwrap();
        assert!(apply(&mut f, insert(port, Coal, Quantity::One)).is_err());
        let boiler = (&f.stations[&port.id]).into();
        f.inventory.add(Water, 5);
        apply(&mut f, insert(boiler, Water, Quantity::Max)).unwrap();
        assert_eq!(f.inventory.get(Water), 1);
        assert_eq!(f.stations[&port.id].water_litres(), 4.);
        f.dismantle(port.id).unwrap();
        assert!(panel(&f, Some(port.id)).is_err());
        assert!(
            apply(
                &mut f,
                Command::TakeOutput {
                    port: boiler,
                    item: Copper,
                    count: 1
                }
            )
            .is_err()
        );
    }

    #[test]
    fn stale_returns_cannot_cancel_a_batch_and_spent_fuel_stays_spent() {
        let mut f = Factory::default();
        let port = place(&mut f, Hearth);
        f.inventory.add(RawCopper, 3);
        f.inventory.add(Coal, 1);
        apply(&mut f, Command::AutoFeed(port)).unwrap();
        f.tick();
        let refund = |steps_running| Command::ReturnInputs {
            port,
            steps_running,
        };
        assert!(apply(&mut f, refund(1)).unwrap_err().contains("Pause"));
        assert!(apply(&mut f, refund(0)).unwrap_err().contains("Pause"));
        f.set_paused(port.id, true).unwrap();
        assert_eq!(
            apply(&mut f, refund(0)).unwrap_err(),
            "Batch progress changed"
        );
        apply(&mut f, refund(1)).unwrap();
        assert_eq!(f.inventory.get(RawCopper), 3);
        assert_eq!(f.inventory.get(Coal), 0);
        assert!(f.stations[&port.id].input.is_empty());
    }

    #[test]
    fn returning_spare_fuel_while_warming_keeps_heat_and_fuel_credit() {
        let mut f = Factory::default();
        place(&mut f, Workbench);
        let port = place(&mut f, Boiler);
        f.inventory.add(Water, 4);
        f.inventory.add(Coal, 3);
        apply(&mut f, Command::AutoFeed(port)).unwrap();
        let refund = Command::ReturnInputs {
            port,
            steps_running: 0,
        };
        f.tick();
        let s = &f.stations[&port.id];
        let (heat, credit) = (s.fraction(), s.fuel_coal());
        assert!(heat > 0. && credit > 0.);
        apply(&mut f, refund).unwrap();
        let s = &f.stations[&port.id];
        assert_eq!(f.inventory.get(Coal), 2);
        assert_eq!(s.water_litres(), 4.);
        assert_eq!((s.fraction(), s.fuel_coal()), (heat, credit));
        f.tick();
        assert!(f.stations[&port.id].fraction() > heat);
    }

    #[test]
    fn input_row_takes_spare_charcoal_even_when_the_product_is_also_charcoal() {
        let mut f = Factory::default();
        let mut port = place(&mut f, Hearth);
        f.select(port.id, Recipe::Charcoal).unwrap();
        port.recipe = Some(Recipe::Charcoal);
        for (item, count) in [(Wood, 1), (Charcoal, 2)] {
            f.inventory.add(item, count);
            f.insert(port.id, item, count).unwrap();
        }
        for _ in 0..Recipe::Charcoal.seconds() * HZ {
            f.tick();
        }
        let row = panel(&f, Some(port.id))
            .unwrap()
            .rows
            .into_iter()
            .find(|r| r.detail.starts_with("Input") && r.item == Some(Charcoal))
            .unwrap();
        let crate::Action::Inventory(command) = row.buttons[0].action else {
            panic!()
        };
        assert_eq!(
            command,
            Command::TakeInput {
                port,
                item: Charcoal
            }
        );
        apply(&mut f, command).unwrap();
        assert_eq!(f.stations[&port.id].input.get(Charcoal), 0);
        assert_eq!(f.stations[&port.id].output.get(Charcoal), 1);
        assert!(!f.progress.collected_output);
        assert!(apply(&mut f, command).is_err());
        assert_eq!(f.inventory.get(Charcoal), 1);
    }

    #[test]
    fn collecting_a_finished_batch_leaves_the_next_batch_intact() {
        for paused in [false, true] {
            let mut f = Factory::default();
            let port = place(&mut f, Hearth);
            f.inventory.add(Coal, 1);
            f.inventory.add(RawCopper, 2);
            apply(&mut f, Command::AutoFeed(port)).unwrap();
            for _ in 0..=Recipe::Copper.seconds() * HZ {
                f.tick();
            }
            f.set_paused(port.id, paused).unwrap();
            let fraction = f.stations[&port.id].fraction();
            assert!(fraction > 0.);
            apply(
                &mut f,
                Command::TakeOutput {
                    port,
                    item: Copper,
                    count: 1,
                },
            )
            .unwrap();
            let s = &f.stations[&port.id];
            assert_eq!(s.paused, paused);
            assert_eq!(s.fraction(), fraction);
            assert_eq!(s.input.get(RawCopper), 1);
            assert_eq!(f.inventory.get(Copper), 1);
        }
    }

    #[test]
    fn mixed_crate_warns_only_for_items_that_can_carry_delivery_credit() {
        let mut f = Factory::default();
        let port = place(&mut f, Crate);
        for (item, detail) in [
            (Stone, "Take one from this stack"),
            (Coil, "Coil pickup can void delivery credit"),
            (RawIron, "Ore pickup can void delivery credit"),
        ] {
            f.inventory.add(item, 1);
            apply(&mut f, insert(port, item, Quantity::One)).unwrap();
            let view = panel(&f, Some(port.id)).unwrap();
            assert!(view.rows.iter().any(|r| r.item == Some(item)
                && r.hint.as_deref() == Some(detail)
                && !r.buttons.is_empty()));
        }
    }

    #[test]
    fn research_cancellation_is_exclusive_to_the_research_panel() {
        let mut f = Factory::default();
        place(&mut f, Workbench);
        let port = place(&mut f, ResearchBench);
        f.progress.copper_trial = true;
        f.inventory.add(RedSample, 2);
        apply(&mut f, insert(port, RedSample, Quantity::Max)).unwrap();
        f.study(port.id, Study::BasicMechanics).unwrap();
        let before = f.clone();
        assert!(
            apply(
                &mut f,
                Command::ReturnInputs {
                    port,
                    steps_running: 0
                }
            )
            .is_err()
        );
        assert!(apply(&mut f, Command::AutoFeed(port)).is_err());
        assert_eq!(f, before);
    }
}
