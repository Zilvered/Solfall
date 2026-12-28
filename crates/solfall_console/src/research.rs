//! Bench controls. The simulation owns samples until a study finishes or is cancelled.
use crate::{Button, Cost, Panel, Row, bench};
use solfall_sim::{BUFFER, Factory, Id, Item, Recipe, Station, Study};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    InsertOne(Id, Item),
    FillBoth(Id),
    ReturnSamples(Id),
    Start(Id, Study),
    Cancel(Id, Study),
    Pause(Id, bool),
}

/// The pack slots and the research desk share the same sample wells.
pub fn wells(factory: &Factory) -> &'static [(Item, u32)] {
    if factory.allows_item(Item::GreenSample) {
        &[(Item::RedSample, 1), (Item::GreenSample, 1)]
    } else {
        &[(Item::RedSample, 1)]
    }
}

pub fn plate_goal(factory: &Factory) -> &'static str {
    if factory.progress.electric_plates > 0 {
        "First electric plate complete"
    } else {
        "Press steel in an LV bender"
    }
}

pub fn apply(factory: &mut Factory, command: Command) -> Result<(), String> {
    use Command::*;
    let id = match command {
        InsertOne(id, _)
        | FillBoth(id)
        | ReturnSamples(id)
        | Start(id, _)
        | Cancel(id, _)
        | Pause(id, _) => id,
    };
    let bench = bench(factory, id)?;
    match command {
        InsertOne(_, item) => factory.insert(id, item, 1),
        FillBoth(_) => factory.auto_feed(id),
        ReturnSamples(_) if bench.study.is_some() => Err("Study in progress".into()),
        Cancel(_, expected) if bench.study != Some(expected) => Err("Study changed".into()),
        ReturnSamples(_) | Cancel(..) => factory.unload(id),
        Start(..) if bench.paused => Err("Bench paused".into()),
        Start(_, study) => factory.study(id, study),
        Pause(_, paused) => factory.set_paused(id, paused),
    }
}

pub fn panel(factory: &Factory, id: Id) -> Result<Panel, String> {
    use Command::*;
    let bench = bench(factory, id)?;
    let mut panel = Panel::new(
        bench.kind.name(),
        format!(
            "{}/{} studies complete",
            factory.progress.studies.len(),
            factory.studies().len()
        ),
    );
    let mut stocked = false;
    let mut can_fill = false;
    for &(item, _) in wells(factory) {
        let color = if item == Item::RedSample {
            "Red"
        } else {
            "Green"
        };
        let pack = factory.inventory.get(item);
        stocked |= pack > 0;
        let loaded = bench.input.get(item);
        let available = if bench.space(item) == 0 {
            Err("Well full".into())
        } else if pack == 0 {
            Err("None in pack".into())
        } else {
            can_fill = true;
            Ok(())
        };
        panel.rows.push(
            Row::new(
                format!("{color} · {}", item.name()),
                format!("{loaded}/{BUFFER} in well · {pack} in pack"),
            )
            .item(item)
            .cost(Cost::pack(factory, item, 1))
            .button(Button::new("Insert one", InsertOne(id, item), available)),
        );
    }

    let status = if bench.paused {
        "Paused"
    } else if bench.study.is_some() {
        "Studying"
    } else {
        "Idle"
    };
    let fill = if !stocked {
        Err("No samples in pack".into())
    } else if !can_fill {
        Err("Matching wells full".into())
    } else {
        Ok(())
    };
    let (label, load) = if factory.is_demo() {
        ("Sample well", "Fill well")
    } else {
        ("Sample wells", "Fill both")
    };
    let mut controls = Row::new(label, status)
        .button(Button::new(load, FillBoth(id), fill))
        .button(Button::new(
            if bench.paused { "Resume" } else { "Pause" },
            Pause(id, !bench.paused),
            Ok(()),
        ));
    if bench.study.is_none() {
        controls = controls.button(Button::new(
            "Return all",
            ReturnSamples(id),
            (!bench.input.is_empty())
                .then_some(())
                .ok_or_else(|| "Wells empty".into()),
        ));
    }
    panel.rows.push(controls);
    for &study in factory.studies() {
        panel.rows.push(study_row(factory, bench, study));
    }
    Ok(panel)
}

