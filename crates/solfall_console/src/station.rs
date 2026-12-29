//! Machine controls and bench crafting. The panel is a snapshot, never a reservation.
use crate::{Button, Cost, Panel, Row, station_at};
use solfall_sim::{Factory, Id, Inventory, LinkKind, Recipe, Station, StationKind};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    Craft {
        recipe: Recipe,
        batches: u32,
    },
    Select {
        id: Id,
        expected: Option<Recipe>,
        recipe: Recipe,
    },
    Pause {
        id: Id,
        kind: StationKind,
        paused: bool,
    },
    Retrofit {
        id: Id,
        target: StationKind,
    },
}

pub fn apply(factory: &mut Factory, command: Command) -> Result<(), String> {
    match command {
        Command::Craft { recipe, batches } => factory.craft(recipe, batches),
        Command::Select {
            id,
            expected,
            recipe,
        } => select(factory, id, expected, recipe, |_, _| Ok(())),
        Command::Pause { id, kind, paused } => {
            // A retrofit reuses the hearth ID. A stale button must not stop the new boiler.
            if station_at(factory, id)?.kind != kind || kind.is_bench() {
                return Err("Station controls changed".into());
            }
            factory.set_paused(id, paused)
        }
        Command::Retrofit { id, target } => {
            retrofit_ready(station_at(factory, id)?)?;
            factory.upgrade(id, target)
        }
    }
}

/// Explicit recipe changes empty a manual hearth. Auto-feed and automated
/// machines retain their usual fuel and output handling.
pub fn select(
    factory: &mut Factory,
    id: Id,
    expected: Option<Recipe>,
    recipe: Recipe,
    reserve: impl FnOnce(&Station, &Inventory) -> Result<(), String>,
) -> Result<(), String> {
    let s = station_at(factory, id)?;
    if s.recipe != expected {
        return Err("Recipe changed".into());
    }
    if s.recipe == Some(recipe) {
        return Ok(());
    }
    between_batches(s)?;
    if s.kind != StationKind::Hearth || (s.input.is_empty() && s.output.is_empty()) {
        return factory.select(id, recipe);
    }
    factory.check_recipe(s.kind, recipe)?;
    // A fuel such as charcoal can also be in the output tray.
    for (item, _) in s.input.iter().chain(s.output.iter()) {
        factory
            .inventory
            .get(item)
            .checked_add(s.input.get(item))
            .and_then(|n| n.checked_add(s.output.get(item)))
            .ok_or("Pack full")?;
    }
    reserve(s, &factory.inventory)?;
    // Keep fuel already burnt as heat. Use normal collection so proof of
    // paired ingots is credited exactly once.
    if !s.input.is_empty() {
        factory.unload(id)?;
    }
    if !factory.stations[&id].output.is_empty() {
        factory.collect(id)?;
    }
    factory.select(id, recipe)
}

/// Check the live batch before a host commits a physical retrofit.
pub fn retrofit_ready(station: &Station) -> Result<(), String> {
    if station.kind != StationKind::Hearth {
        return Err("This retrofit requires a hearth".into());
    }
    between_batches(station)
}

fn between_batches(station: &Station) -> Result<(), String> {
    if station.fraction() == 0. {
        Ok(())
    } else if station.paused {
        Err("Resume the batch or return inputs".into())
    } else {
        Err("Finish the batch or pause and return inputs".into())
    }
}

fn unlocked(factory: &Factory, recipe: Recipe) -> bool {
    factory.allows_recipe(recipe)
        && recipe
            .unlock()
            .is_none_or(|gate| factory.progress.researched(gate))
}

/// Browse known recipes, including those that need a bench yet to be built.
pub fn crafting(factory: &Factory, batches: u32) -> Result<Panel, String> {
    let mut panel = Panel::new("Crafting", format!("Batches · {batches}"));
    panel.rows = crafting_rows(factory, batches, Recipe::ALL)?;
    Ok(panel)
}

/// Show only recipes made at the open bench. The host checks reach on use.
pub fn crafting_at(factory: &Factory, id: Id, batches: u32) -> Result<Panel, String> {
    let kind = station_at(factory, id)?.kind;
    if !kind.is_bench() {
        return Err("Choose a crafting bench".into());
    }
    let mut panel = Panel::new(format!("{} #{id}", kind.name()), factory.status(id));
    panel.rows = crafting_rows(factory, batches, kind.recipes())?;
    Ok(panel)
}

