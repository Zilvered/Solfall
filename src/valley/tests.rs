use super::{ResourceKind::*, *};

#[test]
fn extracting_a_seam_never_skips_smelting() {
    use solfall_sim::Item;
    assert_eq!(
        [Copper, Tin, Iron, Coal].map(ResourceKind::item),
        [Item::RawCopper, Item::RawTin, Item::RawIron, Item::Coal]
    );
}

#[test]
fn valley_can_cross_the_shallows_reach_a_bank_and_walk_to_the_boundary() {
    let mut player = crate::Player::in_valley();
    player.motion.feet.z = 12.;
    let mut low = 0f32;
    for _ in 0..610 {
        player.walk_valley(1. / 60., Vec3::X, true, false, &mut vec![], None);
        let p = player.motion.feet;
        assert!((p.y - height(p.x, p.z)).abs() < 0.002 && player.motion.grounded);
        low = low.min(p.y);
    }
    assert!(low < WATER_Y && player.motion.feet.y == 1.);
    player.motion.feet.x = LIMIT - 0.31;
    player.walk_valley(1. / 60., Vec3::X, true, false, &mut vec![], None);
    assert_eq!(player.motion.feet.x, LIMIT - crate::motion::RADIUS);
    assert_eq!(player.motion.velocity.x, 0.);
}

fn original_valley(layout: u8) -> Valley {
    Valley::restore(
        layout,
        HarvestState {
            generator: LEGACY_GENERATOR,
            layout,
            ..default()
        },
    )
    .unwrap()
}

#[test]
fn node_identity_matches_generator_revision() {
    // Generator 1, excluding retired entries only. The signature covers each
    // surviving ID, kind, yield and horizontal position to the centimetre.
    let signatures = [0, 1, 2].map(|layout| {
        let valley = original_valley(layout);
        let mut h: u64 = 0xcbf29ce484222325;
        for n in valley.nodes() {
            for word in [
                n.id,
                n.kind as u32,
                n.capacity,
                (n.position.x * 100.).round() as i32 as u32,
                (n.position.z * 100.).round() as i32 as u32,
            ] {
                h = (h ^ u64::from(word)).wrapping_mul(0x100000001b3);
            }
        }
        (valley.nodes().len(), valley.resources.slots(), h)
    });
    assert_eq!(
        (LEGACY_GENERATOR, signatures),
        (
            1,
            [
                (5649, 6055, 10656922236306983246),
                (5650, 6059, 18302172265794309950),
                (5678, 6080, 8716961665980951061),
            ]
        )
    );
}

#[test]
fn new_valleys_only_resize_the_original_ores_and_append_deep_deposits() {
    for layout in 0..=2 {
        let old = original_valley(layout);
        let starter = old.node(0).unwrap();
        assert_eq!(
            (starter.capacity, starter.radius, starter.height),
            (7200, 1.24, 1.57)
        );
        let new = Valley::new(layout);
        assert_eq!(new.state().generator, 2);
        assert_eq!(new.nodes().len(), old.nodes().len() + 4);
        for before in old.nodes() {
            let n = new.node(before.id).unwrap();
            assert_eq!((n.kind, n.position), (before.kind, before.position));
            if n.requires_drill() {
                assert!(n.kind.drillable() && n.position.xz().length() >= 90.);
                assert_eq!(n.capacity, before.capacity);
                assert_eq!(n.radius, SPIRE_RADIUS);
                assert!(n.height > before.height);
            } else if n.kind.drillable() {
                assert!(n.radius < before.radius && (0.96..1.1).contains(&n.height));
                assert!(n.capacity <= 160);
            } else {
                assert_eq!(
                    (n.capacity, n.radius, n.height),
                    (before.capacity, before.radius, before.height)
                );
            }
        }
    }
}

#[test]
fn deep_ore_beds_are_walkable_and_only_the_spire_blocks_aim() {
    let v = Valley::new(0);
    let n = v.drill_site(-42., -14.).unwrap();
    let eye = n.position + Vec3::new(0., 1.65, 4.);
    assert_eq!(v.pick(eye, Vec3::NEG_Z, 6.).unwrap().id, n.id);
    assert!(v.pick(eye + Vec3::X, Vec3::NEG_Z, 6.).is_none());
    let mut obstacles = Vec::new();
    v.blocks(n.position + Vec3::X, 0.3, &mut obstacles);
    assert!(obstacles.is_empty());
    v.blocks(n.position, 0.3, &mut obstacles);
    assert_eq!(obstacles.len(), 1);
    assert!(n.supports_drill_at(n.position.xz() + 3.0 * Vec2::X));
    assert!(!n.supports_drill_at(n.position.xz() + 3.01 * Vec2::X));
    let small = v.node(0).unwrap();
    assert!(small.supports_drill_at(small.position.xz() + 1.5 * Vec2::X));
    assert!(!small.supports_drill_at(small.position.xz() + 2.0 * Vec2::X));
}

