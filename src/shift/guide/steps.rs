//! Read the current workshop, including loaded stock, without advancing it.
//! Only the simulation can certify that two collected ingots came from one ore.
use super::*;
use crate::shift::hands::Tool;
use Destination::{Resource, Station, Unit};
use solfall_sim::{
    Bill, Factory, LinkKind, Recipe, Station as Machine,
    StationKind::{Boiler, Crusher, Hearth, Workbench},
    StationState,
};

fn bill(f: &Factory, items: Bill, batches: u32) -> Vec<Cost> {
    items
        .iter()
        .map(|&(item, n)| Cost {
            item,
            have: f.inventory.get(item),
            need: n * batches,
        })
        .collect()
}

fn missing(costs: &[Cost]) -> Option<(Item, u32)> {
    costs
        .iter()
        .find(|c| c.have < c.need)
        .map(|c| (c.item, c.need - c.have))
}

fn pick(field: &Field) -> Entry {
    let f = &field.works.factory;
    let mut costs = bill(f, Recipe::Pick.inputs(), 1);
    costs.sort_by_key(|c| c.item != Item::Wood);
    let done = f.inventory.get(Item::Pick) > 0 || f.inventory.get(Item::IronPick) > 0;
    let layout = &field.pack.layout;
    let action = if let Some(item @ (Item::Pick | Item::IronPick)) = layout.held() {
        format!(
            "{} ready · {} uses left",
            item.name(),
            item.durability() - layout.wear(layout.hand())
        )
    } else if let Some(blocker) = Tool::Pick.equip_blocker(field) {
        blocker.into()
    } else if Tool::Pick.hotbar(field).is_some() {
        "Select a pick on your hotbar before mining.".into()
    } else if done {
        "Aim at a seam and press T to equip your pick.".into()
    } else if let Some(item) = field.locked_ingredient(Recipe::Pick.inputs(), 1) {
        Field::unlock_hint(item)
    } else {
        match missing(&costs) {
            Some((Item::Wood, n)) => format!("Gather {n} more wood from fallen branches."),
            Some((Item::Stone, n)) => format!("Gather {n} more stone from loose rocks."),
            Some((_, n)) => format!("Gather {n} more fiber from tall grass."),
            None => "Press V for Crafting, H for hand tools, then 1 for a stone pick.".into(),
        }
    };
    let mut targets = Vec::new();
    for short in [true, false] {
        targets.extend(
            costs
                .iter()
                .filter(|c| (c.have < c.need) == short)
                .map(|c| Resource(c.item)),
        );
    }
    Entry {
        title: "Stone pick",
        action,
        done,
        costs,
        targets,
        detail: "Left click gathers · E opens the pack · V opens Crafting".into(),
    }
}

fn needs_pick(item: Item) -> bool {
    matches!(
        item,
        Item::RawCopper | Item::RawTin | Item::RawIron | Item::Coal
    )
}

fn station(f: &Factory, kind: StationKind) -> Option<&Machine> {
    f.stations.values().find(|s| s.kind == kind)
}

fn build(field: &Field, kind: StationKind) -> Entry {
    let f = &field.works.factory;
    let existing = if kind.is_bench() {
        f.stations.values().find(|s| s.kind.supports_bench(kind))
    } else {
        station(f, kind)
    };
    // Preserve a working hearth to smelt the two crushed halves.
    let spare = if kind == Boiler
        && f.stations
            .values()
            .filter(|s| s.kind == Hearth)
            .nth(1)
            .is_some()
    {
        f.stations
            .values()
            .filter(|s| s.kind == Hearth && s.fraction() == 0.)
            .min_by_key(|s| (!s.input.is_empty(), !s.output.is_empty(), s.smelts_left()))
    } else {
        None
    };
    let price = if spare.is_some() {
        kind.upgrade_cost()
    } else {
        kind.cost()
    };
    let costs = bill(f, price, 1);
    let (detail, shortcut) = match kind {
        Workbench => (
            "Open Crafting with V near the bench and choose Workbench.",
            1,
        ),
        Hearth => (
            "Fuel it with coal, charcoal or wood. Keep a hearth for the copper trial.",
            2,
        ),
        Boiler => (
            "Keep a hearth for smelting. Build the boiler near a clear crusher site.",
            3,
        ),
        Crusher => ("A short run to the boiler saves bronze pipe.", 4),
        _ => unreachable!("only starter stations"),
    };
    let (action, targets) = if existing.is_some() {
        (
            format!(
                "{} installed. Aim at it and press I to inspect.",
                kind.name()
            ),
            vec![Station(kind)],
        )
    } else if let Some((item, n)) = missing(&costs) {
        if let Some(stock) = collect(f, item) {
            stock
        } else if let Some(part) = [Recipe::Casing, Recipe::Gear, Recipe::Valve]
            .into_iter()
            .find(|r| r.output().0 == item)
        {
            let tier = StationKind::MechanicalBench;
            if let Some(bench) = f.stations.values().find(|s| s.kind.supports_bench(tier)) {
                let action = match field.locked_ingredient(part.inputs(), n) {
                    Some(locked) => Field::unlock_hint(locked),
                    None => format!(
                        "Craft {n} × {} at the {}.",
                        item.name(),
                        bench.kind.name().to_lowercase()
                    ),
                };
                (action, vec![Unit(bench.id)])
            } else if f.inventory.get(Item::Plank) < 4 {
                let (wood, needed) = Recipe::Plank.inputs()[0];
                let planks = 4 - f.inventory.get(Item::Plank);
                let batches = planks.div_ceil(Recipe::Plank.output().1);
                let wood_due = batches * needed;
                if f.inventory.get(wood) < wood_due {
                    (
                        format!(
                            "Gather {} wood for a mechanical bench.",
                            wood_due - f.inventory.get(wood)
                        ),
                        vec![Resource(wood)],
                    )
                } else if let Some(locked) =
                    field.locked_ingredient(Recipe::Plank.inputs(), batches)
                {
                    (Field::unlock_hint(locked), vec![])
                } else {
                    (
                        format!("Make {planks} planks at the workbench for a mechanical bench."),
                        vec![Station(Workbench)],
                    )
                }
            } else if f.inventory.get(Item::Stone) < 2 {
                (
                    format!(
                        "Gather {} more stone for the mechanical bench.",
                        2 - f.inventory.get(Item::Stone)
                    ),
                    vec![Resource(Item::Stone)],
                )
            } else if let Some(locked) = field.locked_ingredient(tier.cost(), 1) {
                (Field::unlock_hint(locked), vec![])
            } else {
                (
                    "B · Place a mechanical bench to make steam parts.".into(),
                    vec![],
                )
            }
        } else if item == Item::Bronze {
            (
                format!("Cast {n} more bronze at the hearth."),
                vec![Station(Hearth), Station(Workbench)],
            )
        } else {
            (
                format!(
                    "Gather {n} more {} for the {}.",
                    item.name().to_lowercase(),
                    kind.name().to_lowercase()
                ),
                vec![Resource(item)],
            )
        }
    } else if let Some(item) = field.locked_ingredient(price, 1) {
        (Field::unlock_hint(item), vec![])
    } else if let Some(s) = spare {
        (
            "B then 3 · Aim at the spare hearth and press E to retrofit.".into(),
            vec![Unit(s.id)],
        )
    } else {
        (
            format!("B then {shortcut} · Aim at clear ground and press E to place."),
            vec![],
        )
    };
    Entry {
        title: kind.name(),
        action,
        detail: detail.into(),
        costs,
        targets,
        done: existing.is_some(),
    }
}

fn loaded(f: &Factory, item: Item) -> u32 {
    f.stations
        .values()
        .filter(|s| s.kind == Hearth)
        .fold(f.inventory.get(item), |n, s| {
            n.saturating_add(s.input.get(item))
        })
}

