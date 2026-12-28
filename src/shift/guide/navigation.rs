//! Resolve a destination against live reserves and physical station poses.
//! The compass can turn smoothly between these less frequent searches.
use super::*;
use crate::{motion::EYE_HEIGHT, plant, shift::Method, valley};
use std::sync::OnceLock;

pub(super) fn locate(
    destination: Destination,
    field: &Field,
    valley: &Valley,
    player: &Player,
) -> Option<Fix> {
    let feet = player.motion.feet;
    let (name, position, target) = match destination {
        Destination::DroppedCopper => (
            "Dropped copper".to_owned(),
            receipt::pile(field)?,
            Target::Air,
        ),
        Destination::Resource(Item::Water) => {
            let p = river_point(player)?;
            (
                "River water".to_owned(),
                Vec3::new(p.x, valley::WATER_Y, p.y),
                Target::River,
            )
        }
        Destination::Resource(item) => {
            // Invert the same raw-item mapping used by hand gathering and drills.
            let kind = valley.nodes().iter().find(|n| n.kind.item() == item)?.kind;
            // A nearby tree or outcrop can be unusable before the first tool.
            let node = if matches!(item, Item::Wood | Item::Stone) {
                valley
                    .nearest_matching(kind, feet, |n| {
                        matches!(field.method(n), Method::Gather | Method::Mine)
                    })
                    .or_else(|| valley.nearest(kind, feet))?
            } else {
                // Early mining directions must never lead to drill-only rock.
                valley.nearest_matching(kind, feet, |n| !n.requires_drill())?
            };
            let name = match item {
                Item::Stone if field.method(node) == Method::Gather => "Loose stone",
                Item::Stone => "Stone outcrop",
                Item::Wood if node.height < 1. => "Fallen branch",
                _ => item.name(),
            };
            let point = node.position + Vec3::Y * (node.height * 0.5).min(1.1);
            (name.to_owned(), point, Target::Resource(node.id))
        }
        Destination::Station(kind) => {
            let works = &field.works;
            let (id, _) = works
                .factory
                .stations
                .values()
                .filter(|s| s.kind == kind || s.kind.supports_bench(kind))
                .filter_map(|s| Some((s.id, works.pose(s.id)?.0)))
                .min_by(|(_, a), (_, b)| {
                    a.xz()
                        .distance_squared(feet.xz())
                        .total_cmp(&b.xz().distance_squared(feet.xz()))
                        .then_with(|| (a.y - feet.y).abs().total_cmp(&(b.y - feet.y).abs()))
                })?;
            installed(field, id)?
        }
        Destination::Unit(id) => installed(field, id)?,
    };
    let mut fix = Fix {
        name,
        position,
        target,
        meters: 0.,
        turn: 0.,
        pitch: 0.,
        bearing: "",
    };
    orient(&mut fix, player);
    Some(fix)
}

fn installed(field: &Field, id: Id) -> Option<(String, Vec3, Target)> {
    let kind = field.works.factory.stations.get(&id)?.kind;
    let base = field.works.pose(id)?.0;
    let point = base + Vec3::Y * (plant::size(kind).y * 0.5).min(1.1);
    Some((format!("{} #{id}", kind.name()), point, Target::Station(id)))
}

/// North is -Z. Compass headings turn clockwise, but player yaw turns left.
pub(super) fn orient(fix: &mut Fix, player: &Player) {
    const DIRECTIONS: [&str; 8] = ["N", "NE", "E", "SE", "S", "SW", "W", "NW"];
    let delta = fix.position - player.motion.feet;
    fix.meters = delta.xz().length();
    let heading = if fix.meters > f32::EPSILON {
        delta.x.atan2(-delta.z).to_degrees()
    } else {
        -player.yaw.to_degrees()
    };
    let octant = ((heading + 22.5).rem_euclid(360.) / 45.) as usize;
    fix.bearing = DIRECTIONS[octant % 8];
    fix.turn = (heading + player.yaw.to_degrees() + 180.).rem_euclid(360.) - 180.;
    fix.pitch = (delta.y - EYE_HEIGHT)
        .atan2(fix.meters)
        .to_degrees()
        .clamp(-85., 85.);
}