fn study_row(factory: &Factory, station: &Station, study: Study) -> Row {
    if factory.progress.researched(study) {
        return Row::new(format!("{} · complete", study.name()), study.unlocks());
    }
    let seconds = study.seconds();
    let active = station.study == Some(study);
    let detail = if active {
        let elapsed = (station.fraction() * seconds as f32).floor() as u32;
        let state = if station.paused { "paused" } else { "active" };
        format!("{elapsed} / {seconds} s · {state} · {}", study.unlocks())
    } else {
        format!("{} · {seconds} s", study.unlocks())
    };
    let mut row = Row::new(study.name(), detail);
    for &(item, need) in study.cost() {
        row = row.cost(Cost::new(item, station.input.get(item), need));
    }
    if active {
        return row
            .progress(station.fraction())
            .button(Button::new(
                "Cancel & return all",
                Command::Cancel(station.id, study),
                Ok(()),
            ))
            .hint("Cancellation resets progress and returns all samples to your pack.");
    }

    let availability = if station.paused {
        Err("Bench paused".into())
    } else if station.study.is_some() {
        Err("Bench busy".into())
    } else if let Err(hint) = factory.can_study(station.id, study) {
        let (reason, advice) = blocked(factory, station, study, hint);
        row = row.hint(advice);
        Err(reason)
    } else {
        Ok(())
    };
    row.button(Button::new(
        "Start",
        Command::Start(station.id, study),
        availability,
    ))
}

// Display the unmet requirement as a fact. Advice is only available on request.
fn blocked(factory: &Factory, station: &Station, study: Study, hint: String) -> (String, String) {
    if !factory.progress.copper_trial {
        return ("Copper trial pending".into(), hint);
    }
    let mut missing = study
        .requires()
        .iter()
        .filter(|&&s| !factory.progress.researched(s));
    if let Some(first) = missing.next() {
        let reason = match missing.next() {
            Some(second) => format!("{} + {} pending", first.name(), second.name()),
            None => format!("{} pending", first.name()),
        };
        return (reason, hint);
    }
    if study == Study::MaterialHandling && factory.progress.electric_plates == 0 {
        return ("Electric plate trial pending".into(), hint);
    }
    for &(item, need) in study.cost() {
        let loaded = station.input.get(item);
        if loaded >= need {
            continue;
        }
        let pack = factory.inventory.get(item);
        let advice = if pack >= need - loaded {
            let action = if factory.is_demo() {
                "Fill well"
            } else {
                "Fill both"
            };
            format!(
                "{pack} in your pack. {action} loads unlocked samples. Press L over a pack stack to unlock it."
            )
        } else {
            let recipe = if item == Item::RedSample {
                Recipe::RedSample
            } else {
                Recipe::GreenSample
            };
            format!(
                "{} · {} per batch at the {}",
                recipe.name(),
                recipe.output().1,
                recipe
                    .bench()
                    .expect("Sample recipe requires a bench")
                    .name()
            )
        };
        return (format!("{} · {loaded}/{need} in well", item.name()), advice);
    }
    ("Study unavailable".into(), hint)
}

#[cfg(test)]
mod tests {
    use super::{Command::*, *};
    use solfall_sim::{HZ, Item::*, StationKind, Study::*, Tile};

    fn fixture() -> (Factory, Id) {
        with_bench(Factory::default())
    }

    fn with_bench(mut f: Factory) -> (Factory, Id) {
        for (x, kind) in [StationKind::Workbench, StationKind::ResearchBench]
            .into_iter()
            .enumerate()
        {
            for &(item, n) in kind.cost() {
                f.inventory.add(item, n);
            }
            f.place(kind, Tile::new(x as i32, 0, 0)).unwrap();
        }
        let id = f.station_at(Tile::new(1, 0, 0)).unwrap();
        (f, id)
    }

