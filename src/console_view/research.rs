//! Research desk. Keep the catalogue in a fixed order while the wells change.
use super::{Page, Row, Screen, Stat};
use solfall_console::{
    Action::Research,
    research::{self, Command, Command::*},
};
use solfall_sim::{BUFFER, Factory, Id, Item};

// Expected indices for the full-game control tests.
#[cfg(test)]
pub(super) const CONTROLS: usize = 2;
#[cfg(test)]
pub(super) const FIRST: usize = CONTROLS + 1;

pub(super) fn ready(row: &Row) -> bool {
    row.buttons
        .first()
        .is_some_and(|b| b.disabled.is_none() && matches!(b.action, Research(Start(..))))
}

pub(super) fn next(rows: &[Row]) -> Option<usize> {
    // The study catalogue is in prerequisite order. If nothing is funded
    // yet, the first unfinished study is the next goal.
    rows.iter()
        .enumerate()
        .filter(|(_, row)| {
            row.buttons
                .first()
                .is_some_and(|b| matches!(b.action, Research(Start(..) | Cancel(..))))
        })
        .min_by_key(|(_, row)| (row.progress.is_none(), !ready(row)))
        .map(|(i, _)| i)
}

impl Screen {
    pub(super) fn first_study(&self) -> usize {
        // Sample wells, then one shared row of controls, then the catalogue.
        self.wells + 1
    }

    pub(super) fn refresh_study(&mut self, page: &Page) {
        let rows = &page.panel.rows;
        if let Some(previous) = self.study {
            if self.rows()[previous].progress.is_none() || !rows[previous].buttons.is_empty() {
                return;
            }
            self.notice = format!(
                "{} complete",
                self.studies[previous - self.first_study()].name()
            );
        }
        let study = next(rows).unwrap_or(rows.len() - 1);
        self.study = Some(study);
        let fill = &rows[self.wells].buttons[0];
        self.row = if rows[study].progress.is_none()
            && !rows[study].buttons.is_empty()
            && !ready(&rows[study])
            && fill.disabled.is_none()
        {
            self.wells
        } else {
            study
        };
        self.column = 0;
        self.hint = 0;
    }
}

pub(super) fn feedback(command: Command) -> String {
    match command {
        InsertOne(_, item) => format!("{} added", item.name()),
        FillBoth(_) => "Available samples loaded".into(),
        Pause(_, true) => "Research paused".into(),
        Pause(_, false) => "Research resumed".into(),
        Start(_, study) => format!("{} started", study.name()),
        ReturnSamples(_) => "Samples returned to pack".into(),
        Cancel(_, study) => format!("{} cancelled · All samples returned to pack", study.name()),
    }
}

pub(super) fn restrict(page: &mut Page, wells: usize, available: impl Fn(Item) -> u32) {
    let (wells, controls) = page.panel.rows.split_at_mut(wells);
    let mut can_fill = false;
    for row in wells {
        // These costs describe single transfers from the pack. Leave the
        // separate study bills alone, since they debit only the wells.
        let pack = row.costs[0];
        let free = available(pack.item);
        if free < pack.have {
            row.detail = format!("{free} + {} locked", pack.have - free);
            if free == 0 && row.buttons[0].disabled.is_none() {
                row.buttons[0].disabled =
                    Some(format!("Unlock {} in the pack with L", pack.item.name()));
            }
        }
        can_fill |= row.buttons[0].disabled.is_none();
    }
    let fill = &mut controls[0].buttons[0];
    if !can_fill && fill.disabled.is_none() {
        fill.disabled = Some("Unlock samples in the pack with L".into());
    }
}