fn crafting_rows(factory: &Factory, batches: u32, recipes: &[Recipe]) -> Result<Vec<Row>, String> {
    if batches == 0 {
        return Err("Minimum batch size is one".into());
    }
    let mut rows = Vec::new();
    for &recipe in recipes {
        let Some(bench) = recipe.bench() else {
            continue;
        };
        if !unlocked(factory, recipe) {
            continue;
        }
        let total = |n: u32| n.checked_mul(batches).ok_or("Batch too large");
        let (out, n) = recipe.output();
        let method = bench.name();
        let mut row = Row::new(
            recipe.name(),
            format!("{method} · {} × {}", total(n)?, out.name()),
        )
        .item(out);
        for &(item, count) in recipe.inputs() {
            row = row.cost(Cost::pack(factory, item, total(count)?));
        }
        rows.push(row.button(Button::new(
            "Craft",
            Command::Craft { recipe, batches },
            factory.can_craft(recipe, batches),
        )));
    }
    Ok(rows)
}

pub fn panel(factory: &Factory, id: Id) -> Result<Panel, String> {
    let s = station_at(factory, id)?;
    if s.kind.is_bench() {
        return crafting_at(factory, id, 1);
    }
    let subtitle = if s.kind == StationKind::ResearchBench {
        // The general status includes the next objective. Keep that behind a hint.
        if s.paused {
            "Research paused".into()
        } else if let Some(study) = s.study {
            format!("{} · {}%", study.name(), (s.fraction() * 100.) as u32)
        } else if factory.is_demo() && factory.progress.studies.len() == factory.studies().len() {
            crate::research::plate_goal(factory).into()
        } else if factory.progress.complete {
            "First Shift complete".into()
        } else if factory.progress.order_active {
            format!(
                "Instrument coils · {}/{}",
                factory.progress.coils,
                solfall_sim::ORDER_SIZE
            )
        } else {
            format!("{} studies complete", factory.progress.studies.len())
        }
    } else {
        factory.status(id)
    };
    let mut panel = Panel::new(format!("{} #{id}", s.kind.name()), subtitle);

    let label = s
        .recipe
        .map(Recipe::name)
        .or_else(|| s.study.map(|study| study.name()))
        .unwrap_or(s.kind.name());
    let seconds = s.seconds();
    let detail = match s.kind {
        StationKind::Boiler => format!("Warm-up · {}%", (s.fraction() * 100.) as u32),
        _ if seconds > 0 => format!("{seconds} s cycle · {} total produced", s.produced),
        _ => format!(
            "{} input stacks · {} output stacks",
            s.input.iter().count(),
            s.output.iter().count()
        ),
    };
    let mut controls = Row::new(label, detail).button(Button::new(
        if s.paused { "Resume" } else { "Pause" },
        Command::Pause {
            id,
            kind: s.kind,
            paused: !s.paused,
        },
        Ok(()),
    ));
    if seconds > 0 {
        controls = controls.progress(s.fraction());
    }
    panel.rows.push(controls);
    meters(&mut panel, s);
    if s.kind == StationKind::Hearth {
        retrofits(&mut panel, factory, s);
    }
    for &recipe in s.kind.recipes() {
        if !unlocked(factory, recipe) {
            continue;
        }
        let (out, n) = recipe.output();
        // Inputs are the machine's actual slots. An empty slot doesn't forbid recipe selection.
        let mut row = Row::new(
            recipe.name(),
            format!("{n} × {} · {} ready", out.name(), s.output.get(out)),
        )
        .item(out);
        for &(item, count) in recipe.inputs() {
            row = row.cost(Cost::new(item, s.input.get(item), count));
        }
        if s.recipe == Some(recipe) {
            row.detail.push_str(" · Selected");
        } else {
            let select = Command::Select {
                id,
                expected: s.recipe,
                recipe,
            };
            row = row
                .button(Button::new("Select", select, between_batches(s)))
                .hint(if s.kind == StationKind::Hearth {
                    "Changing recipes returns inputs, unused fuel and finished goods to your pack."
                } else {
                    "Changing recipes returns incompatible ingredients to your pack."
                });
        }
        panel.rows.push(row);
    }
    Ok(panel)
}

