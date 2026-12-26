//! Mouse displacement already represents travel, not a speed. Spread short bursts over
//! rendered frames and retain the unpaid fraction. Time affects only how fast it settles.
use bevy::prelude::*;

#[derive(Default)]
pub struct MouseFilter {
    remaining: [Vec2; 3],
}

impl MouseFilter {
    pub fn next(&mut self, delta: Vec2, dt: f32, smooth: bool) -> Vec2 {
        // Three short filters attenuate irregular packets without sampling a history buffer.
        // At 160 Hz this adds about 7 ms of mean delay including all three stages.
        let retain = if smooth && dt < 0.05 {
            (-dt / 0.0048).exp()
        } else {
            0.
        };
        let mut step = delta;
        for pending in &mut self.remaining {
            step += *pending;
            *pending = if step.length_squared() < 1e-10 {
                Vec2::ZERO
            } else {
                step * retain
            };
            step -= *pending;
        }
        step
    }
}

/// One-second aggregate. No pointer coordinates or input history are recorded.
#[derive(Default)]
pub struct Samples {
    pub peak_ms: f32,
    pub moved: u32,
    pub total: u32,
    elapsed: f32,
    current_peak: f32,
    frames: u32,
    horizontal: u32,
}

impl Samples {
    pub fn record(&mut self, dt: f32, x: f32) {
        self.current_peak = self.current_peak.max(1000. * dt);
        self.elapsed += dt;
        self.frames += 1;
        self.horizontal += u32::from(x != 0.);
        if self.elapsed >= 1. {
            *self = Self {
                peak_ms: self.current_peak,
                moved: self.horizontal,
                total: self.frames,
                ..default()
            };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn raw_is_direct_and_filtered_mouse_preserves_travel() {
        for fps in [30, 60, 160, 240] {
            for smooth in [true, false] {
                let mut f = MouseFilter::default();
                let mut travel = Vec2::ZERO;
                for i in 0..fps {
                    let sample = match i {
                        0 => Vec2::new(-35., 4.),
                        1 => Vec2::new(15., -30.),
                        _ => Vec2::ZERO,
                    };
                    let step = f.next(sample, 1. / fps as f32, smooth);
                    if !smooth {
                        assert_eq!(sample, step);
                    }
                    travel += step;
                }
                assert!(travel.distance(Vec2::new(-20., -26.)) < 0.0001);
            }
        }
    }

    #[test]
    fn uneven_mouse_at_160_fps() {
        let mut f = MouseFilter::default();
        let mut raw_variance = 0.;
        let mut filtered_variance = 0.;
        for i in 0..160 {
            // 125 evenly spaced reports during 160 rendered frames.
            let count = (((i + 1) * 125) / 160 - (i * 125) / 160) as f32;
            let step = f.next(Vec2::X * count, 1. / 160., true);
            if i >= 16 {
                let avg = 125. / 160.;
                raw_variance += (count - avg).powi(2);
                filtered_variance += (step.x - avg).powi(2);
            }
        }
        println!(
            "RMS movement per frame, raw {:.3}, smooth {:.3}",
            (raw_variance / 144.).sqrt(),
            (filtered_variance / 144.).sqrt()
        );
        assert!(filtered_variance < 0.15 * raw_variance);
    }
}
