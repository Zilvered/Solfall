//! The second chapter follows completed studies and certified machine work.
//! A plate in the pack alone cannot tell us how it was made.
use super::*;
use Destination::{Resource, Station, Unit};
use solfall_sim::{
    Bill, Factory, LinkKind, Recipe, Station as Machine,
    StationKind::{
        Bender, Boiler, Crusher, EngineeringBench, FirebrickFurnace, ForgeHammer, Hearth,
        MechanicalBench, ResearchBench, Turbine, Wiremill, Workbench,
    },
    Study,
};

pub(super) fn entries(f: &Factory) -> Vec<Entry> {
    let mut pages = Vec::with_capacity(12);
    let bench = f.stations.values().find(|m| m.kind == ResearchBench);
    for &study in Study::ALL {
        if study == Study::MaterialHandling {
            pages.push(plate(f));
        }
        pages.push(research(f, study, bench));
    }
    pages.extend(order::entries(f));
    pages
}

fn supplies(f: &Factory, bill: Bill, loaded: Option<&Machine>) -> Vec<Cost> {
    bill.iter()
        .map(|&(item, need)| Cost {
            item,
            need,
            have: f
                .inventory
                .get(item)
                .saturating_add(loaded.map_or(0, |s| s.input.get(item))),
        })
        .collect()
}

fn research(f: &Factory, study: Study, bench: Option<&Machine>) -> Entry {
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

    let has_bench = |tier| f.stations.values().any(|m| m.kind.supports_bench(tier));
    let Some(bench) = bench else {
        if !has_bench(Workbench) {
            return rebuild_workbench(f, entry);
        }
        entry.action = "Build a research bench. Press B then 5 and place it with E.".into();
        entry.detail = "Saw planks and press paper at the workbench. Char wood at a hearth.".into();
        entry.costs = supplies(f, ResearchBench.cost(), None);
        entry.targets = vec![Station(Workbench), Station(Hearth), Resource(Item::Wood)];
        return entry;
    };
    entry.targets[0] = Unit(bench.id);
    if bench.study.is_none_or(|s| s == study) {
        entry.costs = supplies(f, study.cost(), Some(bench));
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
        if !has_bench(tier) {
            if tier == Workbench || (!has_bench(Workbench) && f.inventory.get(Item::Plank) < 4) {
                return rebuild_workbench(f, entry);
            }
            return engineering_bench(f, entry);
        }
        let batches = (missing.need - missing.have).div_ceil(recipe.output().1);
        entry.action = format!(
            "At the {} choose {}    × {batches}.",
            tier.name().to_lowercase(),
            recipe.name()
        );
        entry.targets[1] = Station(tier);
        entry.detail = hint.into();
        entry.targets.swap(0, 1);
        entry.targets.push(Station(machine));
    } else if study.cost().iter().any(|&(k, n)| bench.input.get(k) < n) {
        entry.action = "Right-click the research bench, add samples and open Research.".into();
    } else {
        entry.action = format!(
            "At the research bench press I then 4. Start {}.",
            study.name()
        );
    }
    entry
}

fn engineering_bench(f: &Factory, mut entry: Entry) -> Entry {
    entry.action = "B · Build an engineering bench for electrical parts.".into();
    entry.detail = "Saw planks, draw copper wire at a steam wiremill and smelt iron.".into();
    entry.costs = supplies(f, EngineeringBench.cost(), None);
    entry.targets = vec![Station(Wiremill), Station(Workbench), Station(Hearth)];
    entry
}

fn rebuild_workbench(f: &Factory, mut entry: Entry) -> Entry {
    entry.action = "Rebuild the workbench with B then 1.".into();
    entry.detail = "Press E on clear ground to place the workbench.".into();
    entry.costs = supplies(f, Workbench.cost(), None);
    entry.targets = vec![Resource(Item::Wood)];
    entry
}

