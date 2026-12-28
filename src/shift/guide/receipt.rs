//! Announce earned milestones once, after returning from a machine or menu.
use super::*;
use crate::shift::{Cue, saves};
use solfall_sim::{
    Item::{Copper, CrushedCopper},
    StationState,
};

pub(super) fn pile(field: &Field) -> Option<Vec3> {
    let p = &field.works.factory.progress;
    if p.copper_trial {
        return None;
    }
    field
        .drops
        .iter()
        .rev()
        .find(|d| match p.paired_ingots() {
            0 => d.stock.get(CrushedCopper) > 0,
            1 => p.other_half(&d.stock, CrushedCopper),
            _ => false,
        })
        .map(|d| d.pose().1.translation)
}

// Only override the usual workshop directions when there is evidence of
// the matching piece. The player can spend the first ingot in the meantime.
pub(super) fn update_entry(field: &Field, mut e: Entry) -> Entry {
    let f = &field.works.factory;
    let p = &f.progress;
    if p.copper_trial {
        return e;
    }
    let found = p.paired_ingots() == 1;
    let (action, target) = if pile(field).is_some() && (found || !steps::trial_in_shop(f)) {
        (
            "Right-click nearby piles until you recover the dropped copper.".into(),
            Destination::DroppedCopper,
        )
    } else if !found {
        return e;
    } else if let Some(s) = f
        .stations
        .values()
        .find(|s| p.other_half(&s.output, Copper))
    {
        (
            format!("Take the matching ingot from {} #{}.", s.kind.name(), s.id),
            Destination::Unit(s.id),
        )
    } else if let Some(s) = f
        .stations
        .values()
        .find(|s| p.other_half(&s.input, CrushedCopper))
    {
        let what = match f.station_state(s.id) {
            StationState::Paused => "P · Resume",
            StationState::VentBlocked => "Clear the vent above",
            StationState::OutputFull => "Clear the output tray at",
            StationState::NeedsService => "Add fuel to",
            _ => "Second piece smelting in",
        };
        (format!("{what} hearth #{}.", s.id), Destination::Unit(s.id))
    } else if let Some(s) = f
        .stations
        .values()
        .find(|s| p.other_half(&s.output, CrushedCopper))
    {
        (
            format!(
                "{} #{} · Take the piece to a Hearth for Smelt crushed copper.",
                s.kind.name(),
                s.id
            ),
            Destination::Unit(s.id),
        )
    } else if p.other_half(&f.inventory, CrushedCopper) {
        // Another ore may already have produced a different pair in a second hearth.
        e = steps::smelt(field, e.title, solfall_sim::Recipe::SmeltCrushed, 1);
        e.costs.clear();
        e.detail = "1/2 collected · The matching piece is in your pack.".into();
        return e;
    } else {
        return e;
    };
    e.costs.clear();
    e.targets = vec![target];
    e.action = action;
    e.detail = if found {
        "1/2 collected · The first ingot still counts if you use it."
    } else {
        "Hearth · Smelt crushed copper · Use both pieces from one ore."
    }
    .into();
    e
}

#[derive(Default)]
pub(in crate::shift) struct Notice {
    last: Option<(u64, u8)>,
    pending: bool,
}

impl Notice {
    fn observe(&mut self, restores: u64, stage: u8, visible: bool) -> bool {
        let last = self.last.replace((restores, stage));
        match last {
            Some((world, before)) if world == restores => self.pending |= stage > before,
            // Restoring an already successful world is not a second unlock.
            _ => self.pending = false,
        }
        visible && std::mem::take(&mut self.pending)
    }
}

pub(in crate::shift) fn notify(
    mut field: ResMut<Field>,
    session: Res<Session>,
    guide: Res<Guide>,
    console: Res<solfall::console_view::ConsoleView>,
    saves: Option<Res<saves::Report>>,
    mut notice: Local<Notice>,
) {
    let visible = !session.paused
        && !session.background
        && !field.build_menu.open
        && !session.pack
        && !guide.open
        && !console.is_open()
        && saves.as_ref().is_none_or(|s| s.recovery == 0);
    let restores = saves.as_ref().map_or(0, |s| s.restores);
    let factory = &field.works.factory;
    // The electric trial always follows both matching copper receipts.
    let pressed = factory.is_demo() && factory.progress.electric_plates > 0;
    let stage = if pressed {
        3
    } else {
        factory.progress.paired_ingots()
    };
    if notice.observe(restores, stage, visible) {
        if pressed {
            field.tell_as(
                Ok("First electric plate   ·   Demo complete\nKeep building   ·   J for workshop goals".into()),
                Cue::Research,
            );
            field.message_until = field.works.factory.ticks + 8 * u64::from(solfall_sim::HZ);
        } else if stage == 2 {
            field.tell_as(
                Ok("Copper doubled   ·   1 ore → 2 ingots\nResearch unlocked".into()),
                Cue::Research,
            );
        } else {
            field.tell(Ok("Copper trial   ·   1/2 ingots collected".into()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plate_notice_waits_for_build_to_close_and_focus_to_return() {
        let mut app = App::new();
        app.insert_resource(Field::new_shift(true))
            .init_resource::<Session>()
            .init_resource::<Guide>()
            .init_resource::<solfall::console_view::ConsoleView>()
            .add_systems(Update, notify);
        app.update();

        {
            let mut field = app.world_mut().resource_mut::<Field>();
            field.build_menu.open = true;
            field.works.factory.progress.electric_plates = 1;
        }
        app.update();
        let announced = |app: &App| {
            app.world()
                .resource::<Field>()
                .message
                .contains("Demo complete")
        };
        assert!(!announced(&app));
        app.world_mut().resource_mut::<Field>().build_menu.open = false;
        app.world_mut().resource_mut::<Session>().background = true;
        app.update();
        assert!(!announced(&app));
        app.world_mut().resource_mut::<Session>().background = false;
        app.update();
        assert!(announced(&app));
    }

    #[test]
    fn waits_for_the_world_and_never_repeats_on_a_restore() {
        let mut n = Notice::default();
        assert!(!n.observe(0, 0, true));
        assert!(n.observe(0, 1, true));
        assert!(!n.observe(0, 1, true));
        assert!(!n.observe(0, 2, false));
        assert!(n.observe(0, 2, true));
        assert!(!n.observe(1, 1, true));
        assert!(!n.observe(1, 2, false));
        assert!(!n.observe(2, 2, true));
        assert!(!n.observe(2, 2, true));
        assert!(!n.observe(3, 0, true));
        assert!(n.observe(3, 2, true));
        assert!(!n.observe(3, 3, false));
        assert!(n.observe(3, 3, true));
        assert!(!n.observe(3, 3, true));
        assert!(!n.observe(4, 3, true));
    }
}