fn available(f: &Factory, item: Item) -> u32 {
    f.stations.values().fold(f.inventory.get(item), |n, s| {
        n.saturating_add(s.output.get(item))
    })
}

fn collect(f: &Factory, item: Item) -> Option<(String, Vec<Destination>)> {
    let s = f.stations.values().find(|s| s.output.get(item) > 0)?;
    Some((
        if s.kind.staging() {
            format!("Use the {} in storage.", item.name().to_lowercase())
        } else if f.progress.collected_output {
            match item {
                Item::Copper | Item::Tin => {
                    "Bring copper and tin to the bench for bronze blend.".into()
                }
                Item::CrushedCopper => "Smelt both crushed pieces together at a hearth.".into(),
                Item::Bronze => "Use cast bronze to make steam components.".into(),
                Item::Iron => "Make a water pail at the workbench.".into(),
                _ => format!(
                    "Use {} from the {}.",
                    item.name().to_lowercase(),
                    s.kind.name().to_lowercase()
                ),
            }
        } else {
            format!(
                "Right-click the {} · Shift-click Output to take a stack.",
                s.kind.name().to_lowercase()
            )
        },
        vec![Unit(s.id)],
    ))
}

fn stopped(s: &Machine) -> Option<&'static str> {
    if s.paused {
        Some("P · Resume this machine.")
    } else if s.blocked_vent {
        Some(crate::shift::vents::fix(s.kind))
    } else {
        None
    }
}

// The panel changes the return button when a paused batch has progress.
fn recover_inputs(s: &Machine) -> String {
    let name = s.kind.name().to_lowercase();
    if s.fraction() == 0. {
        format!("Open the {name} and click Return inputs.")
    } else if s.paused {
        format!("Click Cancel batch at the {name} to return the inputs.")
    } else {
        format!("Pause the {name}, then click Cancel batch to return the inputs.")
    }
}

pub(super) fn smelt(field: &Field, title: &'static str, r: Recipe, goal: u32) -> Entry {
    let f = &field.works.factory;
    let (product, yield_count) = r.output();
    let (item, qty) = r.inputs()[0];
    let trial = r == Recipe::SmeltCrushed;
    let matching_piece = trial && f.progress.other_half(&f.inventory, item);
    let pack = if trial { 0 } else { f.inventory.get(product) };
    let ready = if trial { 0 } else { available(f, product) };
    let need = goal.saturating_sub(ready).div_ceil(yield_count) * qty;
    let have = loaded(f, item);
    let hearth = f
        .stations
        .values()
        .filter(|s| s.kind == Hearth)
        .max_by_key(|s| {
            (
                !matching_piece && s.input.get(item) > 0,
                stopped(s).is_none(),
                s.fraction() == 0.,
                s.input.get(item) == 0,
                s.recipe == Some(r),
            )
        });
    let mut entry = Entry {
        title,
        done: pack >= goal,
        action: format!("{} supplied.", product.name()),
        detail: format!(
            "{} · {} s each · Right-click for materials and output",
            r.name(),
            r.seconds()
        ),
        costs: vec![
            Cost {
                item: product,
                have: pack,
                need: goal,
            },
            Cost { item, have, need },
        ],
        targets: vec![Station(Hearth)],
    };
    if trial {
        entry.costs.remove(0);
    }
    if entry.done {
        return entry;
    }
    if !trial && let Some((action, targets)) = collect(f, product) {
        entry.action = action;
        entry.targets = targets;
        return entry;
    }
    let Some(s) = hearth else {
        // Converting the only hearth into a boiler can leave a crushed pair
        // without a furnace. Check the rebuild bill before suggesting B.
        return Entry {
            title,
            ..build(field, Hearth)
        };
    };
    entry.targets = vec![Unit(s.id)];
    let fuel = solfall_sim::FUELS;
    let fueled = s.smelts_left() > 0 || fuel.iter().any(|&i| s.input.get(i) > 0);
    let stocked = fuel.iter().any(|&i| f.inventory.get(i) > 0);
    if have == 0 {
        if let Some((action, targets)) = collect(f, item) {
            entry.action = action;
            entry.targets = targets;
        } else if r == Recipe::Bronze {
            entry.action = "Open Crafting near the bench and choose Bronze blend.".into();
            entry.targets.insert(0, Station(Workbench));
        } else if r == Recipe::SmeltCrushed {
            entry.action = "Smelt both crushed pieces from the same ore.".into();
            entry.targets.insert(0, Station(Crusher));
        } else {
            entry.action = match item {
                Item::RawCopper => format!(
                    "Mine {need} copper ore from green seams. Save one extra for the crusher."
                ),
                Item::RawTin => format!("Mine {need} tin ore from the pale spikes on gray rock."),
                _ => format!("Mine {need} iron ore from the rust-red seams."),
            };
            entry.targets.insert(0, Resource(item));
        }
    } else if s.recipe != Some(r) && s.fraction() > 0. {
        entry.action = recover_inputs(s);
        entry.detail = format!("Or finish this batch first. Then choose {}.", r.name());
    } else if let Some(reason) = stopped(s) {
        entry.action = reason.into();
    } else if f.station_state(s.id) == StationState::OutputFull {
        entry.action = "The hearth output tray is full.".into();
    } else if (s.input.get(item) == 0 || (matching_piece && s.space(item) > 0))
        && field.locked_ingredient(r.inputs(), 1).is_some()
    {
        entry.action = Field::unlock_hint(item);
    } else if !fueled && field.fuel_locked() {
        entry.action = "Tab · Unlock some fuel with L".into();
    } else if !fueled && !stocked {
        entry.action = "Gather coal or wood, then add fuel in the hearth panel.".into();
        entry.targets = vec![Resource(Item::Coal), Resource(Item::Wood), Unit(s.id)];
        if f.inventory.get(Item::Pick) == 0 && f.inventory.get(Item::IronPick) == 0 {
            entry.targets.swap(0, 1)
        }
    } else if matching_piece {
        // A partially filled hearth can hold pieces from a different ore.
        // Load the rest explicitly even if two other pieces are already queued.
        entry.action = if s.recipe != Some(r) {
            format!(
                "Select {} at the hearth, then add the other piece.",
                r.name()
            )
        } else if s.space(item) == 0 && !fueled {
            "Add fuel first, then add the other piece when there is room.".into()
        } else if s.space(item) == 0 {
            "Wait for room in the hearth, then add the other piece.".into()
        } else {
            "Load the remaining crushed copper at the hearth.".into()
        };
    } else if s.input.get(item) > 0 && fueled {
        let seconds = ((1. - s.fraction()) * s.seconds() as f32).ceil() as u32;
        entry.action = format!("{} loaded · Next in {}s", s.input.get(item), seconds.max(1));
    } else if s.recipe != Some(r) {
        entry.action = format!("Click the hearth recipe name and choose {}.", r.name());
    } else {
        entry.action = "Right-click the hearth and load the workshop batch.".into();
    }
    if needs_pick(item) && !entry.targets.contains(&Resource(item)) {
        entry.targets.push(Resource(item));
    }
    entry
}

// The unfinished utility line determines how much bronze is still useful.
// A built machine has already paid its bill. An unplaced route budgets one
// batch of pipe until both station tiles give an exact route length.
struct Steam<'a> {
    boiler: Option<&'a Machine>,
    crusher: Option<&'a Machine>,
    sections: u32,
}