#[test]
fn every_deep_deposit_takes_a_real_drill_and_rejects_hand_mining() {
    use crate::install::{Area, Installations, blocks_spawn};
    use solfall_sim::{StationKind::Drill, Study};

    for (layout, first_id) in [(0, 6055), (1, 6059), (2, 6080)] {
        let mut v = Valley::new(layout);
        let mut works = Installations::default();
        works.factory.progress.studies.extend(Study::ALL);
        works.factory.progress.copper_trial = true;
        works.factory.progress.electric_plates = 1;
        let deep = v
            .nodes()
            .iter()
            .copied()
            .filter(Node::requires_drill)
            .collect::<Vec<_>>();
        assert!(
            deep.len() > 4,
            "missing industrial sites away from the terrace"
        );
        for &(item, count) in Drill.cost() {
            works.factory.inventory.add(item, count * deep.len() as u32);
        }
        let area = |feet| Area {
            feet,
            ground: &|p| height(p.x, p.z),
            blocked: &blocks_spawn,
        };
        let ores = [(Copper, 7200), (Iron, 7200), (Tin, 1800), (Coal, 3600)];
        for (i, (kind, capacity)) in ores.into_iter().enumerate() {
            let n = *v.node(first_id + i as u32).unwrap();
            assert!(n.requires_drill() && n.height > 1.8 && n.radius == SPIRE_RADIUS);
            assert_eq!((n.kind, n.capacity), (kind, capacity));
        }
        for n in deep {
            assert_eq!(v.harvest_by_hand(n.id, u32::MAX, 0), 0);
            let a = area(n.position + Vec3::Z * 3.);
            let drill = works
                .place(&mut v, a, Drill, n.position, 0)
                .unwrap_or_else(|reason| panic!("{n:?}: {reason}"));
            assert_eq!(works.deposits[&drill], n.id);
            assert_eq!(
                works.factory.stations[&drill].deposit,
                Some((n.kind.item(), solfall_sim::INFINITE_RESERVE))
            );
        }
        // No surface withdrawal can exhaust a deep deposit.
        assert_eq!(v.harvest(first_id, u32::MAX, 0), 0);
        works.tick(&mut v);
        assert!(v.state().changes.is_empty());
        let mut loaded = Valley::restore(layout, v.state().clone()).unwrap();
        assert_eq!(
            loaded.drill_reserve(first_id),
            solfall_sim::INFINITE_RESERVE
        );
        works.validate(&mut loaded, area(SPAWN)).unwrap();
        let (&drill, &id) = works
            .deposits
            .iter()
            .find(|&(_, &id)| id == first_id)
            .unwrap();
        let feet = loaded.node(id).unwrap().position + Vec3::Z * 3.;
        works.dismantle(&mut loaded, feet, drill).unwrap();
        assert_eq!(loaded.harvest_by_hand(id, 1, 0), 0);
        assert_eq!(loaded.drill_reserve(id), solfall_sim::INFINITE_RESERVE);
    }
}

#[test]
fn two_level_mill_sites_and_a_walkable_ford() {
    assert_eq!(height(SPAWN.x, SPAWN.z), SPAWN.y);
    assert!(in_bounds(-500., 500.));
    assert!(!in_bounds(501., 0.) && !water(24., 512.));
    let mut wet = 0;
    for x in 0..=160 {
        let x = x as f32 * 0.5;
        let y = height(x, 12.);
        if water(x, 12.) {
            wet += 1;
            assert!((WATER_Y - y) < 0.25);
        }
        assert!((height(x + 0.5, 12.) - y).abs() < 0.22);
    }
    assert!(wet > 20);
    for layout in 0..=2 {
        let valley = Valley::new(layout);
        for (x0, z0, y) in [(-54, -8, 0.), (72, -24, 1.)] {
            let (dx, dz) = if x0 < 0 { (48, 32) } else { (32, 48) };
            for x in x0..=x0 + dx {
                for z in z0..=z0 + dz {
                    assert!((height(x as f32, z as f32) - y).abs() < 0.01, "x={x} z={z}");
                }
            }
            for n in valley.nodes().iter().filter(|n| n.solid()) {
                let q = n.position.xz().clamp(
                    Vec2::new(x0 as f32, z0 as f32),
                    Vec2::new((x0 + dx) as f32, (z0 + dz) as f32),
                );
                assert!(q.distance(n.position.xz()) > n.radius, "{n:?}");
            }
        }
    }
}

