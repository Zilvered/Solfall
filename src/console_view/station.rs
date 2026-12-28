//! Station overview uses the console's validated actions and per-machine meters.
use super::{Page, Stat};
use solfall_console::{Action, Panel, inventory, station};
use solfall_sim::{Factory, HZ, Id, Item, LinkKind, Station, StationKind as K};

pub(super) fn page(f: &Factory, id: Id) -> Result<Page, String> {
    page_with_batches(f, id, 1)
}

pub(super) fn page_with_batches(f: &Factory, id: Id, batches: u32) -> Result<Page, String> {
    let s = f.stations.get(&id).ok_or("Station removed")?;
    if s.kind.is_bench() {
        let mut panel = station::crafting_at(f, id, batches)?;
        panel.title = format!("{} #{id}", s.kind.name());
        panel.subtitle = f.status(id);
        let ready = panel
            .rows
            .iter()
            .filter(|r| r.buttons.iter().any(|b| b.disabled.is_none()))
            .count();
        let stats = [
            Stat::new("Batches", batches.to_string()),
            Stat::new("Known recipes", panel.rows.len().to_string()),
            Stat::new("Can make", ready.to_string()),
        ];
        return Ok(Page { panel, stats });
    }

    let mut panel = station::panel(f, id)?;
    // The selected recipe has costs and no Select button. Fold it into the
    // live progress row so both the bill and controls fit on the first page.
    if let Some(recipe) = s.recipe
        && let Some(index) = panel
            .rows
            .iter()
            .position(|r| r.item.is_some() && !r.costs.is_empty() && r.buttons.is_empty())
    {
        let active = panel.rows.remove(index);
        let controls = &mut panel.rows[0];
        controls.item = active.item;
        controls.costs = active.costs;
        let (out, n) = recipe.output();
        controls.detail = format!("{n} × {} · {} ready", out.name(), s.output.get(out));
    }
    if s.recipe.is_some() || s.kind == K::Boiler || !s.output.is_empty() {
        shortcuts(f, id, &mut panel)?;
    }
    let stats = metrics(f, s, &mut panel);
    Ok(Page { panel, stats })
}

fn shortcuts(f: &Factory, id: Id, panel: &mut Panel) -> Result<(), String> {
    use inventory::Command::*;
    // Reuse the pack's stale-action guards, availability and delivery warnings.
    for mut row in inventory::panel(f, Some(id))?.rows {
        match row.buttons.first().map(|button| button.action) {
            Some(Action::Inventory(AutoFeed(_))) => {
                panel.rows[0].buttons.append(&mut row.buttons);
                panel.rows[0].hint = Some(
                    "Open Inventory and Shift-drag across compatible stacks to transfer them."
                        .into(),
                );
            }
            Some(Action::Inventory(ReturnInputs { .. })) => {
                row.buttons[0].label = "Return".into();
                panel.rows.insert(1, row);
            }
            _ => {}
        }
    }
    Ok(())
}