impl<'a> Steam<'a> {
    fn read(f: &'a Factory) -> Self {
        if let Some(link) = f
            .links
            .iter()
            .filter(|l| l.kind == LinkKind::Steam && f.stations[&l.to].kind == Crusher)
            .min_by_key(|l| f.stations[&l.to].input.get(Item::RawCopper) == 0)
        {
            return Self {
                boiler: f.stations.get(&link.from),
                crusher: f.stations.get(&link.to),
                sections: 0,
            };
        }
        let boiler = station(f, Boiler);
        let crusher = station(f, Crusher);
        let sections = boiler
            .zip(crusher)
            .and_then(|(b, c)| f.link_cost(b.id, c.id, LinkKind::Steam).ok())
            .map_or(1, |(_, n)| n);
        Self {
            boiler,
            crusher,
            sections,
        }
    }

    fn pipe_batches(&self, f: &Factory) -> u32 {
        self.sections
            .saturating_sub(f.inventory.get(Item::Pipe))
            .div_ceil(Recipe::Pipe.output().1)
    }

    fn bronze(&self, f: &Factory) -> u32 {
        let count = |items: Bill, item: Item| {
            items
                .iter()
                .find(|(i, _)| *i == item)
                .map_or(0, |&(_, n)| n)
        };
        // Two stations can require the same casing. Subtract stock from
        // the combined bill once, and never charge for installed hardware.
        let mut due = self.pipe_batches(f) * count(Recipe::Pipe.inputs(), Item::Bronze);
        for part in [Recipe::Casing, Recipe::Gear, Recipe::Valve] {
            let (item, batch) = part.output();
            let mut required: u32 = 0;
            if self.boiler.is_none() {
                required += count(Boiler.cost(), item);
            }
            if self.crusher.is_none() {
                required += count(Crusher.cost(), item);
            }
            due += required
                .saturating_sub(f.inventory.get(item))
                .div_ceil(batch)
                * count(part.inputs(), Item::Bronze);
        }
        due
    }

    fn metal(&self, f: &Factory) -> (u32, u32) {
        let needed = self.bronze(f);
        let (blend, size) = Recipe::BronzeBlend.output();
        let supplied = available(f, Item::Bronze).saturating_add(loaded(f, blend));
        let batches = needed.saturating_sub(supplied).div_ceil(size);
        // Cast the rest of the last blend too (normally two for research),
        // without sending a player who already paid for steam back for more.
        let cast = needed.max(supplied.min(needed.next_multiple_of(size)));
        (cast, batches)
    }

    fn boiler_step(&self, field: &Field) -> Entry {
        let f = &field.works.factory;
        let Some(s) = self.boiler else {
            return build(field, Boiler);
        };
        let (state, status) = f.status_detail(s.id);
        let mut e = Entry {
            title: Boiler.name(),
            action: status,
            detail: "Add water and fuel in the boiler panel. Build the crusher while it heats."
                .into(),
            costs: vec![],
            targets: vec![Unit(s.id)],
            done: matches!(
                state,
                StationState::Running | StationState::Ready | StationState::Warming
            ),
        };
        if let Some(reason) = stopped(s) {
            e.action = reason.into();
        } else if state == StationState::NeedsService {
            if s.water_litres() == 0. {
                let water = f.inventory.get(Item::Water);
                e.costs.push(Cost {
                    item: Item::Water,
                    have: water,
                    need: 1,
                });
                e.action = if water == 0 && f.inventory.get(Item::Pail) == 0 {
                    e.targets.insert(0, Station(Workbench));
                    "Craft a water pail at a bench, then left-click the river.".into()
                } else if water == 0 {
                    e.targets.insert(0, Resource(Item::Water));
                    FILL_PAIL.into()
                } else if field.spendable(Item::Water) == 0 {
                    Field::unlock_hint(Item::Water)
                } else {
                    "Right-click the boiler and click Add 1 litre.".into()
                };
                e.detail =
                    "One litre is enough for the first run. Add fuel to start heating.".into();
            } else {
                e.action = if let Some(item) = solfall_sim::FUELS
                    .into_iter()
                    .find(|&i| field.spendable(i) > 0)
                {
                    format!(
                        "Right-click the boiler and click {} to add fuel.",
                        item.name()
                    )
                } else if field.fuel_locked() {
                    "Tab · Unlock some fuel with L".into()
                } else {
                    // Wood works even after the last pick breaks.
                    e.targets = vec![Resource(Item::Wood), Resource(Item::Coal), Unit(s.id)];
                    "Gather fallen wood or mine coal for the boiler.".into()
                };
                e.detail = if s.hot() {
                    "Add coal, charcoal or wood to keep steam flowing."
                } else {
                    "Allow 1 coal, 2 charcoal or 3 wood for a cold start and one crusher run."
                }
                .into();
            }
        }
        e
    }

    fn pipe_step(&self, field: &Field) -> Entry {
        let f = &field.works.factory;
        let batches = self.pipe_batches(f);
        let mut e = Entry {
            title: "Steam pipe",
            action: "Place the boiler and crusher close together before routing steam.".into(),
            detail: format!(
                "Crafting · Workbench · Bronze pipe makes {} sections.",
                Recipe::Pipe.output().1
            ),
            costs: bill(f, Recipe::Pipe.inputs(), batches),
            targets: vec![Station(Workbench)],
            done: self.sections == 0,
        };
        let Some((b, c)) = self.boiler.zip(self.crusher) else {
            return e;
        };
        if e.done {
            e.action = "Steam connected. Aim at the crusher and press I to inspect.".into();
            e.targets = vec![Unit(c.id), Unit(b.id)];
        } else {
            let n = f.inventory.get(Item::Pipe);
            e.costs.insert(
                0,
                Cost {
                    item: Item::Pipe,
                    have: n,
                    need: self.sections,
                },
            );
            if let Some((_, need)) = missing(&e.costs[1..]) {
                e.action = format!("Cast {need} more bronze at a hearth for the steam line.");
                e.targets.insert(0, Station(Hearth));
            } else if let Some(item) = field.locked_ingredient(Recipe::Pipe.inputs(), batches) {
                e.action = Field::unlock_hint(item);
            } else if batches > 0 {
                e.action = format!(
                    "Make {} pipe sections at the workbench for this run.",
                    batches * Recipe::Pipe.output().1
                );
            } else if field.spendable(Item::Pipe) < self.sections {
                e.action = Field::unlock_hint(Item::Pipe);
            } else {
                e.action = "X at the boiler · Aim at the crusher and press E to connect.".into();
                e.detail = "Use [ ] to select Steam pipe if a different service is shown.".into();
                e.targets = vec![Unit(b.id), Unit(c.id)];
            }
        }
        e
    }