fn plate(f: &Factory) -> Entry {
    let p = &f.progress;
    let mut entry = Entry {
        title: "Electric plate",
        action: "Plate pressed. Material Handling is now available.".into(),
        detail: "Only an LV bender earns the electric plate record.".into(),
        costs: Vec::new(),
        targets: vec![Station(Bender), Station(Turbine)],
        done: p.electric_plates > 0,
    };
    if entry.done {
        return entry;
    }
    if !p.researched(Study::ElectricalTheory) {
        entry.action = "Finish Electrical Theory to unlock the turbine and bender.".into();
        entry.targets = vec![Station(ResearchBench)];
        return entry;
    }
    let find = |kind| f.stations.values().find(|m| m.kind == kind);
    let press = f
        .stations
        .values()
        .filter(|m| m.kind == Bender)
        .min_by_key(|m| (!m.running, m.paused, m.input.get(Item::Steel) == 0));
    let turbine = find(Turbine);
    if let (Some(press), Some(turbine)) = (press, turbine) {
        entry.targets = vec![
            Unit(press.id),
            Unit(turbine.id),
            Station(Boiler),
            Station(FirebrickFurnace),
        ];
        entry.costs = supplies(f, Recipe::PressPlate.inputs(), Some(press));
        entry.action = if press.paused {
            "Resume the LV bender with P.".into()
        } else if press.running {
            format!(
                "Pressing the first electric plate    {:.0}%",
                press.fraction() * 100.
            )
        } else if press.input.get(Item::Steel) == 0 {
            "Right-click the bender and add steel to the input.".into()
        } else if !f
            .links
            .iter()
            .any(|l| l.to == press.id && l.kind == LinkKind::Power)
        {
            entry.targets.swap(0, 1);
            "Start an LV cable at the turbine with X. Aim at the bender and press E.".into()
        } else {
            f.status(press.id)
        };
        entry.detail = "Send steam from a hot boiler to the turbine. Use tin cable for LV.".into();
    } else if press.is_none() && p.steel == 0 {
        entry.action = "Fire clay at the hearth and build a firebrick furnace.".into();
        entry.detail =
            "Forge one steel from an iron ingot and charcoal. Keep the vent clear.".into();
        entry.targets = vec![
            Station(Hearth),
            Resource(Item::Clay),
            Resource(Item::RawIron),
        ];
        entry.costs = supplies(f, FirebrickFurnace.cost(), None);
        if let Some(m) = find(FirebrickFurnace) {
            entry.action = f.status(m.id);
            entry.targets[0] = Unit(m.id);
            entry.costs = supplies(f, Recipe::Steel.inputs(), Some(m));
        }
    } else if press.is_none() && p.wire == 0 {
        entry.action = "Draw copper and tin wire in a steam wiremill.".into();
        entry.detail =
            "Pipe steam to the mill. Make cable from wire and resin at a mechanical bench.".into();
        entry.targets = vec![Station(Wiremill), Station(Boiler), Station(MechanicalBench)];
        if find(Wiremill).is_none() {
            entry.action = "Build a steam wiremill with B then 7. Feed it copper or tin.".into();
            entry.costs = supplies(f, Wiremill.cost(), None);
            entry.targets[0] = Station(Hearth);
        }
    } else {
        if find(EngineeringBench).is_none()
            && !f.inventory.has(Turbine.cost(), 1)
            && turbine.is_none()
        {
            return engineering_bench(f, entry);
        }
        let kind = if turbine.is_none() { Turbine } else { Bender };
        entry.action = format!("Press B and choose the {} from Machines.", kind.name());
        entry.detail =
            "Use the hammer for plates and rods. The build preview shows the full bill.".into();
        entry.targets = vec![
            Station(EngineeringBench),
            Station(ForgeHammer),
            Station(Wiremill),
        ];
        entry.costs = supplies(f, kind.cost(), None);
        entry.costs.retain(|c| c.have < c.need);
        entry.costs.truncate(4);
    }
    entry
}

#[cfg(test)]
mod tests {
    use super::*;
    use solfall_sim::{HZ, Tile};

    fn install(f: &mut Factory, kind: StationKind) -> Id {
        for &(item, n) in kind.cost() {
            f.inventory.add(item, n);
        }
        f.place(kind, Tile::new(f.stations.len() as i32, 0, 0))
            .unwrap()
    }

    fn book(f: &Factory) -> Vec<Entry> {
        let entries = entries(f);
        assert_eq!(entries.len(), 12);
        for step in &entries {
            assert!(step.action.chars().count() <= 80, "{}", step.action);
            assert!(step.detail.chars().count() <= 80, "{}", step.detail);
            assert!(step.costs.len() <= 4);
        }
        entries
    }

