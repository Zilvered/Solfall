//! Research desk. Keep action identity and opt-in hints attached when the rows move.
use super::{Page, Stat};
use solfall_console::{
    Action::Research,
    research::{self, Command::*},
};
use solfall_sim::{BUFFER, Factory, Id, Item};

pub(super) fn page(f: &Factory, id: Id) -> Result<Page, String> {
    let mut panel = research::panel(f, id)?;
    let bench = &f.stations[&id]; // panel validates both the id and station kind
    let mut ready = 0;
    for row in &mut panel.rows {
        let Some(button) = row.buttons.first_mut() else {
            continue;
        };
        match button.action {
            Research(InsertOne(_, item)) => {
                // Loaded stock stays visible in the header on every page.
                row.detail = format!("{} in pack", f.inventory.get(item));
            }
            Research(Start(..)) if button.disabled.is_none() => ready += 1,
            Research(Start(_, study))
                if bench.study.is_none() && !bench.paused && f.progress.copper_trial =>
            {
                // The simulation stops at the first missing study. The footer has
                // room for both names when a branch needs two prerequisites.
                if let &[a, b] = study.requires()
                    && !f.progress.researched(a)
                    && !f.progress.researched(b)
                {
                    button.disabled = Some(format!("{} + {} pending", a.name(), b.name()));
                }
            }
            _ => {}
        }
    }
    // Rank by typed action, never by translated labels. Preserve catalog order
    // among equal choices, including the two independent late studies.
    panel.rows.sort_by_key(|row| {
        let Some(button) = row.buttons.first() else {
            return 7;
        };
        match button.action {
            Research(Cancel(..)) => 0,
            Research(Start(..)) if button.disabled.is_none() => 1,
            Research(FillBoth(_)) => 2,
            Research(InsertOne(_, item)) if bench.input.get(item) > 0 => 3,
            Research(InsertOne(..)) if button.disabled.is_none() => 4,
            Research(Start(..)) => 5,
            _ => 6,
        }
    });
    let activity = if let Some(study) = bench.study {
        let seconds = study.seconds();
        let left = seconds - (bench.fraction() * seconds as f32).floor() as u32;
        Stat::new(
            if bench.paused { "Paused" } else { "Time left" },
            format!("{left} s"),
        )
    } else {
        Stat::new("Ready to start", ready.to_string())
    };
    let well = |item| format!("{} / {BUFFER}", bench.input.get(item));
    Ok(Page {
        panel,
        stats: [
            activity,
            Stat::new("Red well", well(Item::RedSample)),
            Stat::new("Green well", well(Item::GreenSample)),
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
        let first = &view.panel.rows[0];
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
            view.panel.rows[0].buttons[0].action,
            Research(Start(id, Metalworking))
        );
        assert_eq!(
            view.panel.rows[1].buttons[0].action,
            Research(Start(id, PrimitiveMetallurgy))
        );
        assert_eq!(view.panel.rows[3].item, Some(Item::RedSample));
        assert!(
            view.panel
                .rows
                .last()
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
        assert!(view.panel.rows[0].progress.is_some());
        let resume = view.panel.rows[1]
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