    fn trial(&self, field: &Field) -> Entry {
        let f = &field.works.factory;
        let r = Recipe::CrushedCopper;
        let (crushed, qty) = r.output();
        let (ore, n) = r.inputs()[0];
        let mut e = Entry {
            title: "Double copper",
            action: "Place a steam crusher with B then 4 and connect the boiler.".into(),
            detail: format!(
                "{n} ore gives {qty} crushed copper. Smelt both and collect both ingots."
            ),
            costs: bill(f, r.inputs(), 1),
            targets: vec![Station(Crusher), Resource(ore)],
            done: f.progress.copper_trial,
        };
        if e.done {
            e.costs.clear();
            e.targets.clear();
            if f.is_demo() && f.progress.electric_plates > 0 {
                e.action = "You doubled copper and pressed your first electric plate.".into();
                e.detail = "Keep building. Select a manual slot with F7 and save with F6.".into();
            } else if let Some((kind, hint)) = crate::shift::interface::production_goal(&f.progress)
            {
                e.action = hint.into();
                e.detail = match kind {
                    StationKind::FirebrickFurnace => {
                        "Use one iron ingot and one charcoal for each steel ingot."
                    }
                    StationKind::Wiremill => "Connect steam and load a copper or tin ingot.",
                    _ => "Power the bender with a turbine. Hammered plates do not count.",
                }
                .into();
                e.targets.push(Station(kind));
            } else if let Some(bench) = station(f, StationKind::ResearchBench) {
                e.targets.push(Unit(bench.id));
                e.action = "Both ingots collected from one ore. Visit the research bench.".into();
                e.detail = if f.progress.order_active {
                    f.progress.order_hint()
                } else if f.progress.studies.is_empty() {
                    "Right-click the bench and click Research to see the samples."
                } else if f.is_demo() {
                    "Open the bench and choose Research to see the next study."
                } else {
                    "I at the bench   ·   Research and orders"
                }
                .into();
            } else {
                e.action =
                    "Both ingots collected from one ore. Build a research bench next.".into();
                e.detail = "B then 5 · Place the bench and open its research panel with I.".into();
            }
            return e;
        }
        if let Some(s) = trial_output(f) {
            e.action = "Bring both ingots from one crushed ore into your pack.".into();
            e.targets = vec![Unit(s.id)];
            e.costs.clear();
            return e;
        }
        let pieces = loaded(f, crushed);
        if pieces > 0 {
            return smelt(field, e.title, Recipe::SmeltCrushed, pieces.min(qty));
        }
        if let Some((action, targets)) = collect(f, crushed) {
            e.costs.clear();
            e.action = action;
            e.targets = targets;
            return e;
        }
        let Some(s) = self.crusher else { return e };
        let input = s.input.get(ore);
        e.costs[0].have = e.costs[0].have.saturating_add(input);
        e.targets = vec![Unit(s.id), Resource(ore)];
        if s.recipe != Some(r) && s.fraction() > 0. {
            e.action = recover_inputs(s);
            e.detail = "Or finish this batch first. Then choose Crush copper.".into();
        } else if let Some(reason) = stopped(s) {
            e.action = reason.into();
        } else if self.sections != 0 {
            e.action = "Connect the boiler with a steam pipe before starting the crusher.".into();
            e.targets.insert(0, Station(Boiler));
        } else if f.station_state(s.id) == StationState::OutputFull {
            e.action = "The crusher output tray is full.".into();
        } else if input == 0
            && let Some(other) = f
                .stations
                .values()
                .find(|m| m.kind == Crusher && m.input.get(ore) > 0)
        {
            e.action = recover_inputs(other);
            e.detail = "Move one ore from this crusher to the one connected to steam.".into();
            e.targets = vec![Unit(other.id), Unit(s.id)];
        } else if e.costs[0].have < n {
            if let Some((action, targets)) = collect(f, ore) {
                e.action = action;
                e.targets = targets;
            } else if let Some(hearth) = f
                .stations
                .values()
                .find(|m| m.kind == Hearth && m.input.get(ore) > 0)
            {
                e.action = recover_inputs(hearth);
                e.detail =
                    "Keep one ore out of the hearth and load it in the steam crusher.".into();
                e.targets = vec![Unit(hearth.id), Unit(s.id)];
            } else {
                e.action = "Mine one fresh copper ore. Keep it out of the hearth.".into();
                e.targets.swap(0, 1);
            }
        } else if input == 0 && field.spendable(ore) < n {
            e.action = Field::unlock_hint(ore);
        } else if s.recipe != Some(r) {
            e.action = "Click the crusher recipe name and choose Crush copper.".into();
        } else if input == 0 {
            e.action = "Add one copper ore in the crusher panel to get two pieces.".into();
        } else {
            e.action = f.status(s.id);
            if let Some(b) = self.boiler
                && matches!(f.station_state(s.id), StationState::NeedsService)
            {
                e.targets.insert(0, Unit(b.id));
            }
            e.detail = format!(
                "Crush one ore in {} s at full steam. Both pieces go to Output.",
                r.seconds()
            );
        }
        e
    }
}

const FILL_PAIL: &str = "Left-click river water to fill your pail.";

fn pail(field: &Field, steam: &Steam) -> Entry {
    let f = &field.works.factory;
    let filled =
        f.inventory.get(Item::Water) > 0 || steam.boiler.is_some_and(|s| s.water_litres() > 0.);
    let cost = Recipe::Pail.inputs();
    let (iron, n) = cost[0];
    let mut e = Entry {
        title: "Water pail",
        action: "Right-click a bench and craft Water pail.".into(),
        detail: "A pail holds 4 L. Keep it in your pack when you visit the river.".into(),
        costs: bill(f, cost, 1),
        targets: vec![Station(Workbench), Resource(Item::Water)],
        done: filled,
    };
    if filled || f.inventory.get(Item::Pail) > 0 {
        e.action = if filled {
            "Use water and fuel together to heat the boiler."
        } else {
            FILL_PAIL
        }
        .into();
        e.detail = "Track River water to find a bank. You can leave the pail in your pack.".into();
        e.costs.clear();
        e.targets = vec![Resource(Item::Water)];
        if let Some(boiler) = steam.boiler {
            e.targets.push(Unit(boiler.id));
        }
    } else if f.inventory.get(iron) < n {
        e = smelt(field, e.title, Recipe::Iron, n);
        e.detail = "Smelt iron at the hearth. Use the ingots for a pail at the workbench.".into();
    } else if let Some(item) = field.locked_ingredient(cost, 1) {
        e.action = Field::unlock_hint(item);
    }
    e
}

fn trial_output(f: &Factory) -> Option<&Machine> {
    f.stations.values().find(|s| s.output.has_trial_ingot())
}

pub(super) fn trial_in_shop(f: &Factory) -> bool {
    trial_output(f).is_some()
        || available(f, Item::CrushedCopper) > 0
        || loaded(f, Item::CrushedCopper) > 0
}

/// Signals from the workshop take priority over replacing a worn-out pick.
/// In particular, cooling the boiler cannot undo work that already left it.
pub(super) fn goal(field: &Field, list: &[Entry]) -> usize {
    let f = &field.works.factory;
    let trial = list.len().saturating_sub(1);
    if f.progress.copper_trial || trial_in_shop(f) || receipt::pile(field).is_some() {
        return trial;
    }
    let first = list.iter().position(|e| !e.done).unwrap_or(trial);
    if first == 0
        && !f.stations.is_empty()
        && let Some((i, e)) = list.iter().enumerate().skip(1).find(|(_, e)| !e.done)
        && !matches!(e.targets.first(),Some(Resource(item)) if needs_pick(*item))
    {
        return i;
    }
    first
}

/// Follow only the next unfinished workshop task. The other targets on a
/// guide page are alternatives for browsing, not necessarily things to fetch.
pub(super) fn instruction(field: &Field) -> Option<Instruction> {
    if field.works.factory.progress.copper_trial {
        return None;
    }
    let mut list = entries(field);
    let index = goal(field, &list);
    let mut step = list.swap_remove(index);
    if index == 0
        && missing(&step.costs).is_none()
        && field.locked_ingredient(Recipe::Pick.inputs(), 1).is_none()
    {
        step.action = "V then H then 1 · Craft your stone pick".into();
    } else if step.targets.first() == Some(&Resource(Item::Water)) {
        step.action = "J then Enter tracks the river · Left-click water to fill your pail.".into();
    } else if let Some(Resource(item)) = step.targets.first().copied()
        && needs_pick(item)
        && !matches!(field.pack.layout.held(), Some(Item::Pick | Item::IronPick))
    {
        use crate::shift::pack::layout::BAR;
        step.action = match Tool::Pick.hotbar(field) {
            Some(slot) => format!(
                "{} · Equip your pick to mine {}",
                (slot - BAR + 1) % 10,
                item.name().to_lowercase()
            ),
            None => Tool::Pick
                .equip_blocker(field)
                .unwrap_or("Aim at the seam and press T to equip your pick")
                .into(),
        };
    }
    let mut heading = format!("{:02}   {}", index + 1, step.title.to_uppercase());
    // Count collected ingots separately from loaded ore and finished output.
    if let Some(c) = step.costs.first()
        && matches!(c.item, Item::Copper | Item::Tin)
        && matches!(step.targets.first(), Some(Unit(_) | Resource(_)))
    {
        heading.push_str(&format!("   {}/{}", c.have, c.need));
    }
    Some(Instruction {
        heading,
        action: step.action,
    })
}