fn meters(panel: &mut Panel, s: &Station) {
    match s.kind {
        StationKind::Boiler => {
            panel.rows.push(
                Row::new("Water tank", format!("{:.2} / 4 L", s.water_litres()))
                    .progress(s.water_litres() / 4.),
            );
            panel.rows.push(Row::new(
                "Firebox",
                format!("{:.2} coal equivalent", s.fuel_coal()),
            ));
            panel.rows.push(Row::new(
                "Steam delivered",
                format!(
                    "{:.2} total · {} s left in turn",
                    s.steam_units(),
                    s.turn_left()
                ),
            ));
        }
        StationKind::Hearth => panel.rows.push(Row::new(
            "Firebox",
            format!("{} smelts left on charge", s.smelts_left()),
        )),
        StationKind::Drill => {
            if let Some((ore, count)) = s.deposit {
                let supply = if count == solfall_sim::INFINITE_RESERVE {
                    "Infinite deposit".into()
                } else {
                    format!("{count} left in deposit")
                };
                panel.rows.push(Row::new(ore.name(), supply).item(ore));
            }
        }
        _ => {}
    }
    if s.kind.can_receive(LinkKind::Steam) {
        panel.rows.push(Row::new(
            "Steam used",
            format!("{:.2} total", s.steam_units()),
        ));
    }
    if s.kind.can_receive(LinkKind::Power) || s.kind == StationKind::Turbine {
        let role = if s.kind == StationKind::Turbine {
            "supplied"
        } else {
            "used"
        };
        panel.rows.push(Row::new(
            "Electricity",
            format!("{} LV {role}", s.power_used),
        ));
    }
}