pub(super) fn page(f: &Factory, id: Id) -> Result<Page, String> {
    let mut panel = research::panel(f, id)?;
    let bench = &f.stations[&id];
    for row in &mut panel.rows[..research::wells(f).len()] {
        row.detail = row.costs[0].have.to_string();
    }
    let activity = if let Some(study) = bench.study {
        let seconds = study.seconds();
        let left = seconds - (bench.fraction() * seconds as f32).floor() as u32;
        let state = if bench.paused { "Paused" } else { "Time left" };
        panel.subtitle.push_str(&format!(
            "     /     {}    ·    {state}   {left} s",
            study.name()
        ));
        Stat::new(state, format!("{left} s"))
    } else {
        let ready = panel.rows.iter().filter(|row| ready(row)).count();
        if bench.paused {
            panel.subtitle.push_str("     /     Bench paused");
        } else if ready > 0 {
            panel
                .subtitle
                .push_str(&format!("     /     {ready} ready to start"));
        } else if !f.is_demo() && f.progress.studies.len() == f.studies().len() {
            panel
                .subtitle
                .push_str("     /     Open Order to inspect the instrument");
        }
        Stat::new("Ready to start", ready.to_string())
    };
    let well = |item| format!("{} / {BUFFER}", bench.input.get(item));
    Ok(Page {
        panel,
        stats: [
            activity,
            Stat::new("Red well", well(Item::RedSample)),
            if f.is_demo() {
                let detail = if f.progress.electric_plates > 0 {
                    "Keep building. F7 selects a manual slot. F6 saves."
                } else {
                    "Power the LV bender with a steam turbine and feed it one steel ingot. Hammered plates do not count."
                };
                Stat::new(research::plate_goal(f), detail)
            } else {
                Stat::new("Green well", well(Item::GreenSample))
            },
        ],
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use solfall_console::apply;
    use solfall_sim::{HZ, StationKind, Study::*, Tile};

    fn fixture() -> (Factory, Id) {
        let mut f = Factory::default();
        for (i, kind) in [StationKind::Workbench, StationKind::ResearchBench]
            .into_iter()
            .enumerate()
        {
            for &(item, count) in kind.cost() {
                f.inventory.add(item, count);
            }
            f.place(kind, Tile::new(i as i32, 0, 0)).unwrap();
        }
        let id = f.station_at(Tile::new(1, 0, 0)).unwrap();
        f.progress.copper_trial = true;
        f.inventory.add(Item::RedSample, 8);
        apply(&mut f, FillBoth(id).into()).unwrap();
        (f, id)
    }

    #[test]
    fn priority_preserves_action_ids_costs_and_hidden_hints() {
        let (mut f, id) = fixture();
        let view = page(&f, id).unwrap();
        let electrical = view
            .panel
            .rows
            .iter()
            .find(|r| r.label == ElectricalTheory.name())
            .unwrap();
        let reason = electrical.buttons[0].disabled.as_ref().unwrap();
        assert!(
            reason.contains(Metalworking.name()) && reason.contains(PrimitiveMetallurgy.name())
        );
        assert!(
            !electrical
                .detail
                .contains(electrical.hint.as_deref().unwrap())
        );
        let first = &view.panel.rows[next(&view.panel.rows).unwrap()];
        assert_eq!(first.buttons[0].action, Research(Start(id, BasicMechanics)));
        assert_eq!((first.costs[0].have, first.costs[0].need), (8, 2));
        apply(&mut f, first.buttons[0].action).unwrap();
        for _ in 0..BasicMechanics.seconds() * HZ {
            f.tick();
        }
        let view = page(&f, id).unwrap();
        assert_eq!(view.stats[0].value, "2");
        assert_eq!(view.stats[1].value, "6 / 64");
        assert_eq!(
            view.panel.rows[next(&view.panel.rows).unwrap()].buttons[0].action,
            Research(Start(id, Metalworking))
        );
        assert_eq!(
            view.panel.rows[FIRST + 2].buttons[0].action,
            Research(Start(id, PrimitiveMetallurgy))
        );
        assert_eq!(view.panel.rows[0].item, Some(Item::RedSample));
        assert!(
            view.panel
                .rows
                .get(FIRST)
                .unwrap()
                .label
                .contains(BasicMechanics.name())
        );
    }

    #[test]
    fn paused_last_tick_shows_time_and_resume_without_charging_wells() {
        let (mut f, id) = fixture();
        apply(&mut f, Start(id, BasicMechanics).into()).unwrap();
        for _ in 1..BasicMechanics.seconds() * HZ {
            f.tick();
        }
        apply(&mut f, Pause(id, true).into()).unwrap();
        let view = page(&f, id).unwrap();
        assert_eq!(view.stats[0].label, "Paused");
        assert_eq!(view.stats[0].value, "1 s");
        assert_eq!(view.stats[1].value, "8 / 64");
        assert!(view.panel.rows[FIRST].progress.is_some());
        let resume = view.panel.rows[CONTROLS]
            .buttons
            .iter()
            .find(|b| b.action == Research(Pause(id, false)))
            .unwrap();
        apply(&mut f, resume.action).unwrap();
        f.tick();
        assert!(f.progress.researched(BasicMechanics));
        assert_eq!(f.stations[&id].input.get(Item::RedSample), 6);
        f.dismantle(id).unwrap();
        assert!(page(&f, id).is_err());
    }
}
