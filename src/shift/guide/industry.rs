//! The second chapter follows completed studies and certified machine work.
//! Plan from usable stock and the installed line, never lifetime production.
use super::*;
use crate::shift::hands::Tool;
use Destination::{Resource, Station, Unit};
use solfall_sim::{
    Bill, Factory, LinkKind, Recipe, Station as Machine,
    StationKind::{
        Bender, Boiler, Crusher, EngineeringBench, FirebrickFurnace, ForgeHammer, Hearth,
        MechanicalBench, ResearchBench, Turbine, Wiremill, Workbench,
    },
    StationState, Study,
};

pub(super) fn entries(field: &Field) -> Vec<Entry> {
    let f = &field.works.factory;
    let mut pages = Vec::with_capacity(12);
    let bench = f.stations.values().find(|m| m.kind == ResearchBench);
    for &study in f.studies() {
        if study == Study::MaterialHandling {
            pages.push(plate(field));
        }
        pages.push(research(field, study, bench));
    }
    if f.is_demo() {
        pages.push(plate(field));
    } else {
        pages.extend(order::entries(f));
    }
    pages
}

// The compact HUD only asks for the active page. Avoid planning every
// subsequent study and production line on each change to the workshop.
pub(super) fn objective(field: &Field) -> String {
    let f = &field.works.factory;
    if f.is_demo() && f.progress.electric_plates > 0 {
        return "First plate complete   ·   Keep building".into();
    }
    let next = f
        .studies()
        .iter()
        .copied()
        .find(|&s| !f.progress.researched(s));
    if f.progress.electric_plates == 0 && f.progress.researched(Study::ElectricalTheory) {
        return plate(field).action;
    }
    let Some(study) = next else {
        return if f.stations.values().any(|s| s.kind == ResearchBench) {
            "Research bench → 5 Order → Start order"
        } else {
            "B then 5 · Build a Research bench for the order"
        }
        .into();
    };
    let bench = f.stations.values().find(|m| m.kind == ResearchBench);
    research(field, study, bench).action
}

fn supplies(field: &Field, bill: Bill, batches: u32, loaded: Option<&Machine>) -> Vec<Cost> {
    bill.iter()
        .map(|&(item, n)| Cost {
            item,
            need: n * batches,
            have: field
                .spendable(item)
                .saturating_add(loaded.map_or(0, |s| s.input.get(item))),
        })
        .collect()
}

fn has_bench(f: &Factory, tier: StationKind) -> bool {
    f.stations.values().any(|m| m.kind.supports_bench(tier))
}