#[test]
fn guaranteed_opening_and_alternate_seams_in_every_layout() {
    let mut positions = Vec::new();
    for layout in 0..=2 {
        let mut v = Valley::new(layout);
        let second = Valley::new(layout);
        assert_eq!(v.nodes().len(), second.nodes().len());
        for n in v.nodes() {
            let other = second.node(n.id).unwrap();
            assert_eq!(n.id, other.id);
            assert_eq!(n.position, other.position);
            assert_eq!(n.kind, other.kind);
            assert!(in_bounds(n.position.x, n.position.z));
            assert!(!water(n.position.x, n.position.z), "wet node {n:?}");
        }
        for (kind, budget) in [
            (Wood, 8),
            (Fiber, 6),
            (Resin, 8),
            (Stone, 21),
            (Copper, 160),
            (Iron, 128),
            (Coal, 160),
            (Tin, 64),
            (Sand, 8),
            (Clay, 27),
        ] {
            let n = *v.nearest(kind, SPAWN).unwrap();
            assert!(n.capacity >= budget);
            assert!(n.position.length() < 30., "distant {n:?}");
            if kind.drillable() {
                let p = (n.position.xz() * 0.5).round() * 2.;
                assert_eq!(v.drill_site(p.x, p.y).unwrap().id, n.id);
                let eye = n.position + Vec3::new(0., crate::motion::EYE_HEIGHT, 4.);
                let aim = n.position + Vec3::Y * 0.68;
                assert_eq!(v.pick(eye, aim - eye, 6.).unwrap().id, n.id);
                assert_eq!(v.harvest_by_hand(n.id, u32::MAX, 0), budget);
                let spare = *v
                    .nearest_matching(kind, SPAWN, |s| !s.requires_drill())
                    .unwrap();
                assert!(spare.position.length() < 60.);
                assert_eq!(v.harvest_by_hand(spare.id, 1, 0), 1);
                if kind == Copper {
                    positions.push(n.position);
                }
            }
        }
    }
    positions.dedup();
    assert_eq!(positions.len(), 3);
}

#[test]
fn legacy_harvest_drops_only_retired_patches_and_keeps_distant_drill_targets() {
    // One seeded gap and one late drill site per original layout. These IDs
    // are above both the authored gaps and, for the seams, the packed length.
    for (layout, gap, id, kind, x, z) in [
        (0, 66, 6048, Copper, 290.663, 493.654),
        (1, 77, 6055, Tin, 443.362, 492.931),
        (2, 65, 6067, Copper, 221.485, 489.801),
    ] {
        let mut v = original_valley(layout);
        let seam = *v.node(id).unwrap();
        assert_eq!(seam.kind, kind);
        assert!(seam.position.xz().distance(Vec2::new(x, z)) < 0.001);
        assert_eq!(v.harvest(35, u32::MAX, 0), 7200);
        assert_eq!(v.harvest(id, 64, 0), 64);
        let mut legacy = v.state().clone();
        let retired = [6, 8, 14, 17, 47, gap];
        for old in retired {
            legacy.changes.insert(
                old,
                Change {
                    remaining: if old == 6 { 3 } else { 0 },
                    returns_at: (old != 6).then_some(180),
                },
            );
        }
        let mut loaded = Valley::restore(layout, legacy).unwrap();
        assert_eq!(loaded.state(), v.state());
        for old in retired {
            assert!(loaded.node(old).is_none());
            assert_eq!(loaded.harvest(old, 1, 0), 0);
            assert!(!loaded.set_drilled(old, true));
            loaded.highlight(Some(old));
            assert_eq!(loaded.selected, None);
        }
        loaded.regrow(600, |_| panic!("retired patch requested regrowth"));
        assert_eq!(loaded.remaining(35), 0);
        assert_eq!(loaded.drill_site(x, z).unwrap().id, id);
        assert!(loaded.set_drilled(id, true));
        assert!(loaded.drill_site(x, z).is_none());
        assert_eq!(loaded.harvest(id, 1, 600), 1);
        assert_eq!(loaded.remaining(id), seam.capacity - 65);
    }
}