/// Work still owed by this station, including any of its own queued inputs.
/// The preview and the key press both use the same bill as Follow steps.
pub(in crate::shift) fn batch_target(f: &Factory, s: &Machine, r: Recipe) -> Option<u32> {
    if f.progress.copper_trial {
        return None;
    }
    let item = r.inputs().first()?.0;
    let queued_elsewhere = || {
        f.stations
            .values()
            .filter(|other| other.kind == s.kind && other.id != s.id)
            .map(|other| other.input.get(item))
            .fold(0, u32::saturating_add)
    };
    let (product, size) = r.output();
    let due = match r {
        Recipe::BronzeBlend => return Some(Steam::read(f).metal(f).1),
        Recipe::Copper | Recipe::Tin => {
            let batches = Steam::read(f).metal(f).1;
            let (_, n) = Recipe::BronzeBlend
                .inputs()
                .iter()
                .find(|(i, _)| *i == product)?;
            batches * n
        }
        Recipe::Bronze => Steam::read(f).metal(f).0,
        Recipe::Iron => {
            if f.inventory.get(Item::Pail) > 0
                || f.inventory.get(Item::Water) > 0
                || Steam::read(f).boiler.is_some_and(|b| b.water_litres() > 0.)
            {
                return Some(0);
            }
            Recipe::Pail.inputs()[0].1
        }
        Recipe::CrushedCopper => {
            return Some(u32::from(
                queued_elsewhere() == 0
                    && loaded(f, product) == 0
                    && available(f, product) == 0
                    && trial_output(f).is_none(),
            ));
        }
        Recipe::SmeltCrushed => {
            return Some(
                Recipe::CrushedCopper
                    .output()
                    .1
                    .saturating_sub(queued_elsewhere()),
            );
        }
        _ => return None,
    };
    Some(
        due.saturating_sub(available(f, product))
            .div_ceil(size)
            .saturating_sub(queued_elsewhere()),
    )
}

pub(super) fn entries(field: &Field) -> Vec<Entry> {
    let f = &field.works.factory;
    let steam = Steam::read(f);
    let (bronze, batches) = steam.metal(f);
    let r = Recipe::BronzeBlend;
    let qty = r.output().1;
    let costs = bill(f, r.inputs(), batches);
    let goal = |item| costs.iter().find(|c| c.item == item).map_or(0, |c| c.need);
    let copper = smelt(field, "Smelt copper", Recipe::Copper, goal(Item::Copper));
    let tin = smelt(field, "Smelt tin", Recipe::Tin, goal(Item::Tin));
    let mut mix = Entry {
        title: "Bronze blend",
        action: format!(
            "Craft {} bronze blend near the workbench with V.",
            batches * qty
        ),
        detail: format!(
            "Make {} blend for the line. Cast it at a hearth to make bronze.",
            batches * qty
        ),
        costs,
        targets: vec![Station(Workbench)],
        done: batches == 0,
    };
    if mix.done {
        mix.action = "Enough blend for the steam line.".into();
        mix.detail = "Cast one blend at the hearth for each bronze ingot.".into();
    } else if let Some((item, n)) = missing(&mix.costs) {
        mix.action = format!(
            "You need {n} more {} from a hearth.",
            item.name().to_lowercase()
        );
        mix.targets.insert(0, Station(Hearth));
    } else if let Some(item) = field.locked_ingredient(r.inputs(), batches) {
        mix.action = Field::unlock_hint(item);
    }
    let mut list = vec![
        pick(field),
        build(field, Workbench),
        build(field, Hearth),
        copper,
        tin,
        mix,
        smelt(field, "Cast bronze", Recipe::Bronze, bronze),
        pail(field, &steam),
        steam.boiler_step(field),
        build(field, Crusher),
        steam.pipe_step(field),
        receipt::update_entry(field, steam.trial(field)),
    ];
    for e in &mut list {
        // A completed production trial survives dismantling and spending the goods.
        if f.progress.copper_trial && !e.done {
            e.action = "Copper trial complete. Reuse these steps to expand the workshop.".into();
            e.done = true;
        }
        e.costs.retain(|c| !e.done && c.need > 0);
    }
    list
}

#[cfg(test)]
mod tests {
    use super::*;
    use solfall_sim::{HZ, Tile};

    fn next(field: &Field) -> Entry {
        let list = entries(field);
        for page in &list {
            assert!(page.title.chars().count() <= 20);
            assert!(page.action.chars().count() <= 80, "{}", page.action);
            assert!(page.detail.chars().count() <= 80, "{}", page.detail);
            assert!(page.costs.len() <= 4);
        }
        list[goal(field, &list)].clone()
    }

    fn make_parts(f: &mut Factory, crushers: u32) {
        f.inventory.add(Item::Stone, 2);
        f.inventory.add(Item::Plank, 4);
        f.place(
            solfall_sim::StationKind::MechanicalBench,
            Tile::new(-6, 0, 0),
        )
        .unwrap();
        f.craft(Recipe::Casing, 1 + crushers).unwrap();
        f.craft(Recipe::Gear, crushers * 2).unwrap();
        f.craft(Recipe::Valve, 1).unwrap();
    }

    fn trial_step(field: &Field) -> Entry {
        Steam::read(&field.works.factory).trial(field)
    }

    fn workshop() -> (Field, Id) {
        let mut field = Field::default();
        let f = &mut field.works.factory;
        for (item, n) in [(Item::Wood, 6), (Item::Fiber, 1), (Item::Stone, 21)] {
            f.inventory.add(item, n);
        }
        f.craft(Recipe::Pick, 1).unwrap();
        f.place(Workbench, Tile::new(-4, 0, 0)).unwrap();
        let id = f.place(Hearth, Tile::new(0, 0, 0)).unwrap();
        (field, id)
    }

    fn tick(f: &mut Factory, seconds: u32) {
        for _ in 0..seconds * HZ {
            f.tick()
        }
    }

    fn toggle_lock(field: &mut Field, item: Item) {
        let layout = &mut field.pack.layout;
        layout.reconcile(&field.works.factory.inventory);
        layout.toggle_lock(layout.find(item).unwrap());
    }

    #[test]
    fn locked_supplies_for_a_mechanical_bench_and_its_parts_have_a_way_out() {
        let (mut field, _) = workshop();
        field.works.factory.inventory.add(Item::Wood, 1);
        toggle_lock(&mut field, Item::Wood);
        assert!(build(&field, Boiler).action.contains("Unlock Wood"));
        toggle_lock(&mut field, Item::Wood);
        let f = &mut field.works.factory;
        f.craft(Recipe::Plank, 1).unwrap();
        f.place(StationKind::MechanicalBench, Tile::new(-6, 0, 0))
            .unwrap();
        f.inventory.add(Item::Bronze, 4);
        toggle_lock(&mut field, Item::Bronze);
        assert!(build(&field, Boiler).action.contains("Unlock Bronze"));
        toggle_lock(&mut field, Item::Bronze);
        assert!(build(&field, Boiler).action.contains("casing"));
    }

