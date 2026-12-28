//! Manual writes from the pause menu. The UI confirms replacements before
//! submitting Save. The ordinary checkpoint poller owns all worker results.
use super::{Files, Live, Report, Slot, label};
use crate::checkpoint::SlotInfo;
use bevy::prelude::Resource;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Request {
    Scan,
    Save(u8),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Phase {
    #[default]
    Idle,
    Ready,
    Saving,
    Saved,
    Failed,
}

#[derive(Resource)]
pub struct Desk {
    pub request: Option<Request>,
    pub phase: Phase,
    /// Manual slots 1 through 3. A metadata error never means empty.
    pub slots: [Result<Option<SlotInfo>, String>; 3],
    pub message: String,
}

impl Default for Desk {
    fn default() -> Self {
        Self {
            request: None,
            phase: Phase::Idle,
            slots: std::array::from_fn(|_| Ok(None)),
            message: String::new(),
        }
    }
}

impl Desk {
    fn scan(files: &Files) -> [Result<Option<SlotInfo>, String>; 3] {
        std::array::from_fn(|i| {
            files
                .jobs
                .info(Slot::Manual(i as u8 + 1))
                .map_err(|err| err.to_string())
        })
    }

    fn fail(&mut self, reason: impl Into<String>) {
        self.phase = Phase::Failed;
        self.message = reason.into();
    }

    pub(super) fn submit(
        &mut self,
        request: Request,
        live: &Live,
        files: &mut Files,
        report: &mut Report,
    ) {
        if !live.session.paused || live.session.title {
            return self.fail("Pause the game before saving.");
        }
        if report.busy || files.jobs.busy() {
            return self.fail("Another save or load is in progress.");
        }
        if report.recovery != 0 || files.confirmation.is_some() {
            return self.fail("Finish backup recovery before saving.");
        }
        let Request::Save(slot) = request else {
            self.slots = Self::scan(files);
            self.phase = Phase::Ready;
            self.message.clear();
            return;
        };
        if self.phase != Phase::Ready || !(1..=3).contains(&slot) {
            return self.fail("Choose a manual slot from the save menu.");
        }

        // The worker compares the selected slot under its writer lock.
        let Ok(expected) = self.slots[usize::from(slot - 1)] else {
            return self.fail("Choose a readable manual slot.");
        };
        match files.jobs.save_if_unchanged(
            Slot::Manual(slot),
            live.capture(report.layout),
            expected,
        ) {
            Ok(()) => {
                report.busy = true;
                self.phase = Phase::Saving;
                self.message = format!("Saving {}…", label(slot));
            }
            Err(reason) => self.fail(reason),
        }
    }

    pub(super) fn finish(&mut self, result: Result<u8, String>) {
        match result {
            Ok(slot) => {
                self.phase = Phase::Saved;
                self.message = format!("Saved {}", label(slot));
            }
            Err(reason) => self.fail(reason),
        }
    }
}