fn research(field: &Field, study: Study, bench: Option<&Machine>) -> Entry {
    let f = &field.works.factory;
    let mut entry = Entry {
        title: study.name(),
        action: "Research complete. These unlocks stay available.".into(),
        detail: format!("Unlocks {}", study.unlocks()),
        costs: Vec::new(),
        targets: vec![Station(ResearchBench), Station(Workbench)],
        done: f.progress.researched(study),
    };
    if entry.done {
        return entry;
    }
    if let Some(missing) = study
        .requires()
        .iter()
        .find(|&&s| !f.progress.researched(s))
    {
        entry.action = format!("Finish {} at the research bench first.", missing.name());
        return entry;
    }
    if study == Study::MaterialHandling && f.progress.electric_plates == 0 {
        entry.action = "Press one steel plate in a powered LV bender first.".into();
        entry.targets.insert(0, Station(Bender));
        return entry;
    }

    let Some(bench) = bench else {
        return build(field, entry, ResearchBench);
    };
    entry.targets[0] = Unit(bench.id);
    if bench.study.is_none_or(|s| s == study) {
        entry.costs = supplies(field, study.cost(), 1, Some(bench));
    }
    if bench.paused {
        entry.action = "Resume the research bench with P.".into();
    } else if let Some(running) = bench.study {
        entry.action = format!(
            "{} in progress    {:.0}%    ·    {} s total",
            running.name(),
            100. * bench.fraction(),
            running.seconds()
        );
    } else if let Some(missing) = entry.costs.iter().find(|c| c.have < c.need) {
        let (recipe, hint, machine) = if missing.item == Item::GreenSample {
            (
                Recipe::GreenSample,
                "Combine a basic circuit, copper cable, steel plate and glass pane.",
                Wiremill,
            )
        } else {
            (
                Recipe::RedSample,
                "Use bronze, paper and coal dust. Grind coal in your steam crusher.",
                Crusher,
            )
        };
        let tier = recipe.bench().expect("samples have a bench recipe");
        let batches = (missing.need - missing.have).div_ceil(recipe.output().1);
        if field.spendable(missing.item) < f.inventory.get(missing.item) {
            entry.action = Field::unlock_hint(missing.item);
            return entry;
        }
        if !has_bench(f, tier) {
            return build(field, entry, tier);
        }
        entry.action = format!(
            "At the {} choose {}    × {batches}.",
            tier.name().to_lowercase(),
            recipe.name()
        );
        entry.targets = vec![Station(tier), Unit(bench.id), Station(machine)];
        entry.detail = hint.into();
        // Keep the two sample wells visible together for the later studies.
        if !f.progress.researched(Study::ElectricalTheory) {
            if let Some(item) = field.locked_ingredient(recipe.inputs(), batches) {
                entry.action = Field::unlock_hint(item);
            } else if let Some(&(item, _)) = recipe
                .inputs()
                .iter()
                .find(|&&(i, n)| field.spendable(i) < n * batches)
            {
                if item == Item::CoalDust && stock(f, item).is_none() {
                    let short =
                        (batches - field.spendable(item)).div_ceil(Recipe::CoalDust.output().1);
                    return process(field, entry, Crusher, Recipe::CoalDust, short);
                }
                source(field, &mut entry, item);
            }
        }
    } else if study.cost().iter().any(|&(k, n)| bench.input.get(k) < n) {
        entry.action = "Right-click the research bench, add samples and open Research.".into();
    } else {
        entry.action = format!(
            "Right-click the research bench · 4 Research · Start {}.",
            study.name()
        );
    }
    entry
}

fn stock(f: &Factory, item: Item) -> Option<&Machine> {
    f.stations
        .values()
        .find(|s| (!s.kind.staging() || s.kind.storage()) && s.output.get(item) > 0)
}