// All three layouts share one continuous river. Sample both banks once with
// the same submerged-bed test as gathering, including the bends and ford.
// Each half-metre row starts in the previous channel so only the banks need
// searching. Keep the sample just inside the water for reliable pail aiming.
fn banks() -> &'static [Vec2] {
    static BANKS: OnceLock<Vec<Vec2>> = OnceLock::new();
    BANKS.get_or_init(|| {
        let limit = valley::LIMIT as i32;
        let mut center = 0.;
        let mut points = Vec::with_capacity((4 * limit as usize + 1) * 2);
        for row in -2 * limit..=2 * limit {
            let z = row as f32 * 0.5;
            let wet = |x| valley::water(x, z);
            if !wet(center) {
                let Some(x) = (-limit..=limit).step_by(4).find(|&x| wet(x as f32)) else {
                    continue;
                };
                center = x as f32;
            }
            let [west, east] = [-1., 1.].map(|sign| {
                let mut x = center;
                for stride in [4., 1., 0.25] {
                    while wet(x + stride * sign) {
                        x += stride * sign;
                    }
                }
                points.push(Vec2::new(x - sign * 0.25, z));
                x
            });
            center = (west + east) * 0.5;
        }
        points
    })
}

fn river_point(player: &Player) -> Option<Vec2> {
    let feet = player.motion.feet.xz();
    // A player wading in the river cannot pitch straight down. Target a
    // reachable patch in front of them instead of sending them back to shore.
    let ahead = feet + (Quat::from_rotation_y(player.yaw) * Vec3::NEG_Z).xz() * 0.4;
    if valley::water(ahead.x, ahead.y) {
        return Some(ahead);
    }
    banks()
        .iter()
        .copied()
        .filter(|p| p.distance_squared(feet) >= 0.2 * 0.2)
        .min_by(|a, b| {
            a.distance_squared(feet)
                .total_cmp(&b.distance_squared(feet))
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{install::Area, shift::aim};
    use Destination::{Resource, Station, Unit};

    // Round-trip the advice through gameplay's actual ray, including pitch limits.
    fn check_aim(fix: &Fix, field: &Field, valley: &Valley, player: &Player) {
        let mut facing = Player::in_valley();
        facing.motion.feet = player.motion.feet;
        facing.prior = player.motion.feet;
        facing.yaw = player.yaw - fix.turn.to_radians();
        facing.pitch = fix.pitch.to_radians();
        assert_eq!(
            aim(
                &facing,
                valley,
                &field.works,
                &default(),
                crate::shift::REACH
            ),
            fix.target,
            "{fix:?}"
        );
    }

    #[test]
    fn opening_targets_match_live_gathering_and_regrowth_in_every_layout() {
        let field = Field::default();
        for layout in 0..=2 {
            let mut valley = Valley::new(layout);
            for item in [Item::Wood, Item::Stone, Item::Fiber] {
                let mut player = Player::in_valley();
                if item == Item::Fiber {
                    // Walk within reach of the first grass patch.
                    player.motion.feet.z = -3.;
                }
                let destination = Resource(item);
                let first = locate(destination, &field, &valley, &player).unwrap();
                check_aim(&first, &field, &valley, &player);
                let Target::Resource(id) = first.target else {
                    panic!()
                };
                let node = valley.node(id).unwrap();
                assert_eq!(node.kind.item(), item);
                assert!(matches!(field.method(node), Method::Gather));
                valley.harvest(id, u32::MAX, 0);
                let next = locate(destination, &field, &valley, &player).unwrap();
                assert_ne!(next.target, first.target);
                valley.regrow(600, |_| false);
                let renewed = locate(destination, &field, &valley, &player).unwrap();
                assert_eq!(renewed.target == first.target, item != Item::Stone);
            }
        }
    }

    #[test]
    fn hand_mining_guidance_skips_the_deep_site_under_the_player() {
        let field = Field::default();
        for layout in 0..=2 {
            let valley = Valley::new(layout);
            let mut player = Player::in_valley();
            for deep in valley.nodes().iter().filter(|n| n.requires_drill()) {
                player.motion.feet = deep.position;
                let goal = locate(Resource(deep.kind.item()), &field, &valley, &player).unwrap();
                let Target::Resource(id) = goal.target else {
                    panic!()
                };
                let n = valley.node(id).unwrap();
                assert_eq!(n.kind, deep.kind);
                assert!(!n.requires_drill());
            }
        }
    }

    #[test]
    fn seams_follow_the_layout_drill_claims_and_exhaustion() {
        let field = Field::default();
        let player = Player::in_valley();
        let ore = Resource(Item::RawCopper);
        for layout in 0..=2 {
            let mut valley = Valley::new(layout);
            let first = locate(ore, &field, &valley, &player).unwrap();
            let Target::Resource(id) = first.target else {
                panic!()
            };
            let node = *valley.node(id).unwrap();
            assert_eq!(first.position.xz(), node.position.xz());
            assert_eq!(node.kind.item(), Item::RawCopper);
            assert!(valley.set_drilled(id, true));
            let other = locate(ore, &field, &valley, &player).unwrap();
            assert_ne!(other.target, first.target);
            assert!(valley.set_drilled(id, false));
            assert_eq!(locate(ore, &field, &valley, &player), Some(first));
            valley.harvest(id, u32::MAX, 0);
            assert_eq!(locate(ore, &field, &valley, &player), Some(other));
            assert!(locate(Resource(Item::Copper), &field, &valley, &player).is_none());
        }
    }

    #[test]
    fn water_points_fill_the_pail_from_either_bank_and_in_the_channel() {
        let mut player = Player::in_valley();
        for layout in 0..=2 {
            let mut valley = Valley::new(layout);
            for x in [14., 24., 35.] {
                let mut field = Field::default();
                field.works.factory.inventory.add(Item::Pail, 1);
                player.motion.feet = Vec3::new(x, valley::height(x, 0.), 0.);
                let fix = locate(Resource(Item::Water), &field, &valley, &player).unwrap();
                assert_eq!(fix.target, Target::River);
                assert_eq!(fix.position.y, valley::WATER_Y);
                assert!(valley::water(fix.position.x, fix.position.z));
                check_aim(&fix, &field, &valley, &player);
                field.target = fix.target;
                field.take(&mut valley, false).unwrap();
                assert_eq!(field.works.factory.inventory.get(Item::Water), 4);
                assert!(field.take(&mut valley, false).is_err());
            }
        }
        assert!(banks().iter().all(|p| valley::water(p.x, p.y)));
        for z in [-495., -210., 12., 180., 495.] {
            player.motion.feet = Vec3::new(0., valley::height(0., z), z);
            let p = river_point(&player).unwrap();
            assert!(valley::water(p.x, p.y) && (p.y - z).abs() < 40.);
        }
    }

    #[test]
    fn station_pin_uses_the_nearest_pose_but_a_unit_pin_never_switches_ids() {
        let mut field = Field::default();
        let mut valley = Valley::new(0);
        let player = Player::in_valley();
        // A nearby Mechanical bench cannot make Workbench or Engineering recipes.
        let kind = StationKind::MechanicalBench;
        for &(item, count) in kind.cost() {
            field.works.factory.inventory.add(item, 2 * count);
        }
        let [far, near] = [-8., -4.].map(|x| {
            let base = Vec3::new(x, 2., 0.);
            let area = Area {
                feet: base + 3. * Vec3::Z,
                ground: &|_| 2.,
                blocked: &|_| false,
            };
            field.works.place(&mut valley, area, kind, base, 1).unwrap()
        });
        let nearest = locate(Station(kind), &field, &valley, &player).unwrap();
        for other in [StationKind::Workbench, StationKind::EngineeringBench] {
            assert!(locate(Station(other), &field, &valley, &player).is_none());
        }
        assert_eq!(nearest.target, Target::Station(near));
        assert_eq!(nearest.meters, 4.);
        assert!(nearest.position.y > 2. && nearest.pitch > 0.);
        check_aim(&nearest, &field, &valley, &player);
        let pinned = locate(Unit(far), &field, &valley, &player).unwrap();
        assert_eq!(pinned.target, Target::Station(far));
        field
            .works
            .dismantle(&mut valley, player.motion.feet, near)
            .unwrap();
        assert!(locate(Unit(near), &field, &valley, &player).is_none());
        assert_eq!(
            locate(Station(kind), &field, &valley, &player),
            Some(pinned)
        );
    }

    #[test]
    fn heading_turn_and_pitch_follow_the_player_without_a_new_search() {
        let mut player = Player::in_valley();
        let mut fix = Fix {
            name: String::new(),
            position: Vec3::ZERO,
            target: Target::River,
            meters: 0.,
            turn: 0.,
            pitch: 0.,
            bearing: "",
        };
        for (i, compass) in ["N", "NE", "E", "SE", "S", "SW", "W", "NW"]
            .into_iter()
            .enumerate()
        {
            let angle = i as f32 * 45.;
            let (sin, cos) = angle.to_radians().sin_cos();
            fix.position = Vec3::new(5. * sin, EYE_HEIGHT - 5., -5. * cos);
            orient(&mut fix, &player);
            assert_eq!(fix.bearing, compass);
            assert!((fix.meters - 5.).abs() < 0.001 && (fix.pitch + 45.).abs() < 0.001);
            assert!((-180.0..=180.0).contains(&fix.turn));
            assert!((fix.turn - angle).to_radians().cos() > 0.99999);
        }
        player.yaw = 359_f32.to_radians();
        fix.position = Vec3::NEG_Z;
        orient(&mut fix, &player);
        assert!((fix.turn + 1.).abs() < 0.001);
        player.motion.feet = fix.position;
        orient(&mut fix, &player);
        assert_eq!((fix.meters, fix.turn, fix.pitch), (0., 0., -85.));
    }
}