#[test]
fn one_reserve_for_drill_and_hand_survives_reload_and_exhaustion() {
    let mut v = Valley::new(0);
    let rock = *v.drill_site(-8., -14.).unwrap();
    let p = rock.position;
    let cast = |v: &Valley| v.pick(p + Vec3::Y * 3., Vec3::NEG_Y, 4.).map(|hit| hit.id);
    assert_eq!(cast(&v), Some(rock.id));
    assert!(v.pick(p + Vec3::Y * 3., Vec3::ZERO, 4.).is_none());
    assert!(v.pick(p + Vec3::Y * 3., Vec3::NEG_Y, 0.2).is_none());
    assert_eq!(v.harvest_by_hand(rock.id, 64, 0), 64);
    let mut walls = Vec::new();
    v.blocks(p, 0.5, &mut walls);
    assert_eq!(walls.len(), 1);
    assert!(v.set_drilled(rock.id, true));
    assert!(!v.set_drilled(rock.id, true));
    assert_eq!(v.harvest_by_hand(rock.id, 1, 1), 0);
    assert!(v.drill_site(p.x, p.z).is_none());
    assert_eq!(cast(&v), None);
    walls.clear();
    v.blocks(p, 0.5, &mut walls);
    assert!(walls.is_empty());
    assert_eq!(v.harvest(rock.id, 1, 1), 1);
    assert!(v.set_drilled(rock.id, false));
    assert_eq!(cast(&v), Some(rock.id));
    let mut v = Valley::restore(0, v.state().clone()).unwrap();
    assert_eq!(v.remaining(rock.id), rock.capacity - 65);
    assert_eq!(v.harvest(rock.id, u32::MAX, 2), rock.capacity - 65);
    assert_eq!(v.harvest(rock.id, 1, 3), 0);
    v.regrow(100000, |_| false);
    assert_eq!(v.remaining(rock.id), 0);
    assert!(v.drill_site(p.x, p.z).is_none());
    assert_eq!(cast(&v), None);
}

#[test]
fn a_blocked_regrowth_remains_due_across_reload() {
    let mut v = Valley::new(2);
    let n = *v.nearest(Fiber, SPAWN).unwrap();
    assert_eq!(n.id, 7);
    assert!(!v.set_drilled(n.id, true));
    v.highlight(Some(n.id));
    assert_eq!(v.selected, Some(n.id));
    assert_eq!(v.harvest(n.id, 2, 2), 2);
    v.regrow(500, |_| false);
    assert_eq!(v.remaining(n.id), n.capacity - 2);
    v.harvest(n.id, n.capacity, 500);
    assert_eq!(v.selected, None);
    v.regrow(619, |_| false);
    assert_eq!(v.remaining(n.id), 0);
    v.regrow(620, |p| p == n.position);
    let mut v = Valley::restore(2, v.state().clone()).unwrap();
    assert_eq!(v.remaining(n.id), 0);
    v.regrow(621, |_| false);
    assert_eq!(v.remaining(n.id), n.capacity);
    assert!(v.state().changes.is_empty());
}

#[test]
fn invalid_reserves_do_not_enter_a_loaded_game() {
    let v = Valley::new(0);
    let mut state = v.state().clone();
    assert!(Valley::restore(1, state.clone()).is_err());
    for generator in [0, GENERATOR + 1] {
        let mut bad = state.clone();
        bad.generator = generator;
        assert!(Valley::restore(0, bad).is_err());
    }
    for (id, count, time) in [(u32::MAX, 0, None), (0, u32::MAX, None), (0, 0, Some(88))] {
        state.changes.clear();
        state.changes.insert(
            id,
            Change {
                remaining: count,
                returns_at: time,
            },
        );
        assert!(Valley::restore(0, state.clone()).is_err());
    }
    assert_eq!(v.remaining(u32::MAX), 0);
}

#[test]
fn mesh_lifetime_tracks_the_play_session_without_a_window() {
    use std::time::Instant;
    let mut app = App::new();
    app.init_resource::<Assets<Mesh>>()
        .init_resource::<Assets<StandardMaterial>>()
        .add_plugins(ValleyPlugin);
    let count = |app: &mut App| app.world_mut().query::<&Mesh3d>().iter(app.world()).count();
    app.update();
    assert_eq!(count(&mut app), 0);
    let start = Instant::now();
    app.insert_resource(Valley::new(0));
    app.update();
    let batches = count(&mut app);
    let triangles = app
        .world()
        .resource::<Assets<Mesh>>()
        .iter()
        .map(|(_, mesh)| mesh.count_vertices() / 3)
        .sum::<usize>();
    eprintln!(
        "Valley build {:?}, {batches} meshes, {triangles} triangles",
        start.elapsed()
    );
    assert!(batches > COUNT && batches <= COUNT * 2 + 2);
    assert!((150000..700000).contains(&triangles));
    app.world_mut().resource_mut::<Valley>().highlight(Some(0));
    app.update();
    assert_eq!(count(&mut app), batches + 1);
    app.world_mut()
        .resource_mut::<Valley>()
        .harvest(0, u32::MAX, 1);
    app.update();
    assert_eq!(count(&mut app), batches);
    app.insert_resource(Valley::default());
    app.update();
    assert_eq!(count(&mut app), 0);
}