// Keep the bill on screen and make its first shortage a usable destination.
fn source(field: &Field, entry: &mut Entry, item: Item) {
    let f = &field.works.factory;
    if field.spendable(item) < f.inventory.get(item) {
        entry.detail = Field::unlock_hint(item);
        return;
    }
    if let Some(s) = stock(f, item) {
        entry.detail = format!(
            "Use the {} from the {}.",
            item.name(),
            s.kind.name().to_lowercase()
        );
        entry.targets.insert(0, Unit(s.id));
        return;
    }
    let (target, hint) = match item {
        Item::Firebrick if field.spendable(Item::Clay) > 0 => (
            Station(Hearth),
            "Choose Fire clay at the hearth. Add clay and fuel.",
        ),
        Item::Firebrick if f.inventory.get(Item::Clay) > 0 => {
            entry.detail = Field::unlock_hint(Item::Clay);
            return;
        }
        Item::Firebrick => (
            Resource(Item::Clay),
            "Workbench → Stone shovel. Dig clay, then Hearth → Fire clay.",
        ),
        Item::Bronze => (
            Station(Workbench),
            "Workbench → Bronze blend (3 copper, 1 tin). Hearth → Cast bronze.",
        ),
        Item::Iron => (Station(Hearth), "Smelt iron ore with fuel in a hearth."),
        Item::Copper => (Station(Hearth), "Smelt copper ore with fuel in a hearth."),
        Item::Tin => (Station(Hearth), "Smelt tin ore with fuel in a hearth."),
        Item::Charcoal => (
            Station(Hearth),
            "Choose Char wood at a hearth. Add wood and separate fuel.",
        ),
        Item::Plank => (Station(Workbench), "Workbench → Plank from wood."),
        Item::Paper => (Station(Workbench), "Workbench → Paper from wood."),
        Item::Pipe => (
            Station(MechanicalBench),
            "Mechanical bench → Bronze pipe. Two bronze make four sections.",
        ),
        Item::Casing => (
            Station(MechanicalBench),
            "Mechanical bench → Bronze casing.",
        ),
        Item::Gear => (Station(MechanicalBench), "Mechanical bench → Bronze gear."),
        Item::Valve => (Station(MechanicalBench), "Mechanical bench → Steam valve."),
        Item::Resin | Item::Coal => {
            let tool = if item == Item::Resin {
                Tool::Axe
            } else {
                Tool::Pick
            };
            entry.detail = if let Some(reason) = tool.equip_blocker(field) {
                reason.into()
            } else if tool.available(field) {
                format!(
                    "Aim at {} and press T to equip {}. Hold left-click to gather.",
                    item.name(),
                    tool.label()
                )
            } else {
                format!(
                    "Right-click the Workbench · Craft {} to gather {}.",
                    tool.label(),
                    item.name()
                )
            };
            entry.targets.insert(0, Resource(item));
            return;
        }
        Item::Wood | Item::Stone => (
            Resource(item),
            "Gather loose material or equip a tool for trees and outcrops.",
        ),
        Item::CopperWire => (
            Station(Wiremill),
            "Choose Draw copper at a steam wiremill and load copper ingots.",
        ),
        _ => return,
    };
    let (target, hint) = match target {
        Station(Hearth) if !f.stations.values().any(|m| m.kind == Hearth) => (
            Resource(Item::Stone),
            "B then 2 · Rebuild a hearth for smelting. Keep its chimney clear.",
        ),
        Station(Workbench) if !has_bench(f, Workbench) => (
            Resource(Item::Wood),
            "B then 1 · Rebuild the Workbench to prepare materials.",
        ),
        Station(MechanicalBench) if !has_bench(f, MechanicalBench) => (
            Station(Workbench),
            "Workbench → Plank. B → Mechanical bench for parts.",
        ),
        _ => (target, hint),
    };
    entry.detail = hint.into();
    if entry.targets.first() != Some(&target) {
        entry.targets.insert(0, target);
    }
}