fn metrics(f: &Factory, s: &Station, panel: &mut Panel) -> [Stat; 3] {
    let source = |kind: LinkKind, absent: &str| {
        f.links
            .iter()
            .find(|l| l.to == s.id && l.kind == kind)
            .and_then(|l| f.stations.get(&l.from))
            .map_or_else(
                || absent.to_owned(),
                |a| {
                    let name = match a.kind {
                        K::Intake => "Intake",
                        K::Turbine => "Turbine",
                        _ => a.kind.name(),
                    };
                    format!("{name} #{}", a.id)
                },
            )
    };
    let exits = |kind| {
        f.links
            .iter()
            .filter(|l| l.from == s.id && l.kind == kind)
            .count()
            .to_string()
    };
    let runtime = || Stat::new("Run time", format!("{} s", s.steps_running / u64::from(HZ)));
    match s.kind {
        K::Boiler => [
            Stat::new("Water source", source(LinkKind::Water, "Manual")),
            Stat::new("Steam outlets", exits(LinkKind::Steam)),
            runtime(),
        ],
        K::Turbine => [
            Stat::new("Steam source", source(LinkKind::Steam, "No pipe")),
            Stat::new("LV outlets", exits(LinkKind::Power)),
            runtime(),
        ],
        K::Intake => {
            let boiler = f
                .links
                .iter()
                .find(|l| l.from == s.id && l.kind == LinkKind::Water)
                .and_then(|l| f.stations.get(&l.to));
            // A connected, idle intake can also be waiting on its downstream boiler.
            if !s.paused
                && !s.blocked_vent
                && let Some(b) = boiler
            {
                if b.paused {
                    panel.subtitle = "Boiler paused".into();
                } else if b.blocked_vent {
                    panel.subtitle = "Boiler vent blocked".into();
                } else if !s.running && b.water_litres() < 4. {
                    panel.subtitle = "Intake ready".into();
                }
            }
            [
                Stat::new(
                    "Boiler",
                    boiler.map_or_else(|| "No pipe".into(), |b| format!("#{}", b.id)),
                ),
                Stat::new(
                    "Tank",
                    boiler.map_or_else(|| "—".into(), |b| format!("{:.2} / 4 L", b.water_litres())),
                ),
                runtime(),
            ]
        }
        K::ResearchBench => [
            Stat::new("Red samples", s.input.get(Item::RedSample).to_string()),
            if f.is_demo() {
                Stat::new("Demo goal", solfall_console::research::plate_goal(f))
            } else {
                Stat::new("Green samples", s.input.get(Item::GreenSample).to_string())
            },
            runtime(),
        ],
        K::Crate | K::IndustrialCrate | K::Splitter | K::Merger | K::BeltPost => [
            Stat::new(
                "Stored items",
                s.output
                    .iter()
                    .map(|(_, n)| u64::from(n))
                    .sum::<u64>()
                    .to_string(),
            ),
            Stat::new(
                "Belts in",
                f.links
                    .iter()
                    .filter(|l| l.to == s.id && l.kind == LinkKind::Belt)
                    .count()
                    .to_string(),
            ),
            Stat::new("Belts out", exits(LinkKind::Belt)),
        ],
        _ => [
            Stat::new("Full cycle", format!("{} s", s.seconds())),
            Stat::new("Made here", s.produced.to_string()),
            if s.kind.can_receive(LinkKind::Power) {
                Stat::new("LV source", source(LinkKind::Power, "No cable"))
            } else if s.kind.can_receive(LinkKind::Steam) {
                Stat::new("Steam source", source(LinkKind::Steam, "No pipe"))
            } else {
                runtime()
            },
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use solfall_sim::{Recipe, Study, Tile};

    fn install(f: &mut Factory, kind: K) -> Id {
        for &(item, n) in kind.cost() {
            f.inventory.add(item, n);
        }
        f.place(kind, Tile::new(f.stations.len() as i32, 0, 0))
            .unwrap()
    }

    #[test]
    fn first_row_keeps_active_bill_and_shortcuts_work() {
        let mut f = Factory::default();
        let id = install(&mut f, K::Hearth);
        f.select(id, Recipe::Tin).unwrap();
        f.inventory.add(Item::RawTin, 1);
        f.inventory.add(Item::Coal, 1);
        let p = page(&f, id).unwrap().panel;
        assert_eq!(p.rows[0].label, Recipe::Tin.name());
        assert_eq!(p.rows[0].costs[0].item, Item::RawTin);
        assert_eq!(
            p.rows
                .iter()
                .filter(|r| r.label == Recipe::Tin.name())
                .count(),
            1
        );
        let fill = p.rows[0]
            .buttons
            .iter()
            .find(|b| b.label == "Fill")
            .unwrap();
        solfall_console::apply(&mut f, fill.action).unwrap();
        f.tick();
        let active = page(&f, id).unwrap().panel;
        assert!(active.rows[0].progress.unwrap() > 0.);
        let refund = active
            .rows
            .iter()
            .flat_map(|r| &r.buttons)
            .find(|b| b.label == "Return")
            .unwrap();
        assert!(refund.disabled.is_some());
        for _ in 1..Recipe::Tin.seconds() * HZ {
            f.tick();
        }
        let done = page(&f, id).unwrap().panel;
        assert!(
            !done
                .rows
                .iter()
                .flat_map(|r| &r.buttons)
                .any(|b| b.label.contains("Collect"))
        );
        let inventory = inventory::panel(&f, Some(id)).unwrap();
        let take = inventory
            .rows
            .iter()
            .flat_map(|r| &r.buttons)
            .find(|b| {
                matches!(
                    b.action,
                    Action::Inventory(inventory::Command::TakeOutput {
                        item: Item::Tin,
                        ..
                    })
                )
            })
            .unwrap();
        solfall_console::apply(&mut f, take.action).unwrap();
        assert_eq!(f.inventory.get(Item::Tin), 1);
    }

    #[test]
    fn intake_distinguishes_paused_and_blocked_boiler_from_full_tank() {
        let mut f = Factory::default();
        f.progress.studies.insert(Study::BasicMechanics);
        install(&mut f, K::Workbench);
        let intake = install(&mut f, K::Intake);
        let boiler = install(&mut f, K::Boiler);
        f.inventory.add(Item::Pipe, 1);
        f.connect(intake, boiler, LinkKind::Water).unwrap();
        f.set_paused(boiler, true).unwrap();
        assert_eq!(page(&f, intake).unwrap().panel.subtitle, "Boiler paused");
        f.set_paused(boiler, false).unwrap();
        f.stations.get_mut(&boiler).unwrap().blocked_vent = true;
        assert_eq!(
            page(&f, intake).unwrap().panel.subtitle,
            "Boiler vent blocked"
        );
        f.stations.get_mut(&boiler).unwrap().blocked_vent = false;
        f.inventory.add(Item::Water, 4);
        f.insert(boiler, Item::Water, 4).unwrap();
        f.tick();
        assert_eq!(page(&f, intake).unwrap().panel.subtitle, "Tank full");
    }

    #[test]
    fn workbench_batch_count_controls_quote_and_dispatch() {
        let mut f = Factory::default();
        let id = install(&mut f, K::Workbench);
        f.inventory.add(Item::Wood, 3);
        let view = page_with_batches(&f, id, 3).unwrap();
        let planks = view
            .panel
            .rows
            .iter()
            .find(|r| r.label == Recipe::Plank.name())
            .unwrap();
        assert_eq!(planks.costs[0].need, 3);
        solfall_console::apply(&mut f, planks.buttons[0].action).unwrap();
        assert_eq!(f.inventory.get(Item::Plank), 12);
        f.dismantle(id).unwrap();
        assert!(page(&f, id).is_err());
    }
}
