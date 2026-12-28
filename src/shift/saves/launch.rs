//! The title owns input and keeps Gameplay stopped until Entering.
//! Loading still polls the same checkpoint worker as an in-game F9.
use super::{Event, Field, Files, Live, Player, Report, Site, Valley, selected};
pub use crate::checkpoint::SlotInfo;
use bevy::prelude::*;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Phase {
    #[default]
    Scanning,
    Ready,
    Loading,
    Recovery(u8),
    Entering,
}

#[derive(Clone, Copy, Debug)]
pub enum Request {
    /// Selected manual slot and zero-based valley layout.
    New(u8, u8),
    Load(u8),
    Recover,
    Cancel,
}

#[derive(Resource, Debug)]
pub struct Gateway {
    /// Auto is index 0. A metadata error does not mean the slot is empty.
    pub slots: [Result<Option<SlotInfo>, String>; 4],
    pub request: Option<Request>,
    pub phase: Phase,
    pub error: String,
}

impl Default for Gateway {
    fn default() -> Self {
        Self {
            slots: std::array::from_fn(|_| Ok(None)),
            request: None,
            phase: Phase::Scanning,
            error: String::new(),
        }
    }
}

impl Gateway {
    fn scan(files: &Files) -> [Result<Option<SlotInfo>, String>; 4] {
        std::array::from_fn(|i| {
            files
                .jobs
                .info(selected(i as u8))
                .map_err(|e| e.to_string())
        })
    }

    fn fail(&mut self, reason: impl Into<String>) {
        self.phase = Phase::Ready;
        self.error = reason.into();
    }
}

pub(super) fn update(
    mut gateway: ResMut<Gateway>,
    mut files: ResMut<Files>,
    mut report: ResMut<Report>,
    mut live: Live,
) {
    // Requests are edges. Never carry a click made during Loading into
    // Recovery, or replay it after entering the world.
    let request = gateway.request;
    if request.is_some() {
        gateway.request = None;
    }
    let snapshot = match (gateway.phase, request) {
        (Phase::Scanning, _) | (Phase::Recovery(_), Some(Request::Cancel)) => {
            files.confirmation = None;
            report.recovery = 0;
            gateway.slots = Gateway::scan(&files);
            gateway.phase = Phase::Ready;
            return;
        }
        (Phase::Ready, Some(Request::New(slot, layout))) => {
            if !(1..=3).contains(&slot) || layout > 2 {
                return gateway.fail("Choose a manual slot and a valley.");
            }
            // Another window may have saved since this menu opened. Never
            // act on stale consent for the manual slot or the shared autosave.
            let previous = std::mem::replace(&mut gateway.slots, Gateway::scan(&files));
            if [slot as usize, 0]
                .iter()
                .any(|&i| previous[i] != gateway.slots[i])
            {
                return gateway.fail("Saves changed. Check the updated slots and choose again.");
            }
            if gateway.slots[slot as usize].is_err() {
                return gateway.fail("Choose a readable manual slot.");
            }
            live.enter(
                Field::new_shift(live.field.works.factory.is_demo()),
                Valley::new(layout),
                Player::in_valley(),
                Site::default(),
                &mut files,
            );
            report.slot = slot;
            report.layout = layout;
            gateway.error.clear();
            gateway.phase = Phase::Entering;
            return;
        }
        (Phase::Ready, Some(Request::Load(slot))) => {
            if let Err(reason) = files.jobs.load(selected(slot)) {
                return gateway.fail(reason);
            }
            report.slot = slot;
            report.busy = true;
            gateway.error.clear();
            gateway.phase = Phase::Loading;
            return;
        }
        (Phase::Loading, _) => {
            let Some(event) = files.jobs.poll() else {
                return;
            };
            report.busy = false;
            match event {
                Event::Ready(_, snapshot, 0) => snapshot,
                Event::Ready(_, snapshot, backup) => {
                    files.confirmation = Some(snapshot);
                    report.recovery = backup;
                    gateway.phase = Phase::Recovery(backup);
                    return;
                }
                Event::Failed(_, reason) => return gateway.fail(reason),
                Event::Saved(_) => return gateway.fail("Expected a saved world to load."),
            }
        }
        (Phase::Recovery(_), Some(Request::Recover)) => {
            report.recovery = 0;
            let Some(snapshot) = files.confirmation.take() else {
                return gateway.fail("Choose a backup again.");
            };
            snapshot
        }
        _ => return,
    };
    match live.restore(snapshot, &mut report, &mut files) {
        Ok(message) => {
            live.tell(Ok(message));
            gateway.phase = Phase::Entering;
        }
        Err(reason) => gateway.fail(reason),
    }
}