fn build(field: &Field, mut entry: Entry, mut kind: StationKind) -> Entry {
    let f = &field.works.factory;
    if !has_bench(f, Workbench)
        && kind.cost().iter().any(|&(item, n)| {
            matches!(item, Item::Plank | Item::Paper) && field.spendable(item) < n
        })
    {
        kind = Workbench;
    }
    let (detail, target) = match kind {
        Workbench => (
            "Press E on clear ground to place the workbench.",
            Resource(Item::Wood),
        ),
        ResearchBench => (
            "Workbench → Plank and Paper. Hearth → Char wood.",
            Station(Workbench),
        ),
        EngineeringBench => (
            "Steam wiremill → Draw copper. Use the Mechanical bench for cables.",
            Station(Wiremill),
        ),
        MechanicalBench => (
            "Saw four planks at a workbench. Add two stone.",
            Station(Workbench),
        ),
        FirebrickFurnace => (
            "Keep one hearth for charcoal. Retrofit a spare hearth to save stone.",
            Station(Hearth),
        ),
        ForgeHammer | Wiremill | Crusher | Turbine => (
            "Leave a clear path to a free steam outlet on the boiler.",
            Station(Boiler),
        ),
        Bender => (
            "Place it near the LV turbine. Keep one steel ingot for the press.",
            Station(Turbine),
        ),
        Boiler | Hearth => (
            "Keep the chimney clear. Add fuel in the panel.",
            Resource(Item::Coal),
        ),
        _ => unreachable!("only pre-plate stations"),
    };
    entry.action = match kind {
        Workbench => "B then 1 · Rebuild the workbench with 4 wood.".into(),
        ResearchBench => "B then 5 · Build the Research bench · E to place".into(),
        EngineeringBench => "B · Build an engineering bench for electrical parts.".into(),
        _ => format!("B · Build the {}. Press E to place it.", kind.name()),
    };
    entry.detail = detail.into();
    entry.targets = vec![target];
    // Retrofit only a spare, idle hearth. We still need one for charcoal.
    let price = if !kind.upgrade_cost().is_empty()
        && f.stations
            .values()
            .filter(|s| s.kind == Hearth)
            .nth(1)
            .is_some()
        && let Some(s) = f
            .stations
            .values()
            .find(|s| s.kind == Hearth && s.fraction() == 0. && s.input.is_empty())
    {
        entry.action = format!(
            "B · Aim the {} preview at this spare hearth to retrofit it.",
            kind.name().to_lowercase()
        );
        entry.targets = vec![Unit(s.id)];
        kind.upgrade_cost()
    } else {
        kind.cost()
    };
    entry.costs = supplies(field, price, 1, None);
    if entry.costs.len() > 4 {
        entry.costs.retain(|c| c.have < c.need);
    }
    if let Some(c) = entry.costs.iter().find(|c| c.have < c.need) {
        let item = c.item;
        if matches!(
            item,
            Item::Iron | Item::Copper | Item::Charcoal | Item::Firebrick
        ) && !f.stations.values().any(|s| s.kind == Hearth)
            && stock(f, item).is_none()
        {
            return build(field, entry, Hearth);
        }
        if matches!(item, Item::Casing | Item::Gear | Item::Valve | Item::Pipe)
            && !has_bench(f, MechanicalBench)
            && stock(f, item).is_none()
        {
            return build(field, entry, MechanicalBench);
        }
        source(field, &mut entry, item);
        if field.spendable(item) == f.inventory.get(item)
            && stock(f, item).is_none()
            && let Some((station, job)) = crate::shift::pack::recipe_source(item)
            && f.stations.values().any(|s| s.kind == station)
        {
            // Bench cards show the product. Machine dropdowns show the operation.
            let choice = if station.is_bench() {
                item.name()
            } else {
                job.name()
            };
            entry.action = format!("{} → {choice} for {}", station.name(), kind.name());
        }
    }
    entry.costs.truncate(4);
    entry
}

// A loaded machine can be stopped by any supplier on its actual branch.
fn stopped(m: &Machine, entry: &mut Entry) -> bool {
    if m.paused {
        entry.action = format!(
            "Aim at the {} and press P to resume.",
            m.kind.name().to_lowercase()
        );
        entry.detail = "Production will continue from the same batch.".into();
    } else if m.blocked_vent {
        entry.action = format!("{} · {}", m.kind.name(), crate::shift::vents::fix(m.kind));
        entry.detail = "Aim at the obstruction and use H then Q to recover it.".into();
    } else {
        return false;
    }
    entry.targets = vec![Unit(m.id)];
    true
}

fn inlet(f: &Factory, m: &Machine, kind: LinkKind) -> Option<Id> {
    f.links
        .iter()
        .find(|l| l.to == m.id && l.kind == kind)
        .map(|l| l.from)
}

fn occupied(field: &Field, from: Id, to: Id, kind: LinkKind) -> bool {
    let w = &field.works;
    w.service_ports(from, to, kind).is_some_and(|port| {
        w.factory.links.iter().any(|l| {
            l.from == from
                && l.kind == kind
                && w.service_ports(from, l.to, kind)
                    .is_some_and(|used| used.a == port.a)
        })
    })
}