    #[test]
    fn demo_offers_one_well_and_stops_research_at_the_electric_press() {
        let (mut f, id) = with_bench(Factory::first_plate_demo());
        f.progress.copper_trial = true;
        f.inventory.add(RedSample, 20);
        let view = panel(&f, id).unwrap();
        assert_eq!(view.subtitle, "0/4 studies complete");
        assert_eq!(view.rows[0].item, Some(RedSample));
        let load = &view.rows[1].buttons[0];
        assert_eq!(load.label, "Fill well");
        assert_eq!(load.action, FillBoth(id).into());
        assert_eq!(view.rows.len(), 6);
        assert_eq!(view.rows.last().unwrap().label, ElectricalTheory.name());
        apply(&mut f, FillBoth(id)).unwrap();
        for &study in f.studies() {
            apply(&mut f, Start(id, study)).unwrap();
            for _ in 0..study.seconds() * HZ {
                f.tick();
            }
        }
        assert_eq!(panel(&f, id).unwrap().subtitle, "4/4 studies complete");
        assert!(f.stations[&id].input.is_empty());
        assert!(crate::order::panel(&f, id).is_err());
        let craft = crate::station::crafting(&f, 1).unwrap();
        assert!(!craft.rows.iter().any(|row| row.item == Some(GreenSample)));
        assert!(craft.rows.iter().any(|row| row.item == Some(Circuit)));
    }

    #[test]
    fn both_stacks_have_independent_limits_and_idle_return_preserves_the_pack() {
        let (mut f, id) = fixture();
        let fill_reason = |f: &Factory| {
            panel(f, id)
                .unwrap()
                .rows
                .into_iter()
                .flat_map(|row| row.buttons)
                .find(|button| button.action == FillBoth(id).into())
                .unwrap()
                .disabled
        };
        assert_eq!(fill_reason(&f).as_deref(), Some("No samples in pack"));
        f.inventory.add(RedSample, BUFFER + 1);
        f.inventory.add(GreenSample, BUFFER);
        assert_eq!(fill_reason(&f), None);
        apply(&mut f, InsertOne(id, RedSample)).unwrap();
        assert_eq!(f.stations[&id].input.get(RedSample), 1);
        apply(&mut f, FillBoth(id)).unwrap();
        assert_eq!(f.inventory.get(RedSample), 1);
        assert_eq!(f.inventory.get(GreenSample), 0);
        assert_eq!(fill_reason(&f).as_deref(), Some("Matching wells full"));
        assert!(apply(&mut f, InsertOne(id, RedSample)).is_err());
        assert!(apply(&mut f, FillBoth(id)).is_err());
        apply(&mut f, ReturnSamples(id)).unwrap();
        assert_eq!(f.inventory.get(RedSample), BUFFER + 1);
        assert_eq!(f.inventory.get(GreenSample), BUFFER);
        assert!(apply(&mut f, ReturnSamples(id)).is_err());
    }

    #[test]
    fn gated_study_hides_the_solution_and_counts_physical_wells() {
        let (mut f, id) = fixture();
        f.inventory.add(RedSample, 4);
        f.inventory.add(GreenSample, 4);
        let row = study_row(&f, &f.stations[&id], BasicMechanics);
        assert_eq!(row.costs[0].have, 0);
        assert_eq!(row.costs[0].need, 2);
        assert!(row.buttons[0].disabled.is_some());
        assert_eq!(row.hint, f.can_study(id, BasicMechanics).err());
        assert!(!row.detail.contains("Collect"));
        f.progress.copper_trial = true;
        let missing = study_row(&f, &f.stations[&id], BasicMechanics);
        assert_eq!(
            missing.buttons[0].disabled.as_deref(),
            Some("Mechanical sample · 0/2 in well")
        );
        assert!(missing.hint.unwrap().contains("4 in your pack"));
        f.progress.studies.extend([
            BasicMechanics,
            Metalworking,
            PrimitiveMetallurgy,
            ElectricalTheory,
        ]);
        apply(&mut f, FillBoth(id)).unwrap();
        assert!(apply(&mut f, Start(id, MaterialHandling)).is_err());
        f.progress.electric_plates = 1;
        let row = study_row(&f, &f.stations[&id], MaterialHandling);
        assert!(row.buttons[0].disabled.is_none());
        assert!(row.hint.is_none());
        assert_eq!(row.costs.len(), 2);
        assert!(row.costs.iter().all(|c| c.have == 4 && c.need == 4));
    }