    #[test]
    fn wrong_recipe_names_the_current_recovery_button_before_and_after_pausing() {
        let (mut field, id) = workshop();
        let f = &mut field.works.factory;
        for item in [Item::RawCopper, Item::RawTin, Item::Coal] {
            f.inventory.add(item, 1);
        }
        f.insert(id, Item::RawTin, 1).unwrap();
        f.insert(id, Item::Coal, 1).unwrap();
        tick(f, 1);
        assert!(next(&field).action.starts_with("Pause the hearth"));
        field.works.factory.set_paused(id, true).unwrap();
        assert!(next(&field).action.starts_with("Click Cancel batch"));
        field.works.factory.unload(id).unwrap();
        assert!(next(&field).action.contains("Resume"));
        field.works.factory.set_paused(id, false).unwrap();
        assert!(next(&field).action.contains("choose Smelt copper ore"));
    }

    #[test]
    fn a_single_litre_and_each_fuel_option_can_run_the_first_crusher_batch() {
        for (fuel, units) in [(Item::Coal, 1), (Item::Charcoal, 2), (Item::Wood, 3)] {
            let (mut field, hearth) = workshop();
            let f = &mut field.works.factory;
            f.inventory.add(Item::Bronze, 16);
            make_parts(f, 1);
            let boiler = f.place(Boiler, Tile::new(3, 0, 0)).unwrap();
            let crusher = f.place(Crusher, Tile::new(4, 0, 0)).unwrap();
            f.craft(Recipe::Pipe, 1).unwrap();
            f.connect(boiler, crusher, LinkKind::Steam).unwrap();
            f.inventory.add(Item::Iron, 3);
            f.craft(Recipe::Pail, 1).unwrap();
            assert_eq!(next(&field).targets[0], Resource(Item::Water));
            assert!(instruction(&field).unwrap().action.contains("J then Enter"));
            field.water().unwrap();
            toggle_lock(&mut field, Item::Water);
            assert!(next(&field).action.contains("Unlock Water"));
            toggle_lock(&mut field, Item::Water);
            assert!(next(&field).action.contains("Add 1 litre"));
            field.works.factory.insert(boiler, Item::Water, 1).unwrap();
            assert_eq!(next(&field).targets[0], Resource(Item::Wood));
            field.works.factory.inventory.add(fuel, units);
            toggle_lock(&mut field, fuel);
            assert!(next(&field).action.contains("Unlock some fuel"));
            toggle_lock(&mut field, fuel);
            assert!(next(&field).action.contains(fuel.name()));
            field.works.factory.insert(boiler, fuel, units).unwrap();
            assert_eq!(next(&field).targets[0], Resource(Item::RawCopper));
            field.works.factory.inventory.add(Item::RawCopper, 1);
            toggle_lock(&mut field, Item::RawCopper);
            assert!(next(&field).action.contains("Unlock Copper ore"));
            toggle_lock(&mut field, Item::RawCopper);
            let f = &mut field.works.factory;
            f.insert(crusher, Item::RawCopper, 1).unwrap();
            let seconds = f.stations[&boiler].seconds() + Recipe::CrushedCopper.seconds();
            tick(f, seconds);
            assert_eq!(f.stations[&crusher].output.get(Item::CrushedCopper), 2);
            f.collect(crusher).unwrap();
            f.dismantle(hearth).unwrap();
            f.inventory.take(Item::Stone, 8);
            let step = next(&field);
            assert_eq!(step.title, "Double copper");
            assert!(step.action.contains("8 more stone"), "{}", step.action);
        }
    }

    #[test]
    fn first_pick_routes_to_missing_materials_in_order() {
        let mut field = Field::default();
        for (item, n) in [(Item::Wood, 2), (Item::Stone, 3), (Item::Fiber, 1)] {
            let e = next(&field);
            assert_eq!(e.title, "Stone pick");
            assert_eq!(e.targets[0], Resource(item));
            assert_eq!(missing(&e.costs), Some((item, n)));
            field.works.factory.inventory.add(item, n);
        }
        assert_eq!(
            next(&field).action,
            "Press V for Crafting, H for hand tools, then 1 for a stone pick."
        );
        field.works.factory.craft(Recipe::Pick, 1).unwrap();
        assert_eq!(next(&field).title, "Workbench");
        field.works.factory.inventory.add(Item::Wood, 4);
        field
            .works
            .factory
            .place(Workbench, Tile::default())
            .unwrap();
        assert_eq!(next(&field).title, "Hearth");
    }

    #[test]
    fn guidance_recovers_after_spending_supplies_or_building_out_of_order() {
        let mut field = Field::default();
        let f = &mut field.works.factory;
        for (item, n) in [(Item::Wood, 4), (Item::Fiber, 2), (Item::Stone, 11)] {
            f.inventory.add(item, n);
        }
        f.craft(Recipe::Hammer, 1).unwrap();
        assert!(instruction(&field).unwrap().action.contains("Craft"));
        field.works.factory.craft(Recipe::Pick, 1).unwrap();
        field.works.factory.place(Hearth, Tile::default()).unwrap();
        assert_eq!(next(&field).targets[0], Resource(Item::Wood));
        assert!(instruction(&field).unwrap().action.contains("4 more wood"));
        let f = &mut field.works.factory;
        f.inventory.add(Item::Wood, 4);
        f.place(Workbench, Tile::new(-4, 0, 0)).unwrap();
        assert_eq!(next(&field).targets[0], Resource(Item::RawCopper));
        field.works.factory.progress.copper_trial = true;
        assert_eq!(instruction(&field), None);
    }

    #[test]
    fn an_empty_locked_shortcut_is_not_a_spare_pick() {
        use crate::shift::{hands::Tool, pack::layout::BAR};
        let (mut field, _) = workshop();
        let l = &mut field.pack.layout;
        let bag = &mut field.works.factory.inventory;
        bag.add(Item::Pick, 1);
        l.reconcile(bag);
        l.equip(Item::Pick);
        l.toggle_lock(BAR);
        l.remove(BAR, 1);
        bag.take(Item::Pick, 1);
        let spare = l.find(Item::Pick).unwrap();
        l.damage(spare, 24);
        assert!(l.move_slot(spare, BAR + 9));
        assert!(instruction(&field).unwrap().action.starts_with("0 ·"));
        field.select_tool(Tool::Pick);
        assert_eq!(field.pack.layout.hand(), BAR + 9);
        assert_eq!(field.pack.layout.wear(BAR + 9), 24);
        assert_eq!(field.pack.layout.stock(BAR), None);
        assert!(instruction(&field).unwrap().action.starts_with("Mine"));
    }

    #[test]
    fn follow_steps_points_to_the_lock_instead_of_an_impossible_action() {
        let mut field = Field::default();
        for &(item, n) in Recipe::Pick.inputs() {
            field.works.factory.inventory.add(item, n);
        }
        let layout = &mut field.pack.layout;
        layout.reconcile(&field.works.factory.inventory);
        layout.toggle_lock(layout.find(Item::Fiber).unwrap());
        assert!(instruction(&field).unwrap().action.contains("Unlock Fiber"));

        let (mut field, id) = workshop();
        let layout = &mut field.pack.layout;
        layout.reconcile(&field.works.factory.inventory);
        let pick = layout.find(Item::Pick).unwrap();
        layout.toggle_lock(pick);
        assert!(instruction(&field).unwrap().action.contains("Unlock tool"));
        assert!(super::pick(&field).action.contains("Unlock tool"));
        let layout = &mut field.pack.layout;
        layout.toggle_lock(pick);
        layout.equip(Item::Pick);
        let bag = &mut field.works.factory.inventory;
        bag.add(Item::RawCopper, 1);
        bag.add(Item::Coal, 1);
        layout.reconcile(bag);
        let ore = layout.find(Item::RawCopper).unwrap();
        let coal = layout.find(Item::Coal).unwrap();
        layout.toggle_lock(ore);
        assert!(next(&field).action.contains("Unlock Copper ore"));
        field.pack.layout.toggle_lock(ore);
        field.pack.layout.toggle_lock(coal);
        assert!(next(&field).action.contains("Unlock some fuel"));
        field.works.factory.inventory.add(Item::Wood, 1);
        assert!(next(&field).action.contains("load the workshop batch"));
        field.works.factory.insert(id, Item::Wood, 1).unwrap();
        field.works.factory.insert(id, Item::RawCopper, 1).unwrap();
        assert!(next(&field).action.contains("Next in"));
    }