fn connect(field: &Field, mut entry: Entry, from: &Machine, to: &Machine, kind: LinkKind) -> Entry {
    let f = &field.works.factory;
    entry.targets = vec![Unit(from.id), Unit(to.id)];
    entry.costs.clear();
    if occupied(field, from.id, to.id, kind) {
        entry.action = format!(
            "{} outlet busy. Move the {} to a free side.",
            kind.name(),
            to.kind.name().to_lowercase()
        );
        entry.detail =
            "Disconnect first with X at each source and Q at its end. Move with M.".into();
        entry.targets.reverse();
    } else if let Ok((item, need)) = f.link_cost(from.id, to.id, kind) {
        let have = field.spendable(item);
        entry.costs.push(Cost { item, have, need });
        entry.action = format!(
            "{} · X at the {} then E at the {}.",
            kind.name(),
            from.kind.name().to_lowercase(),
            to.kind.name().to_lowercase()
        );
        entry.detail = "Match OUT to IN. Keep the path clear and use a free socket.".into();
        if have < need {
            if f.inventory.get(item) > have {
                entry.action = Field::unlock_hint(item);
            } else if kind == LinkKind::Power {
                entry.detail =
                    "Steam wiremill → Draw tin. Mechanical bench → Tin cable with resin.".into();
                entry.targets.push(Station(Wiremill));
                entry.targets.push(Station(MechanicalBench));
            } else {
                source(field, &mut entry, item);
            }
        }
    }
    entry
}

fn steam(field: &Field, mut entry: Entry, consumer: &Machine) -> Entry {
    let f = &field.works.factory;
    let Some(id) = inlet(f, consumer, LinkKind::Steam) else {
        let boiler = f
            .stations
            .values()
            .filter(|s| s.kind == Boiler)
            .min_by_key(|s| {
                (
                    occupied(field, s.id, consumer.id, LinkKind::Steam),
                    s.paused || s.blocked_vent,
                    !s.hot(),
                    s.tile
                        .x
                        .abs_diff(consumer.tile.x)
                        .max(s.tile.z.abs_diff(consumer.tile.z)),
                )
            });
        return match boiler {
            Some(b) => connect(field, entry, b, consumer, LinkKind::Steam),
            None => build(field, entry, Boiler),
        };
    };
    let boiler = &f.stations[&id];
    if stopped(boiler, &mut entry) {
        return entry;
    }
    let state = f.station_state(id);
    if state == StationState::Warming {
        entry.action = f.status(id);
        entry.detail = "Keep water and fuel in the boiler. Steam flows once it is hot.".into();
    } else if state != StationState::NeedsService {
        return entry;
    } else if boiler.water_litres() <= 0. {
        if let Some(source) = inlet(f, boiler, LinkKind::Water) {
            if stopped(&f.stations[&source], &mut entry) {
                return entry;
            }
            entry.action = "The shore intake is refilling the boiler.".into();
        } else if field.spendable(Item::Water) > 0 {
            entry.action = "Right-click the boiler and add water from the pail.".into();
        } else if f.inventory.get(Item::Water) > 0 {
            entry.action = Field::unlock_hint(Item::Water);
        } else if f.inventory.get(Item::Pail) == 0 {
            if !has_bench(f, Workbench) {
                return build(field, entry, Workbench);
            }
            entry.action = "Right-click Workbench · Craft a water pail with 3 iron.".into();
            entry.costs = supplies(field, Recipe::Pail.inputs(), 1, None);
            entry.targets = vec![Station(Workbench), Station(Hearth)];
            entry.detail = "Aim at the river and press C to fill the pail.".into();
            return entry;
        } else {
            entry.action =
                "Fill your pail with C at the river. Add water in the boiler panel.".into();
            entry.targets = vec![Resource(Item::Water), Unit(id)];
            entry.detail = if f.progress.researched(Study::BasicMechanics) {
                "Optional · Build a shore intake. Press X there and E at the boiler."
            } else {
                "Basic Mechanics unlocks the optional shore intake."
            }
            .into();
            return entry;
        }
        entry.detail = "A dry boiler loses its heat. Keep the tank topped up.".into();
    } else if !solfall_sim::FUELS
        .iter()
        .any(|&item| f.inventory.get(item) > 0)
    {
        entry.action = "Gather fuel. Right-click the boiler to add coal, charcoal or wood.".into();
        entry.targets = vec![
            Unit(id),
            Resource(if Tool::Pick.available(field) {
                Item::Coal
            } else {
                Item::Wood
            }),
        ];
        entry.detail = "Coal lasts longest. Wood works if you need to replace a pick.".into();
        return entry;
    } else {
        entry.action = if field.fuel_locked() {
            "Tab · Unlock some fuel with L"
        } else {
            "Right-click the boiler and add coal, charcoal or wood."
        }
        .into();
        entry.detail =
            "Coal lasts longest. The boiler only burns fuel to heat up or supply steam.".into();
    }
    entry.targets = vec![Unit(id), Unit(consumer.id)];
    entry
}

