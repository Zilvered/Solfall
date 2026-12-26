//! Fixed-step upright player, terrain support and stationary box obstacles.
use bevy::prelude::{Vec2, Vec3};

pub const HEIGHT: f32 = 1.80;
pub const RADIUS: f32 = 0.30;
pub const EYE_HEIGHT: f32 = 1.65;
const WALK: f32 = 5.0;
const SPRINT: f32 = 8.0;
const GRAVITY: f32 = 24.0;
const JUMP: f32 = 6.929412; // y = v*t - g*t²/2 reaches 1.00 m on tick 17 at 60 Hz.
const CONTACT: f32 = 0.00001;

#[derive(Debug, Clone, Copy)]
pub struct Block {
    pub min: Vec3,
    pub max: Vec3,
}

impl Block {
    pub fn new(center: Vec3, size: Vec3) -> Self {
        let half = size * 0.5;
        Self {
            min: center - half,
            max: center + half,
        }
    }

    // Separation from the closest point on the footprint, including its corners.
    fn offset(&self, point: Vec2) -> Vec2 {
        let low = Vec2::new(self.min.x, self.min.z);
        let high = Vec2::new(self.max.x, self.max.z);
        point - point.clamp(low, high)
    }

    fn at_height(&self, feet: f32) -> bool {
        feet < self.max.y - CONTACT && feet + HEIGHT > self.min.y + CONTACT
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Motion {
    pub feet: Vec3,
    pub velocity: Vec3,
    pub grounded: bool,
    jump_held: bool,
}

impl Motion {
    pub fn new(spawn: Vec3) -> Self {
        Self {
            feet: spawn,
            velocity: Vec3::ZERO,
            grounded: spawn.y == 0.0,
            jump_held: false,
        }
    }

    /// Direction is world-space. A caller may supply a single queued jump edge.
    pub fn step(
        &mut self,
        dt: f32,
        direction: Vec3,
        sprint: bool,
        jump_pressed: bool,
        blocks: &[Block],
    ) {
        self.step_on(dt, direction, sprint, jump_pressed, blocks, |_| 0.);
    }

    pub fn step_on(
        &mut self,
        dt: f32,
        direction: Vec3,
        sprint: bool,
        jump_pressed: bool,
        blocks: &[Block],
        floor_at: impl Fn(Vec3) -> f32,
    ) {
        if dt <= 0.0 {
            return;
        }
        if jump_pressed && !self.jump_held && self.grounded {
            self.velocity.y = JUMP;
        }
        self.jump_held = jump_pressed;
        let speed = if sprint { SPRINT } else { WALK };
        let wish = Vec2::new(direction.x, direction.z).normalize_or_zero() * speed;
        let before = self.feet;

        // Bound horizontal travel to less than half a radius even during a slow frame.
        let steps = (dt * 60.0).ceil().max(1.0) as u32;
        let h = dt / steps as f32;
        for _ in 0..steps {
            let previous = self.feet;
            if wish != Vec2::ZERO {
                self.slide(wish * h, blocks);
            }
            let (mut floor, mut ceiling) = self.limits(blocks, floor_at(self.feet));
            // A walkable riser may run under a belt or other external obstacle.
            // Reject only this horizontal substep, keeping the jump in flight.
            let y = self.feet.y + (self.velocity.y - 0.5 * GRAVITY * h) * h;
            let blocks_ascent =
                self.velocity.y > 0. && floor > previous.y + CONTACT && y <= floor + CONTACT;
            if self.feet != previous && (floor > ceiling + CONTACT || blocks_ascent) {
                self.feet = previous;
                (floor, ceiling) = self.limits(blocks, floor_at(previous));
            }
            self.vertical(h, y, floor, ceiling);
        }
        // Display actual motion, including sliding or a full stop at a wall.
        self.velocity.x = (self.feet.x - before.x) / dt;
        self.velocity.z = (self.feet.z - before.z) / dt;
    }

    fn slide(&mut self, delta: Vec2, blocks: &[Block]) {
        let mut next = Vec2::new(self.feet.x, self.feet.z) + delta;
        // Project an overlapping circle back onto each wall. Multiple passes
        // handle opposing door jambs. If wedged, retain the last safe position.
        for _ in 0..12 {
            let mut clear = true;
            for wall in blocks.iter().filter(|b| b.at_height(self.feet.y)) {
                let offset = wall.offset(next);
                let distance = offset.length();
                if distance < RADIUS {
                    if distance <= CONTACT {
                        return;
                    }
                    next += offset * ((RADIUS + CONTACT - distance) / distance);
                    clear = false;
                }
            }
            if clear {
                self.feet.x = next.x;
                self.feet.z = next.y;
                return;
            }
        }
    }

    fn limits(&self, blocks: &[Block], mut floor: f32) -> (f32, f32) {
        let pos = Vec2::new(self.feet.x, self.feet.z);
        let mut ceiling = f32::INFINITY;
        for block in blocks {
            if block.offset(pos).length_squared() >= (RADIUS - CONTACT).powi(2) {
                continue;
            }
            if block.max.y <= self.feet.y + CONTACT {
                floor = floor.max(block.max.y);
            } else if block.min.y >= self.feet.y + HEIGHT - CONTACT {
                ceiling = ceiling.min(block.min.y - HEIGHT);
            }
        }

        (floor, ceiling)
    }

    fn vertical(&mut self, dt: f32, y: f32, floor: f32, ceiling: f32) {
        // Stay grounded when walking down a slope, but retain gravity over ledges.
        let descending = self.grounded && self.velocity.y <= 0. && self.feet.y - floor <= 0.25;
        self.grounded = descending || y <= floor + CONTACT;
        if self.grounded {
            self.feet.y = floor;
            self.velocity.y = 0.0;
        } else if y >= ceiling {
            self.feet.y = ceiling;
            self.velocity.y = 0.0;
        } else {
            self.feet.y = y;
            self.velocity.y -= GRAVITY * dt;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const DT: f32 = 1.0 / 60.0;

    fn near(actual: f32, expected: f32) {
        assert!((actual - expected).abs() < 0.001, "{actual} vs {expected}");
    }

    fn ticks(body: &mut Motion, direction: Vec3, frames: usize, walls: &[Block]) {
        for _ in 0..frames {
            body.step(DT, direction, false, false, walls);
        }
    }

    #[test]
    fn idle_lane_sprint_diagonal_and_instant_stop() {
        let mut body = Motion::new(Vec3::ZERO);
        ticks(&mut body, Vec3::ZERO, 1800, &[]);
        assert_eq!(body.feet, Vec3::ZERO);
        ticks(&mut body, Vec3::new(1.0, 10.0, 0.0), 120, &[]);
        near(body.feet.x, 10.0);
        assert_eq!(body.feet.y, 0.0);
        let start = body.feet;
        for _ in 0..75 {
            body.step(DT, Vec3::X + Vec3::Z, true, false, &[]);
        }
        near(body.feet.distance(start), 10.0);
        ticks(&mut body, Vec3::ZERO, 1, &[]);
        assert_eq!(body.velocity, Vec3::ZERO);
    }

    #[test]
    fn jump_rises_once_to_one_metre_and_lands_in_35_ticks() {
        let mut body = Motion::new(Vec3::ZERO);
        for i in 1..=60 {
            body.step(DT, Vec3::ZERO, false, true, &[]);
            if i == 17 {
                near(body.feet.y, 1.00);
            }
            assert_eq!(body.grounded, i >= 35);
        }
        body.step(DT, Vec3::ZERO, false, false, &[]);
        body.step(DT, Vec3::ZERO, false, true, &[]);
        assert!(!body.grounded);
    }

    #[test]
    fn jambs_admit_one_metre_and_block_half_a_metre() {
        for width in [1.0, 0.5] {
            let jamb = |side: f32| {
                Block::new(
                    Vec3::new(0.0, 1.0, side * (width + 1.0) * 0.5),
                    Vec3::new(0.2, 2.0, 1.0),
                )
            };
            let walls = [jamb(-1.0), jamb(1.0)];
            let mut body = Motion::new(-Vec3::X);
            if width == 1.0 {
                for _ in 0..5 {
                    ticks(&mut body, Vec3::X, 24, &walls);
                    near(body.feet.x, 1.0);
                    ticks(&mut body, -Vec3::X, 24, &walls);
                    near(body.feet.x, -1.0);
                }
            } else {
                ticks(&mut body, Vec3::X, 180, &walls);
                assert!(body.feet.x < -0.25);
                ticks(&mut body, -Vec3::X, 12, &walls);
                assert!(body.feet.x < -1.0);
            }
        }
    }

    #[test]
    fn a_low_belt_stops_the_step_without_cancelling_a_jump() {
        let belt = Block::new(Vec3::Y * 2.74, Vec3::new(2., 0.19, 0.59));
        let approach = Vec3::new(0., 5. / 6., -0.25);
        // The last 1/6 m tread starts two thirds of a metre past the bay center.
        let edge = RADIUS - 2. / 3.;
        let riser = |p: Vec3| if p.z < edge { 1. } else { approach.y };
        for jumping in [false, true] {
            let mut body = Motion::new(approach);
            body.step_on(DT, Vec3::ZERO, false, false, &[belt], riser);
            let mut peak = body.feet.y;
            for i in 0..40 {
                body.step_on(DT, Vec3::NEG_Z, true, jumping && i == 0, &[belt], riser);
                assert!(body.feet.z >= edge);
                assert!(body.feet.y + HEIGHT <= belt.min.y + CONTACT);
                peak = peak.max(body.feet.y);
            }
            let clearance = belt.min.y - HEIGHT;
            near(peak, if jumping { clearance } else { approach.y });
            assert!(body.grounded);

            // Remove the belt. The next jump should clear the tread from the
            // original takeoff height, with no snap onto the higher floor.
            body.step_on(DT, Vec3::NEG_Z, true, true, &[], riser);
            assert!(!body.grounded);
            assert!(body.velocity.y > 0.);
            for _ in 1..17 {
                body.step_on(DT, Vec3::NEG_Z, true, false, &[], riser);
            }
            near(body.feet.y, approach.y + 1.);
            assert!(body.feet.z < -1.);
        }
    }

    #[test]
    fn lintel_stops_head_and_allows_landing() {
        let walls = [Block::new(Vec3::Y * 2.5, Vec3::ONE)];
        let mut body = Motion::new(Vec3::ZERO);
        let mut peak = 0.0_f32;
        for _ in 0..30 {
            body.step(DT, Vec3::ZERO, false, true, &walls);
            peak = peak.max(body.feet.y);
        }
        near(peak, 2.0 - HEIGHT);
        assert!(body.grounded);
    }

    #[test]
    fn hurdle_and_one_metre_cube_clear_but_taller_obstacle_blocks() {
        for height in [0.5, 1.0, 1.05] {
            let blocks = [Block::new(
                Vec3::Y * (height * 0.5),
                Vec3::new(1.0, height, 2.0),
            )];
            let mut body = Motion::new(-Vec3::X * 1.25);
            for i in 0..60 {
                body.step(DT, Vec3::X, false, i == 0, &blocks);
            }
            if height <= 1.0 {
                assert!(body.feet.x > 2.0);
            } else {
                near(body.feet.x, -0.5 - RADIUS);
            }
            assert!(body.grounded);
            let mut drop = Motion::new(Vec3::Y * 2.0);
            ticks(&mut drop, Vec3::ZERO, 60, &blocks);
            near(drop.feet.y, height);
            assert!(drop.grounded);
        }
    }

    #[test]
    fn sprint_hits_thin_wall_slides_into_corner_and_can_back_away() {
        let walls = [
            Block::new(Vec3::new(1.1, 1.0, 0.0), Vec3::new(0.2, 2.0, 8.0)),
            Block::new(Vec3::new(0.0, 1.0, 2.1), Vec3::new(8.0, 2.0, 0.2)),
        ];
        for fps in [30, 60] {
            let mut body = Motion::new(Vec3::ZERO);
            for _ in 0..fps {
                body.step(1.0 / fps as f32, Vec3::X, true, false, &walls);
            }
            near(body.feet.x, 1.0 - RADIUS);
            ticks(&mut body, Vec3::X + Vec3::Z, 180, &walls);
            near(body.feet.x, 1.0 - RADIUS);
            near(body.feet.z, 2.0 - RADIUS);
            ticks(&mut body, -Vec3::X - Vec3::Z, 12, &walls);
            assert!(body.feet.x < 0.1 && body.feet.z < 1.1);
        }
    }
}
