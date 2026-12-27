//! Show the result of the first steam trial, even if its pieces are separated.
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
            format!(
                "Z · Collect the matching ingot from {} #{}.",
                s.kind.name(),
                s.id
            ),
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
            StationState::OutputFull => "Z · Collect output from",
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
                "Z · Collect the other piece from {} #{}.",
                s.kind.name(),
                s.id
            ),
            Destination::Unit(s.id),
        )
    } else if p.other_half(&f.inventory, CrushedCopper) {
        // Another ore may already have produced a different pair in a second hearth.
        e = steps::smelt(f, e.title, solfall_sim::Recipe::SmeltCrushed, 1);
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
        "Smelt both pieces from one ore and collect both ingots."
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
    fn observe(&mut self, restores: u64, collected: u8, visible: bool) -> bool {
        let last = self.last.replace((restores, collected));
        match last {
            Some((world, before)) if world == restores => self.pending |= collected > before,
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
        && !session.pack
        && !guide.open
        && !console.is_open()
        && saves.as_ref().is_none_or(|s| s.recovery == 0);
    let restores = saves.as_ref().map_or(0, |s| s.restores);
    let collected = field.works.factory.progress.paired_ingots();
    if notice.observe(restores, collected, visible) {
        if collected == 2 {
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
    }
}