    #[test]
    fn output_lesson_retires_on_first_real_withdrawal_and_stays_retired_after_load() {
        for partial in [false, true] {
            let (mut field, id) = workshop();
            let f = &mut field.works.factory;
            assert!(f.collect(id).is_err());
            f.inventory.add(Item::Plank, 4);
            let storage = f
                .place(solfall_sim::StationKind::Crate, Tile::new(4, 0, 0))
                .unwrap();
            f.inventory.add(Item::RawCopper, 4);
            f.insert(storage, Item::RawCopper, 1).unwrap();
            f.collect(storage).unwrap();
            f.insert(id, Item::RawCopper, 4).unwrap();
            f.withdraw_one(id, Item::RawCopper).unwrap();
            f.inventory.add(Item::Coal, 1);
            f.insert(id, Item::Coal, 1).unwrap();
            tick(f, Recipe::Copper.seconds() * 2);
            assert!(!f.progress.collected_output);
            let (lesson, _) = collect(f, Item::Copper).unwrap();
            assert!(lesson.contains("Right-click"));
            if partial {
                f.withdraw_one(id, Item::Copper).unwrap();
            } else {
                f.collect(id).unwrap();
            }
            *f = serde_json::from_str(&serde_json::to_string(f).unwrap()).unwrap();
            assert!(f.progress.collected_output);
            tick(f, Recipe::Copper.seconds());
            let (status, _) = collect(f, Item::Copper).unwrap();
            assert!(!status.contains("ready"));
            assert!(!status.contains("Right-click"));
            let hud = crate::shift::interface::objective(&field);
            assert!(!hud.contains("ready") && !hud.contains("output"), "{hud}");
        }
    }

    #[test]
    fn loaded_ore_heat_credit_and_ready_ingots_are_distinct() {
        let (mut field, id) = workshop();
        let e = next(&field);
        assert_eq!(e.title, "Smelt copper");
        assert_eq!(e.targets[0], Resource(Item::RawCopper));
        assert_eq!(e.costs[0].need, 12);
        let f = &mut field.works.factory;
        f.inventory.add(Item::RawCopper, 12);
        f.insert(id, Item::RawCopper, 12).unwrap();
        assert_eq!(next(&field).targets[0], Resource(Item::Coal));
        let f = &mut field.works.factory;
        f.inventory.add(Item::Coal, 1);
        f.insert(id, Item::Coal, 1).unwrap();
        tick(f, 1);
        let running = next(&field);
        assert!(running.action.contains("Next in 4s"));
        assert!(!running.action.contains("Collect"));
        tick(&mut field.works.factory, Recipe::Copper.seconds() - 1);
        let e = next(&field);
        assert!(e.action.contains("Right-click"));
        assert_eq!(e.targets[0], Unit(id));
        assert_eq!(e.costs[0].have, 0);
        field.works.factory.collect(id).unwrap();
        let e = next(&field);
        assert_eq!(e.targets[0], Unit(id));
        assert_eq!(
            (e.costs[0].have, e.costs[1].have, e.costs[1].need),
            (1, 11, 11)
        );
        field.works.factory.set_paused(id, true).unwrap();
        assert!(next(&field).action.contains("Resume"));
        field.works.factory.inventory.take(Item::Pick, 1);
        assert_eq!(next(&field).title, "Smelt copper");
        assert!(entries(&field)[1].costs.is_empty());
    }

    #[test]
    fn distant_crusher_uses_actual_pipe_length_and_only_unpaid_batches() {
        let (mut field, _) = workshop();
        let f = &mut field.works.factory;
        f.inventory.add(Item::Bronze, 16);
        make_parts(f, 1);
        f.place(Boiler, Tile::new(3, 0, 0)).unwrap();
        f.place(Crusher, Tile::new(12, 0, 0)).unwrap();
        f.craft(Recipe::Pipe, 2).unwrap();
        let e = Steam::read(&field.works.factory).pipe_step(&field);
        assert_eq!(
            e.costs,
            vec![
                Cost {
                    item: Item::Pipe,
                    have: 8,
                    need: 9
                },
                Cost {
                    item: Item::Bronze,
                    have: 0,
                    need: 2
                }
            ]
        );
        assert_eq!(next(&field).costs[0].need, 3);
    }

    #[test]
    fn an_ore_in_a_disconnected_crusher_has_an_explicit_return_route() {
        let (mut field, _) = workshop();
        let f = &mut field.works.factory;
        f.inventory.add(Item::Bronze, 20);
        make_parts(f, 2);
        f.inventory.add(Item::Stone, 4);
        f.inventory.add(Item::RawCopper, 1);
        let boiler = f.place(Boiler, Tile::new(3, 0, 0)).unwrap();
        let linked = f.place(Crusher, Tile::new(4, 0, 0)).unwrap();
        let spare = f.place(Crusher, Tile::new(5, 0, 0)).unwrap();
        f.craft(Recipe::Pipe, 1).unwrap();
        f.connect(boiler, linked, LinkKind::Steam).unwrap();
        f.insert(spare, Item::RawCopper, 1).unwrap();
        let e = trial_step(&field);
        let f = &mut field.works.factory;
        assert_eq!(e.targets, vec![Unit(spare), Unit(linked)]);
        assert!(e.action.to_lowercase().contains("return"));
        let target = |f: &Factory| batch_target(f, &f.stations[&linked], Recipe::CrushedCopper);
        assert_eq!(target(f), Some(0));
        f.unload(spare).unwrap();
        assert_eq!(target(f), Some(1));
        assert!(trial_step(&field).action.contains("one copper ore"));
        let f = &mut field.works.factory;
        f.connect(boiler, spare, LinkKind::Steam).unwrap();
        f.insert(spare, Item::RawCopper, 1).unwrap();
        assert_eq!(Steam::read(f).crusher.unwrap().id, spare);
    }

    #[test]
    fn recovery_points_to_the_actual_stock_and_an_unfinished_crusher_job() {
        let (mut field, hearth) = workshop();
        let f = &mut field.works.factory;
        f.inventory.add(Item::Bronze, 16);
        make_parts(f, 1);
        f.inventory.add(Item::Plank, 4);
        let boiler = f.place(Boiler, Tile::new(3, 0, 0)).unwrap();
        let crusher = f.place(Crusher, Tile::new(4, 0, 0)).unwrap();
        let store = f.place(StationKind::Crate, Tile::new(5, 0, 0)).unwrap();
        f.craft(Recipe::Pipe, 1).unwrap();
        f.connect(boiler, crusher, LinkKind::Steam).unwrap();
        f.inventory.add(Item::RawCopper, 1);
        f.insert(hearth, Item::RawCopper, 1).unwrap();
        let e = trial_step(&field);
        let f = &mut field.works.factory;
        assert_eq!(e.targets[0], Unit(hearth));
        assert!(e.action.to_lowercase().contains("return"));
        f.unload(hearth).unwrap();
        f.insert(store, Item::RawCopper, 1).unwrap();
        let e = trial_step(&field);
        let f = &mut field.works.factory;
        assert_eq!(e.targets[0], Unit(store));
        assert_eq!(e.action, "Use the copper ore in storage.");
        f.select(crusher, Recipe::CoalDust).unwrap();
        f.inventory.add(Item::Coal, 2);
        f.insert(crusher, Item::Coal, 1).unwrap();
        f.insert(boiler, Item::Coal, 1).unwrap();
        f.inventory.add(Item::Water, 4);
        f.insert(boiler, Item::Water, 4).unwrap();
        let seconds = f.stations[&boiler].seconds() + 1;
        tick(f, seconds);
        let e = trial_step(&field);
        assert_eq!(e.targets[0], Unit(crusher));
        assert!(e.action.to_lowercase().contains("return"));
    }