fn process(field: &Field, mut entry: Entry, kind: StationKind, job: Recipe, batches: u32) -> Entry {
    let f = &field.works.factory;
    let (product, size) = job.output();
    let Some(m) = f
        .stations
        .values()
        .filter(|s| s.kind == kind)
        .min_by_key(|s| {
            (
                s.recipe != Some(job),
                !s.running,
                s.paused || s.blocked_vent,
                s.fraction() > 0.,
            )
        })
    else {
        return build(field, entry, kind);
    };
    entry.targets = vec![Unit(m.id)];
    entry.costs = supplies(field, job.inputs(), batches, Some(m));
    entry.action = format!(
        "{} · Choose {} and load the inputs.",
        kind.name(),
        job.name()
    );
    entry.detail = format!(
        "Make {} {} · {} s per batch.",
        batches * size,
        product.name(),
        job.seconds()
    );
    if m.recipe != Some(job) && m.fraction() > 0. {
        steps::switch_after_batch(&mut entry, m, job);
        return entry;
    }
    if stopped(m, &mut entry) {
        return entry;
    }
    if m.running && m.recipe == Some(job) {
        entry.action = format!(
            "{} · {:.0}% through this batch.",
            job.name(),
            m.fraction() * 100.
        );
    } else if let Some(missing) = entry.costs.iter().find(|c| c.have < c.need) {
        let item = missing.item;
        source(field, &mut entry, item);
    }
    if m.kind.can_receive(LinkKind::Steam) {
        steam(field, entry, m)
    } else {
        entry
    }
}

// Both hammer recipes commit one ingot once work starts. Prefer a spare
// anywhere in the workshop before suggesting that a player cancel work.
fn recover_steel(f: &Factory, entry: &mut Entry) -> bool {
    let committed = |s: &Machine| s.fraction() > 0. && s.input.get(Item::Steel) == 1;
    let Some(hammer) = f
        .stations
        .values()
        .filter(|s| s.kind == ForgeHammer && s.input.get(Item::Steel) > 0)
        .min_by_key(|s| committed(s))
    else {
        return false;
    };
    entry.targets = vec![Unit(hammer.id)];
    entry.action = if committed(hammer) {
        "Steam hammer · The last steel for the LV bender is in use."
    } else {
        "Steam hammer · Take 1 steel back for the LV bender."
    }
    .into();
    entry.detail = if !committed(hammer) {
        "Right-click the hammer's steel input to take one spare ingot."
    } else if hammer.paused {
        "Click Cancel batch at the hammer. This returns the ingot and resets progress."
    } else {
        "Pause the hammer and click Cancel batch. This resets progress."
    }
    .into();
    true
}

