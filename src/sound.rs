//! Embedded First Shift effects. Original impacts and field textures are
//! mixed offline. Share one steam and one furnace loop across all stations.
//! Preload [Cue::ALL] once and reuse each slot returned by [Sounds::play].
use std::time::{Duration, Instant};

pub const MAX_SHOTS: usize = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Cue {
    HarvestWood,
    Chop,
    Grass,
    Iron,
    Copper,
    Tin,
    Coal,
    Earth,
    Fire,
    HarvestStone,
    StepDirt,
    StepMetal,
    Place,
    Resolve,
    Reject,
    Button,
    Production,
    Research,
    Steam,
}

impl Cue {
    pub const ALL: [Self; 19] = [
        Self::HarvestWood,
        Self::Chop,
        Self::Grass,
        Self::Iron,
        Self::Copper,
        Self::Tin,
        Self::Coal,
        Self::Earth,
        Self::Fire,
        Self::HarvestStone,
        Self::StepDirt,
        Self::StepMetal,
        Self::Place,
        Self::Resolve,
        Self::Reject,
        Self::Button,
        Self::Production,
        Self::Research,
        Self::Steam,
    ];

    /// Mono 24 kHz PCM16 with a standard 44-byte WAV header.
    pub fn wav(self) -> &'static [u8] {
        match self {
            Self::Chop => include_bytes!("../assets/audio/chop.wav"),
            Self::Grass => include_bytes!("../assets/audio/grass.wav"),
            Self::Iron => include_bytes!("../assets/audio/iron.wav"),
            Self::Copper => include_bytes!("../assets/audio/copper.wav"),
            Self::Tin => include_bytes!("../assets/audio/tin.wav"),
            Self::Coal => include_bytes!("../assets/audio/coal.wav"),
            Self::Earth => include_bytes!("../assets/audio/earth.wav"),
            Self::Fire => include_bytes!("../assets/audio/fire.wav"),
            Self::HarvestWood => include_bytes!("../assets/audio/wood.wav"),
            Self::HarvestStone => include_bytes!("../assets/audio/stone.wav"),
            Self::StepDirt => include_bytes!("../assets/audio/step-dirt.wav"),
            Self::StepMetal => include_bytes!("../assets/audio/step-metal.wav"),
            Self::Place => include_bytes!("../assets/audio/place.wav"),
            Self::Resolve => include_bytes!("../assets/audio/resolve.wav"),
            Self::Reject => include_bytes!("../assets/audio/reject.wav"),
            Self::Button => include_bytes!("../assets/audio/button.wav"),
            Self::Production => include_bytes!("../assets/audio/production.wav"),
            Self::Research => include_bytes!("../assets/audio/research.wav"),
            Self::Steam => include_bytes!("../assets/audio/steam.wav"),
        }
    }

    fn duration(self) -> Duration {
        Duration::from_secs_f64((self.wav().len() - 44) as f64 / 48_000.)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "dev-mcp", derive(serde::Serialize))]
pub struct Mix {
    pub master_volume: f32,
    pub footstep_volume: f32,
    pub gathering_volume: f32,
    pub interaction_volume: f32,
    pub machinery_volume: f32,
    pub warning_volume: f32,
}

impl Default for Mix {
    fn default() -> Self {
        Self::from(&crate::preferences::Settings::default())
    }
}