    #[test]
    fn electrical_hint_names_the_required_bench_and_both_branches_are_visible() {
        let (mut f, id) = fixture();
        f.progress.copper_trial = true;
        let theory = study_row(&f, &f.stations[&id], ElectricalTheory);
        let reason = theory.buttons[0].disabled.as_deref().unwrap();
        assert!(
            reason.contains(Metalworking.name()) && reason.contains(PrimitiveMetallurgy.name())
        );
        f.progress.studies.extend([
            BasicMechanics,
            Metalworking,
            PrimitiveMetallurgy,
            ElectricalTheory,
        ]);
        f.progress.electric_plates = 1;
        f.inventory.add(RedSample, 4);
        apply(&mut f, FillBoth(id)).unwrap();
        let row = study_row(&f, &f.stations[&id], MaterialHandling);
        assert!(
            row.hint
                .unwrap()
                .contains(StationKind::EngineeringBench.name())
        );
    }

    #[test]
    fn completion_spends_once_and_stale_actions_cannot_cancel_the_next_study() {
        let (mut f, id) = fixture();
        f.progress.copper_trial = true;
        f.inventory.add(RedSample, 8);
        apply(&mut f, FillBoth(id)).unwrap();
        apply(&mut f, Start(id, BasicMechanics)).unwrap();
        assert!(apply(&mut f, Start(id, BasicMechanics)).is_err());
        for _ in 1..BasicMechanics.seconds() * HZ {
            f.tick();
        }
        let running = study_row(&f, &f.stations[&id], BasicMechanics);
        assert!(running.detail.starts_with("14 / 15 s · active"));
        apply(&mut f, Pause(id, true)).unwrap();
        f.tick();
        let view = panel(&f, id).unwrap();
        let paused = view.rows.iter().find(|row| row.progress.is_some()).unwrap();
        assert!(paused.detail.starts_with("14 / 15 s · paused"));
        assert!((0.99..1.).contains(&paused.progress.unwrap()));
        assert_eq!(f.stations[&id].input.get(RedSample), 8);
        apply(&mut f, Pause(id, false)).unwrap();
        f.tick();
        assert!(f.progress.researched(BasicMechanics));
        let complete = study_row(&f, &f.stations[&id], BasicMechanics);
        assert!(complete.label.ends_with("complete"));
        assert!(complete.progress.is_none());
        assert_eq!(f.stations[&id].input.get(RedSample), 6);
        apply(&mut f, Start(id, PrimitiveMetallurgy)).unwrap();
        assert!(apply(&mut f, ReturnSamples(id)).is_err());
        assert!(apply(&mut f, Cancel(id, BasicMechanics)).is_err());
        assert_eq!(f.stations[&id].study, Some(PrimitiveMetallurgy));
        apply(&mut f, Cancel(id, PrimitiveMetallurgy)).unwrap();
        assert_eq!(f.inventory.get(RedSample), 6);
        assert!(!f.progress.researched(PrimitiveMetallurgy));
    }

    #[test]
    fn stale_or_unrelated_station_ids_cannot_change_any_station() {
        let (mut f, id) = fixture();
        let workbench = f.station_at(Tile::new(0, 0, 0)).unwrap();
        f.dismantle(id).unwrap();
        for target in [id, workbench] {
            assert!(panel(&f, target).is_err());
            assert!(apply(&mut f, Pause(target, true)).is_err());
        }
        assert!(!f.stations[&workbench].paused);
    }
}