fn retrofits(panel: &mut Panel, factory: &Factory, s: &Station) {
    for target in [StationKind::Boiler, StationKind::FirebrickFurnace] {
        let mut row = Row::new(target.name(), "Retrofit · stock and routes refunded")
            .hint("The hearth stays in place. Unspent smelts carry to the next hearth.");
        for &(item, n) in target.upgrade_cost() {
            row = row.cost(Cost::pack(factory, item, n));
        }
        let available = retrofit_ready(s).and_then(|()| factory.can_upgrade(s.id, target));
        panel.rows.push(row.button(Button::new(
            "Retrofit",
            Command::Retrofit { id: s.id, target },
            available,
        )));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Action;
    use solfall_sim::{HZ, Item, Study, Tile};

    fn install(f: &mut Factory, kind: StationKind) -> Id {
        for &(item, n) in kind.cost() {
            f.inventory.add(item, n);
        }
        f.place(kind, Tile::new(f.stations.len() as i32, 0, 0))
            .unwrap()
    }

    fn find<'a>(panel: &'a Panel, name: &str) -> &'a Row {
        panel.rows.iter().find(|r| r.label == name).unwrap()
    }

    fn command(row: &Row) -> Command {
        let button = &row.buttons[0];
        assert_eq!(button.disabled, None);
        let Action::Station(command) = button.action else {
            panic!("unexpected action");
        };
        command
    }

    #[test]
    fn drill_panel_distinguishes_infinite_deposits_from_finite_seams() {
        let mut f = Factory::default();
        f.progress.studies.insert(Study::PoweredExtraction);
        for (reserve, label) in [
            (solfall_sim::INFINITE_RESERVE, "Infinite deposit"),
            (37, "37 left in deposit"),
        ] {
            let id = install(&mut f, StationKind::Drill);
            f.set_deposit(id, Item::RawCopper, reserve).unwrap();
            let p = panel(&f, id).unwrap();
            assert_eq!(find(&p, Item::RawCopper.name()).detail, label);
        }
    }

    #[test]
    fn crafting_quotes_exact_totals_and_rechecks_pack_and_workbench() {
        let mut f = Factory::default();
        f.inventory.add(Item::Wood, 2);
        assert!(crafting(&f, 0).is_err());
        assert!(crafting(&f, u32::MAX).is_err());
        let label = Recipe::Plank.name();
        assert!(
            find(&crafting(&f, 2).unwrap(), label).buttons[0]
                .disabled
                .is_some()
        );
        let id = install(&mut f, StationKind::Workbench);
        assert!(panel(&f, id).unwrap().rows.iter().any(|r| r.label == label));
        let p = crafting(&f, 2).unwrap();
        let row = find(&p, label);
        assert_eq!((row.costs[0].have, row.costs[0].need), (2, 2));
        assert!(!p.rows.iter().any(|r| r.label == Recipe::Motor.name()));
        let make = command(row);
        apply(&mut f, make).unwrap();
        assert_eq!(f.inventory.get(Item::Plank), 8);
        assert!(apply(&mut f, make).is_err());
        f.inventory.add(Item::Wood, 2);
        f.dismantle(id).unwrap();
        assert!(apply(&mut f, make).is_err());
    }

    #[test]
    fn bench_panels_keep_tools_and_parts_separate_and_reject_stale_crafts() {
        let mut f = Factory::default();
        let work = install(&mut f, StationKind::Workbench);
        let parts = install(&mut f, StationKind::MechanicalBench);
        let hearth = install(&mut f, StationKind::Hearth);
        for &(item, n) in Recipe::Pick.inputs() {
            f.inventory.add(item, n);
        }
        let tools = panel(&f, work).unwrap();
        let hardware = crafting_at(&f, parts, 2).unwrap();
        assert_eq!(tools.rows[0].item, Some(Item::Pick));
        assert_eq!(hardware.rows[0].item, Some(Item::Pipe));
        assert_eq!(hardware.rows[0].costs[0].need, 4);
        assert!(!tools.rows.iter().any(|r| r.item == Some(Item::Pipe)));
        assert!(!hardware.rows.iter().any(|r| r.item == Some(Item::Pick)));
        assert!(crafting_at(&f, hearth, 1).is_err());

        let pick = command(&tools.rows[0]);
        f.dismantle(work).unwrap();
        let before = f.clone();
        assert!(crafting_at(&f, work, 1).is_err());
        assert!(apply(&mut f, pick).is_err());
        assert_eq!(f, before);
    }

    #[test]
    fn selecting_a_crusher_job_returns_leftovers_and_only_loads_the_chosen_ore() {
        use crate::inventory::{self, Command::AutoFeed};
        let mut f = Factory::default();
        install(&mut f, StationKind::Workbench);
        let id = install(&mut f, StationKind::Crusher);
        f.inventory.add(Item::RawTin, 2);
        f.inventory.add(Item::RawIron, 2);
        for recipe in [Recipe::CrushedTin, Recipe::CrushedIron] {
            let p = panel(&f, id).unwrap();
            let row = find(&p, recipe.name());
            let ore = recipe.inputs()[0].0;
            assert_eq!(row.costs, [Cost::new(ore, 0, 1)]);
            assert_eq!(row.item, Some(recipe.output().0));
            apply(&mut f, command(row)).unwrap();
            let port = (&f.stations[&id]).into();
            inventory::apply_available(&mut f, AutoFeed(port), |_| 1).unwrap();
            assert!(f.stations[&id].input.iter().eq([(ore, 1)]));
        }
        assert_eq!(f.inventory.get(Item::RawTin), 2);
        assert_eq!(f.inventory.get(Item::RawIron), 1);
    }

    #[test]
    fn stale_buttons_cannot_cancel_a_batch_or_pause_a_retrofitted_station() {
        let mut f = Factory::default();
        let id = install(&mut f, StationKind::Hearth);
        for &(item, n) in StationKind::Boiler.upgrade_cost() {
            f.inventory.add(item, n);
        }
        let p = panel(&f, id).unwrap();
        let pause = command(&p.rows[0]);
        let convert = command(find(&p, StationKind::Boiler.name()));
        let tin = command(find(&p, Recipe::Tin.name()));
        for item in [Item::RawCopper, Item::Coal] {
            f.inventory.add(item, 1);
            f.insert(id, item, 1).unwrap();
        }
        f.tick();
        let before = f.clone();
        assert!(apply(&mut f, convert).is_err());
        assert!(apply(&mut f, tin).is_err());
        assert_eq!(f, before);
        apply(&mut f, pause).unwrap();
        let paused = panel(&f, id).unwrap();
        assert!(
            find(&paused, StationKind::Boiler.name()).buttons[0]
                .disabled
                .is_some()
        );
        assert_eq!(
            find(&paused, Recipe::Tin.name()).buttons[0]
                .disabled
                .as_deref(),
            Some("Resume the batch or return inputs")
        );
        f.tick();
        assert_eq!(f.stations[&id].fraction(), before.stations[&id].fraction());
        apply(&mut f, command(&paused.rows[0])).unwrap();
        for _ in 1..Recipe::Copper.seconds() * HZ {
            f.tick();
        }
        apply(&mut f, tin).unwrap();
        assert_eq!(f.inventory.get(Item::Copper), 1);
        assert!(f.stations[&id].output.is_empty());
        let stale = command(find(&p, Recipe::Glass.name()));
        assert!(apply(&mut f, stale).is_err());
        assert_eq!(f.stations[&id].recipe, Some(Recipe::Tin));
        let next = panel(&f, id).unwrap();
        apply(&mut f, command(find(&next, StationKind::Boiler.name()))).unwrap();
        assert_eq!(f.inventory.get(Item::Copper), 1);
        assert_eq!(f.inventory.get(Item::Valve), 0);
        assert_eq!(f.inventory.get(Item::Casing), 0);
        assert!(apply(&mut f, pause).is_err());
        assert!(!f.stations[&id].paused);
        let boiler = panel(&f, id).unwrap();
        assert_eq!(boiler.subtitle, f.status(id));
        assert_eq!(find(&boiler, "Water tank").progress, Some(0.));
    }

    #[test]
    fn assembler_keeps_its_cycle_for_recipes_also_made_instantly_by_hand() {
        let mut f = Factory::default();
        f.progress.studies.insert(Study::AutomatedAssembly);
        let id = install(&mut f, StationKind::Assembler);
        let p = panel(&f, id).unwrap();
        let cmd = command(find(&p, Recipe::RedSample.name()));
        apply(&mut f, cmd).unwrap();
        assert_eq!(f.stations[&id].recipe, Some(Recipe::RedSample));
        assert!(panel(&f, id).unwrap().rows[0].detail.contains("10 s"));
        assert!(
            apply(
                &mut f,
                Command::Select {
                    id,
                    expected: Some(Recipe::RedSample),
                    recipe: Recipe::DrillHead
                }
            )
            .is_err()
        );
    }

    #[test]
    fn the_last_tick_is_required_before_the_bench_shows_completion() {
        let mut f = Factory::default();
        install(&mut f, StationKind::Workbench);
        let id = install(&mut f, StationKind::ResearchBench);
        f.progress.copper_trial = true;
        let study = Study::BasicMechanics;
        for &(item, n) in study.cost() {
            f.inventory.add(item, n);
            f.insert(id, item, n).unwrap();
        }
        f.study(id, study).unwrap();
        for _ in 1..study.seconds() * HZ {
            f.tick();
        }
        assert!(panel(&f, id).unwrap().subtitle.ends_with("99%"));
        f.tick();
        assert!(f.progress.researched(study));
    }

    #[test]
    fn bench_status_reports_evidence_without_revealing_objectives() {
        let mut f = Factory::default();
        install(&mut f, StationKind::Workbench);
        let id = install(&mut f, StationKind::ResearchBench);
        assert_eq!(panel(&f, id).unwrap().subtitle, "0 studies complete");
        f.progress.order_active = true;
        f.progress.coils = 5;
        assert_eq!(panel(&f, id).unwrap().subtitle, "Instrument coils · 5/6");
        f.set_paused(id, true).unwrap();
        assert_eq!(panel(&f, id).unwrap().subtitle, "Research paused");
    }

    #[test]
    fn operating_status_tracks_missing_feed_power_pause_and_blocked_output() {
        let mut f = Factory::default();
        f.progress.studies.insert(Study::ElectricalTheory);
        let id = install(&mut f, StationKind::Bender);
        assert!(panel(&f, id).unwrap().subtitle.contains(Item::Steel.name()));
        f.inventory.add(Item::Steel, 1);
        f.insert(id, Item::Steel, 1).unwrap();
        f.tick();
        let offline = panel(&f, id).unwrap();
        assert!(offline.subtitle.contains(LinkKind::Power.name()));
        apply(&mut f, command(&offline.rows[0])).unwrap();
        let paused = panel(&f, id).unwrap();
        assert_eq!(paused.subtitle, "Paused");
        apply(&mut f, command(&paused.rows[0])).unwrap();
        f.stations
            .get_mut(&id)
            .unwrap()
            .output
            .add(Item::SteelPlate, solfall_sim::BUFFER);
        let blocked = panel(&f, id).unwrap();
        assert_eq!(blocked.subtitle, "Output full");
        assert_eq!(blocked.rows[0].progress, Some(0.));
    }
}