impl From<&crate::preferences::Settings> for Mix {
    fn from(s: &crate::preferences::Settings) -> Self {
        Self {
            master_volume: s.master_volume,
            footstep_volume: s.footstep_volume,
            gathering_volume: s.gathering_volume,
            interaction_volume: s.interaction_volume,
            machinery_volume: s.machinery_volume,
            warning_volume: s.warning_volume,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Shot {
    pub slot: usize,
    pub cue: Cue,
    pub gain: f32,
}

pub struct Sounds {
    pub mix: Mix,
    enabled: bool,
    slots: [Option<(Cue, Instant)>; MAX_SHOTS],
}

impl Sounds {
    /// Pass false for hidden runs or when no playback device is available.
    pub fn new(enabled: bool) -> Self {
        Self {
            mix: Mix::default(),
            enabled,
            slots: [None; MAX_SHOTS],
        }
    }

    /// Linear amplitude for a playing source. Full strength in reach, silent
    /// beyond 24 m. Use the nearest working machine for the shared steam loop.
    pub fn gain(&self, cue: Cue, metres: f32) -> f32 {
        if !self.enabled || !(0.0..24.0).contains(&metres) {
            return 0.;
        }
        let channel = match cue {
            Cue::Production | Cue::Steam | Cue::Fire => self.mix.machinery_volume,
            Cue::Reject => self.mix.warning_volume,
            Cue::StepDirt | Cue::StepMetal => self.mix.footstep_volume,
            Cue::Place | Cue::Resolve | Cue::Button | Cue::Research => self.mix.interaction_volume,
            Cue::HarvestWood
            | Cue::HarvestStone
            | Cue::Chop
            | Cue::Grass
            | Cue::Iron
            | Cue::Copper
            | Cue::Tin
            | Cue::Coal
            | Cue::Earth => self.mix.gathering_volume,
        };
        let level = |n: f32| if n.is_finite() { n.clamp(0., 1.) } else { 0. };
        let distance = (24. - metres.max(2.)) / 22.;
        level(self.mix.master_volume) * level(channel) * distance * distance
    }

    pub fn play(&mut self, cue: Cue) -> Option<Shot> {
        self.play_at(cue, 0.)
    }

    /// Submit simultaneous completions nearest first. While a cue is playing,
    /// repeats are suppressed so distant machines cannot drown out local work.
    pub fn play_at(&mut self, cue: Cue, metres: f32) -> Option<Shot> {
        self.request(cue, metres, Instant::now())
    }

    fn request(&mut self, cue: Cue, metres: f32, now: Instant) -> Option<Shot> {
        let gain = self.gain(cue, metres);
        if gain == 0. || matches!(cue, Cue::Steam | Cue::Fire) {
            return None;
        }
        // Coalesce simultaneous completions even if many stations finish in
        // one tick. Real time allows a UI click to end during a planning pause.
        if self
            .slots
            .iter()
            .flatten()
            .any(|&(sound, until)| sound == cue && now < until)
        {
            return None;
        }
        let slot = self
            .slots
            .iter()
            .position(|s| s.is_none_or(|(_, end)| now >= end))?;
        self.slots[slot] = Some((cue, now + cue.duration()));
        Some(Shot { slot, cue, gain })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clips_match_the_playback_format_and_have_mix_headroom() {
        let mut shot_peak = 0;
        let mut loops_peak = 0;
        for cue in Cue::ALL {
            let wav = cue.wav();
            assert_eq!(&wav[..4], b"RIFF");
            assert_eq!(&wav[8..16], b"WAVEfmt ");
            assert_eq!(&wav[20..24], &[1, 0, 1, 0]); // PCM, mono
            assert_eq!(&wav[24..28], &24_000u32.to_le_bytes());
            assert_eq!(&wav[34..36], &[16, 0]);
            assert_eq!(&wav[36..40], b"data");
            assert_eq!(&wav[40..44], &((wav.len() - 44) as u32).to_le_bytes());
            let (data, extra) = wav[44..].as_chunks::<2>();
            assert!(extra.is_empty());
            let peak = data
                .iter()
                .map(|&x| i16::from_le_bytes(x).unsigned_abs())
                .max()
                .unwrap();
            assert!(peak > 0);
            if matches!(cue, Cue::Steam | Cue::Fire) {
                loops_peak += usize::from(peak);
                let seam =
                    i16::from_le_bytes(data[0]).abs_diff(i16::from_le_bytes(*data.last().unwrap()));
                assert!(seam < 32);
            } else {
                shot_peak = shot_peak.max(usize::from(peak));
                assert_eq!(data[0], [0, 0]);
                assert_eq!(data.last(), Some(&[0, 0]));
            }
        }
        // Four simultaneous impacts plus both shared machinery loops.
        assert!(loops_peak > 0 && MAX_SHOTS * shot_peak + loops_peak < 32_768);
    }

    #[test]
    fn hidden_runs_mutes_and_distances_are_respected() {
        let mut sounds = Sounds::new(false);
        for cue in Cue::ALL {
            assert_eq!(sounds.gain(cue, 0.), 0.);
            assert!(sounds.play(cue).is_none());
        }
        let mut sounds = Sounds::new(true);
        assert_eq!(sounds.gain(Cue::StepDirt, 0.), 0.1);
        sounds.mix.footstep_volume = 0.;
        assert!(sounds.play(Cue::StepDirt).is_none());
        assert!(sounds.play(Cue::StepMetal).is_none());
        assert_eq!(sounds.gain(Cue::Steam, 2.), 0.5);
        assert_eq!(sounds.gain(Cue::Production, 13.), 0.125);
        for metres in [-1., 24., f32::INFINITY, f32::NAN] {
            assert!(sounds.play_at(Cue::Production, metres).is_none());
        }
        sounds.mix.machinery_volume = 0.;
        assert!(sounds.play(Cue::Production).is_none());
        assert_eq!(sounds.gain(Cue::Steam, 0.), 0.);
        sounds.mix.warning_volume = 0.;
        assert!(sounds.play(Cue::Reject).is_none());
        assert_eq!(sounds.play(Cue::Button).unwrap().gain, 0.5);
        sounds.mix.master_volume = f32::NAN;
        assert!(sounds.play(Cue::Place).is_none());
        sounds.mix.master_volume = 0.;
        assert!(sounds.play(Cue::StepMetal).is_none());
    }

    #[test]
    fn the_master_scales_each_group_independently() {
        let mut sounds = Sounds::new(true);
        sounds.mix = Mix {
            master_volume: 0.5,
            footstep_volume: 0.1,
            gathering_volume: 0.2,
            machinery_volume: 0.3,
            interaction_volume: 0.4,
            warning_volume: 0.5,
        };
        for (cue, level) in [
            (Cue::StepDirt, 0.1),
            (Cue::StepMetal, 0.1),
            (Cue::HarvestWood, 0.2),
            (Cue::Chop, 0.2),
            (Cue::Iron, 0.2),
            (Cue::Production, 0.3),
            (Cue::Fire, 0.3),
            (Cue::Steam, 0.3),
            (Cue::Button, 0.4),
            (Cue::Place, 0.4),
            (Cue::Resolve, 0.4),
            (Cue::Research, 0.4),
            (Cue::Reject, 0.5),
        ] {
            assert_eq!(sounds.gain(cue, 0.), level * 0.5, "{cue:?}");
        }
        sounds.mix.master_volume = 0.;
        for cue in Cue::ALL {
            assert_eq!(sounds.gain(cue, 0.), 0.);
        }
    }

    #[test]
    fn duplicate_machine_events_and_voice_count_are_bounded() {
        let mut s = Sounds::new(true);
        let t = Instant::now();
        assert!(s.play(Cue::Steam).is_none());
        assert!(s.play(Cue::Fire).is_none());
        for (slot, cue) in [Cue::Production, Cue::StepDirt, Cue::Place, Cue::Research]
            .into_iter()
            .enumerate()
        {
            let shot = s.request(cue, 0., t).unwrap();
            assert_eq!(shot.cue, cue);
            assert_eq!(shot.slot, slot);
            assert!(s.request(cue, 0., t).is_none());
        }
        assert!(s.request(Cue::HarvestWood, 0., t).is_none());
        let free = t + Cue::StepDirt.duration();
        assert_eq!(s.request(Cue::StepMetal, 0., free).unwrap().slot, 1);
        assert!(s.request(Cue::Production, 0., free).is_none());
        assert!(
            s.request(Cue::Production, 0., t + Duration::from_secs(1))
                .is_some()
        );
    }
}