// Add the cost of each unfinished machine once. Expand the two bills together,
// from finished parts to shared inputs, so e.g. a motor in the pack cancels
// its own wire, rods and magnet before we suggest forging any steel.
fn components(field: &Field, mut entry: Entry, missing: &[StationKind], reserve: bool) -> Entry {
    let f = &field.works.factory;
    let mut needed = [0u32; Item::ALL.len()];
    for kind in missing {
        if f.inventory.has(kind.cost(), 1) {
            return build(field, entry, *kind);
        }
        for &(item, n) in kind.cost() {
            needed[item as usize] += n;
        }
    }
    needed[Item::Steel as usize] = u32::from(reserve);
    let mut output = [0u32; Item::ALL.len()];
    for machine in f
        .stations
        .values()
        .filter(|s| !s.kind.staging() || s.kind.storage())
    {
        for (item, n) in machine.output.iter() {
            output[item as usize] = output[item as usize].saturating_add(n);
        }
    }
    let mut engineering = false;
    let mut next = None;
    for job in [
        Recipe::Piston,
        Recipe::Rotor,
        Recipe::Hull,
        Recipe::Motor,
        Recipe::Circuit,
        Recipe::MagneticRod,
        Recipe::Board,
        Recipe::Resistor,
        Recipe::Graphite,
        Recipe::TinCable,
        Recipe::CoalDust,
        Recipe::TinWire,
        Recipe::CopperWire,
        Recipe::SteelRod,
        Recipe::SteelPlate,
        Recipe::Steel,
    ] {
        let (item, size) = job.output();
        let required = needed[item as usize];
        if required == 0 {
            continue;
        }
        let have = field.spendable(item);
        if have >= required {
            continue;
        }
        if f.inventory.get(item) > have {
            entry.costs = vec![Cost {
                item,
                have,
                need: required,
            }];
            entry.action = Field::unlock_hint(item);
            return entry;
        }
        let ready = have.saturating_add(output[item as usize]);
        if ready >= required
            && let Some(origin) = stock(f, item)
        {
            entry.costs = vec![Cost {
                item,
                have,
                need: required,
            }];
            entry.action = format!(
                "{} · Take {} for the LV line.",
                origin.kind.name(),
                item.name()
            );
            entry.detail = "Right-click the station and Shift-click the stack to take it.".into();
            entry.targets.insert(0, Unit(origin.id));
            return entry;
        }
        if job.bench() == Some(EngineeringBench) && !engineering && !has_bench(f, EngineeringBench)
        {
            engineering = true;
            for &(i, n) in EngineeringBench.cost() {
                needed[i as usize] += n;
            }
        }
        let mut short = required - ready;
        // The hammer can hold both plate and rod stock. Count loaded ingots once
        // and rescue the final press ingot before an overfilled hammer uses it.
        if item == Item::Steel {
            for hammer in f.stations.values().filter(|s| s.kind == ForgeHammer) {
                short = short.saturating_sub(hammer.input.get(item));
                if short == 0 {
                    if reserve && ready == 0 && recover_steel(f, &mut entry) {
                        return entry;
                    }
                    break;
                }
            }
            if short == 0 {
                continue;
            }
        }
        let batches = short.div_ceil(size);
        for &(i, n) in job.inputs() {
            needed[i as usize] += n * batches;
        }
        next = Some((job, batches));
    }
    let Some((job, batches)) = next else {
        return build(field, entry, missing[0]);
    };
    let kind = match job {
        Recipe::Steel => FirebrickFurnace,
        Recipe::SteelRod | Recipe::SteelPlate => ForgeHammer,
        Recipe::CopperWire | Recipe::TinWire => Wiremill,
        Recipe::CoalDust => Crusher,
        _ => {
            let tier = job.bench().expect("a component recipe");
            if !has_bench(f, tier) {
                return build(
                    field,
                    entry,
                    if engineering { EngineeringBench } else { tier },
                );
            }
            entry.action = format!(
                "At the {} choose {}    × {batches}.",
                tier.name().to_lowercase(),
                job.output().0.name()
            );
            entry.costs = supplies(field, job.inputs(), batches, None);
            entry.targets = vec![Station(tier)];
            entry.detail =
                "Use Ctrl+F in Crafting to find the recipe. Keep one steel for the press.".into();
            if let Some(c) = entry.costs.iter().find(|c| c.have < c.need) {
                let item = c.item;
                source(field, &mut entry, item);
            }
            return entry;
        }
    };
    process(field, entry, kind, job, batches)
}