    #[test]
    fn two_ingots_count_only_when_collected_from_the_same_crushed_ore() {
        let (mut field, hearth) = workshop();
        let f = &mut field.works.factory;
        let spare = f.place(Hearth, Tile::new(2, 0, 0)).unwrap();
        for (item, n) in [
            (Item::RawCopper, 13),
            (Item::RawTin, 4),
            (Item::RawIron, 3),
            (Item::Coal, 6),
        ] {
            f.inventory.add(item, n);
        }
        f.insert(hearth, Item::Coal, 5).unwrap();
        for (r, n, goal) in [
            (Recipe::Copper, 12, "Smelt tin"),
            (Recipe::Tin, 4, "Bronze blend"),
            (Recipe::Bronze, 16, "Water pail"),
            (Recipe::Iron, 3, "Water pail"),
        ] {
            let f = &mut field.works.factory;
            if r == Recipe::Bronze {
                f.craft(Recipe::BronzeBlend, 4).unwrap();
                assert_eq!(next(&field).title, "Cast bronze");
            }
            let f = &mut field.works.factory;
            f.select(hearth, r).unwrap();
            f.insert(hearth, r.inputs()[0].0, n).unwrap();
            tick(f, r.seconds() * n);
            f.collect(hearth).unwrap();
            assert_eq!(next(&field).title, goal);
        }
        field.works.factory.craft(Recipe::Pail, 1).unwrap();
        assert_eq!(next(&field).targets[0], Resource(Item::Water));
        field.water().unwrap();
        let boiler = next(&field);
        assert_eq!(boiler.title, "Boiler");
        assert_eq!(boiler.costs.len(), 2);
        assert!(boiler.action.contains("mechanical bench"));
        let f = &mut field.works.factory;
        make_parts(f, 1);
        f.upgrade(spare, Boiler).unwrap();
        f.auto_feed(spare).unwrap();
        assert_eq!(next(&field).title, "Steam crusher");
        let f = &mut field.works.factory;
        let crusher = f.place(Crusher, Tile::new(3, 0, 0)).unwrap();
        f.craft(Recipe::Pipe, 1).unwrap();
        f.connect(spare, crusher, LinkKind::Steam).unwrap();
        f.insert(crusher, Item::RawCopper, 1).unwrap();
        let seconds = f.stations[&spare].seconds() + Recipe::CrushedCopper.seconds();
        tick(f, seconds);
        assert_eq!(next(&field).targets[0], Unit(crusher));
        assert!(next(&field).costs.is_empty());
        let f = &mut field.works.factory;
        f.inventory.take(Item::Pick, 1);
        f.set_paused(spare, true).unwrap();
        assert_eq!(next(&field).title, "Double copper");
        let f = &mut field.works.factory;
        f.collect(crusher).unwrap();
        f.select(hearth, Recipe::SmeltCrushed).unwrap();
        f.insert(hearth, Item::CrushedCopper, 2).unwrap();
        for n in 1..=2 {
            tick(&mut field.works.factory, Recipe::SmeltCrushed.seconds());
            if n == 2 {
                field.works.factory.select(hearth, Recipe::Copper).unwrap();
            }
            assert_eq!(next(&field).title, "Double copper");
            assert!(!next(&field).action.contains("ready"));
            field.works.factory.collect(hearth).unwrap();
            assert_eq!(field.works.factory.progress.copper_trial, n == 2);
            if n == 1 {
                let e = next(&field);
                assert!(e.action.contains("Second piece"));
                assert!(e.detail.starts_with("1/2"));
                assert_eq!(e.targets, [Unit(hearth)]);
                field.works.factory.set_paused(hearth, true).unwrap();
                assert!(next(&field).action.contains("Resume"));
                check_other_hearth(&field.works.factory, hearth, spare, crusher);
                field.works.factory.set_paused(hearth, false).unwrap();
                field.works.factory.unload(hearth).unwrap();
                assert!(next(&field).detail.contains("in your pack"));
                field
                    .works
                    .factory
                    .insert(hearth, Item::CrushedCopper, 1)
                    .unwrap();
            }
        }
        assert!(entries(&field).iter().all(|e| e.done));
        let complete = next(&field);
        assert!(complete.costs.is_empty() && complete.targets.is_empty());
        assert!(complete.action.contains("Build a research bench"));

        let f = &mut field.works.factory;
        let kind = StationKind::ResearchBench;
        for &(item, count) in kind.cost() {
            f.inventory.add(item, count);
        }
        let bench = f.place(kind, Tile::new(8, 0, 0)).unwrap();
        let complete = next(&field);
        assert_eq!(complete.targets, [Unit(bench)]);
        assert!(complete.costs.is_empty());
        assert!(complete.action.contains("Visit the research bench"));
        field
            .works
            .factory
            .progress
            .studies
            .extend(solfall_sim::Study::ALL.iter().copied().take(4));
        let complete = next(&field);
        assert_eq!(complete.targets, [Station(StationKind::FirebrickFurnace)]);
        assert_eq!(complete.action, crate::shift::interface::objective(&field));
    }

    fn check_other_hearth(original: &Factory, hearth: Id, boiler: Id, crusher: Id) {
        // Keep the first ore's second piece paused while a new pair goes
        // through a different hearth. Leave that tray uncollected.
        let mut field = Field::default();
        let f = &mut field.works.factory;
        *f = original.clone();
        f.inventory.add(Item::RawCopper, 1);
        f.inventory.add(Item::Stone, 8);
        f.inventory.add(Item::Coal, 1);
        f.insert(crusher, Item::RawCopper, 1).unwrap();
        f.set_paused(boiler, false).unwrap();
        tick(f, Recipe::CrushedCopper.seconds() + 1);
        f.collect(crusher).unwrap();
        let other = f.place(Hearth, Tile::new(9, 0, 0)).unwrap();
        f.select(other, Recipe::SmeltCrushed).unwrap();
        f.insert(other, Item::CrushedCopper, 2).unwrap();
        f.insert(other, Item::Coal, 1).unwrap();
        f.unload(hearth).unwrap();
        f.set_paused(hearth, false).unwrap();
        let queued = next(&field);
        assert_eq!(queued.targets, [Unit(hearth)]);
        assert!(queued.action.starts_with("Load"), "{}", queued.action);
        let f = &mut field.works.factory;
        tick(f, Recipe::SmeltCrushed.seconds());
        assert_eq!(f.stations[&other].output.get(Item::Copper), 1);
        let e = next(&field);
        assert_eq!(e.targets, [Unit(hearth)]);
        assert!(e.action.starts_with("Load"), "{}", e.action);
        assert!(e.detail.contains("in your pack"));
        // The only available hearth is full and cold. Loading fuel must
        // precede waiting for space or the player can wait forever.
        let f = &mut field.works.factory;
        f.set_paused(hearth, true).unwrap();
        f.set_paused(other, true).unwrap();
        f.inventory.add(Item::Stone, 8);
        f.inventory.add(Item::Coal, 1);
        let cold = f.place(Hearth, Tile::new(11, 0, 0)).unwrap();
        f.select(cold, Recipe::SmeltCrushed).unwrap();
        let room = f.stations[&cold].space(Item::CrushedCopper);
        f.stations
            .get_mut(&cold)
            .unwrap()
            .input
            .add(Item::CrushedCopper, room);
        assert!(next(&field).action.contains("Add fuel first"));
        field.works.factory.auto_feed(cold).unwrap();
        assert!(next(&field).action.starts_with("Wait for room"));
    }
}