    #[test]
    fn electrical_samples_direct_the_player_to_a_capable_bench() {
        let mut f = Factory::default();
        f.progress.copper_trial = true;
        f.progress.electric_plates = 1;
        f.progress.studies.extend(&Study::ALL[..4]);
        let table = install(&mut f, Workbench);
        install(&mut f, ResearchBench);
        f.inventory.add(Item::RedSample, 4);
        let missing = &book(&f)[5];
        assert!(missing.action.contains("Build an engineering bench"));
        assert_eq!(missing.costs[0].item, Item::Plank);
        install(&mut f, EngineeringBench);
        f.dismantle(table).unwrap();
        let route = &book(&f)[5];
        assert_eq!(route.targets[0], Station(EngineeringBench));
        assert!(
            route
                .action
                .contains("engineering bench choose Electrical samples")
        );
    }

    #[test]
    fn samples_move_from_pack_to_wells_and_only_completed_work_clears_a_study() {
        let mut f = Factory::default();
        f.progress.copper_trial = true;
        assert_eq!(book(&f)[0].costs[0].item, Item::Wood);
        let table = install(&mut f, Workbench);
        assert_eq!(book(&f)[0].costs.len(), ResearchBench.cost().len());
        let bench = install(&mut f, ResearchBench);
        let missing = &book(&f)[0];
        assert!(missing.action.contains("Mechanical samples"));
        assert_eq!(&missing.targets[..2], &[Station(Workbench), Unit(bench)]);
        let mut dismantled = f.clone();
        dismantled.dismantle(table).unwrap();
        assert!(
            book(&dismantled)[0]
                .action
                .contains("Rebuild the workbench")
        );
        dismantled.inventory.add(Item::RedSample, 2);
        assert_eq!(book(&dismantled)[0].targets[0], Unit(bench));
        f.inventory.add(Item::RedSample, 2);
        f.insert(bench, Item::RedSample, 1).unwrap();
        let before = f.clone();
        let first = &book(&f)[0];
        assert_eq!(first.targets[0], Unit(bench));
        assert_eq!((first.costs[0].have, first.costs[0].need), (2, 2));
        assert!(
            first
                .action
                .contains("Right-click the research bench, add samples")
        );
        assert_eq!(f, before);
        f.insert(bench, Item::RedSample, 1).unwrap();
        f.study(bench, Study::BasicMechanics).unwrap();
        for _ in 0..HZ {
            f.tick();
        }
        assert!(book(&f)[0].action.contains("in progress"));
        f.set_paused(bench, true).unwrap();
        assert!(book(&f)[0].action.contains("Resume"));
        f.set_paused(bench, false).unwrap();
        for _ in HZ..Study::BasicMechanics.seconds() * HZ {
            f.tick();
        }
        let pages = book(&f);
        assert!(pages[0].done && pages[0].costs.is_empty());
        assert!(!pages[1].done);
        assert_eq!(pages[1].costs[0].have, 0);
        assert!(pages[3].action.contains("Metalworking"));
    }

    #[test]
    fn hammer_plate_never_satisfies_the_bender_gate() {
        let mut f = Factory::default();
        f.progress.copper_trial = true;
        f.progress.studies.extend(&Study::ALL[..4]);
        install(&mut f, Workbench);
        install(&mut f, ResearchBench);
        f.inventory.add(Item::SteelPlate, 1);
        assert!(!book(&f)[4].done);
        assert!(book(&f)[5].action.contains("bender"));
        f.progress.steel = 1;
        assert!(book(&f)[4].action.contains("wiremill"));
        f.progress.wire = 2;
        assert!(book(&f)[4].action.contains("engineering bench"));
        install(&mut f, EngineeringBench);
        assert!(book(&f)[4].action.contains("turbine"));
        let press = install(&mut f, Bender);
        assert_eq!(
            book(&f)[4].action,
            "Press B and choose the LV turbine from Machines."
        );
        let turbine = install(&mut f, Turbine);
        assert_eq!(book(&f)[4].targets[0], Unit(press));
        f.inventory.add(Item::Steel, 1);
        f.insert(press, Item::Steel, 1).unwrap();
        assert!(book(&f)[4].action.contains("cable"));
        assert_eq!(book(&f)[4].targets[0], Unit(turbine));
        f.progress.electric_plates = 1;
        let pages = book(&f);
        assert!(pages[4].done);
        assert!(pages[5].costs.iter().all(|c| c.need == 4));
        assert_eq!(pages[5].costs.len(), 2);
    }
}