fn plate(field: &Field) -> Entry {
    let f = &field.works.factory;
    let mut entry = Entry {
        title: "Electric plate",
        action: "Plate pressed. Material Handling is now available.".into(),
        detail: "Only an LV bender earns the electric plate record.".into(),
        costs: Vec::new(),
        targets: vec![Station(Bender), Station(Turbine)],
        done: f.progress.electric_plates > 0,
    };
    if entry.done {
        if f.is_demo() {
            entry.action = "First electric plate pressed. Your demo workshop stays open.".into();
            entry.detail = "Keep building here. The full game has separate saves.".into();
        }
        return entry;
    }
    if !f.progress.researched(Study::ElectricalTheory) {
        entry.action = "Finish Electrical Theory to unlock the turbine and bender.".into();
        entry.targets = vec![Station(ResearchBench)];
        return entry;
    }
    let press = f
        .stations
        .values()
        .filter(|m| m.kind == Bender)
        .min_by_key(|m| {
            (
                !m.running,
                m.input.get(Item::Steel) == 0,
                inlet(f, m, LinkKind::Power).is_none(),
                m.paused,
            )
        });
    let linked = press.and_then(|m| inlet(f, m, LinkKind::Power));
    let turbine = linked.map(|id| &f.stations[&id]).or_else(|| {
        f.stations
            .values()
            .filter(|m| m.kind == Turbine)
            .min_by_key(|m| {
                (
                    press.is_some_and(|p| occupied(field, m.id, p.id, LinkKind::Power)),
                    m.paused,
                    inlet(f, m, LinkKind::Steam).is_none(),
                )
            })
    });
    let needs_steel = press.is_none_or(|m| m.input.get(Item::Steel) == 0);
    let (Some(press), Some(turbine)) = (press, turbine) else {
        let mut missing = Vec::new();
        if turbine.is_none() {
            missing.push(Turbine);
        }
        if press.is_none() {
            missing.push(Bender);
        }
        return components(field, entry, &missing, needs_steel);
    };
    entry.targets = vec![Unit(press.id), Unit(turbine.id)];
    entry.costs = supplies(field, Recipe::PressPlate.inputs(), 1, Some(press));
    if stopped(press, &mut entry) || stopped(turbine, &mut entry) {
        return entry;
    }
    if press.running {
        entry.action = format!(
            "Pressing the first electric plate    {:.0}%",
            press.fraction() * 100.
        );
        return entry;
    }
    if linked.is_none() {
        return connect(field, entry, turbine, press, LinkKind::Power);
    }
    if needs_steel {
        if let Some(item) = field.locked_ingredient(Recipe::PressPlate.inputs(), 1) {
            entry.action = Field::unlock_hint(item);
        } else if field.spendable(Item::Steel) > 0 {
            entry.action = "Right-click the LV bender and add one steel ingot.".into();
        } else if let Some(src) = stock(f, Item::Steel) {
            entry.action = format!("{} · Take 1 steel to the LV bender.", src.kind.name());
            entry.targets.insert(0, Unit(src.id));
        } else if recover_steel(f, &mut entry) {
            return entry;
        } else {
            return process(field, entry, FirebrickFurnace, Recipe::Steel, 1);
        }
    } else {
        entry.action = f.status(press.id);
        entry.detail = "A shared boiler alternates steam and LV jobs in ten-second turns.".into();
    }
    steam(field, entry, turbine)
}

#[cfg(test)]
mod tests;
