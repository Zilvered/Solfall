use super::*;
use crate::{motion::Motion, valley::ResourceKind};
use solfall_sim::{Item, LinkKind, StationKind::*, Study};

mod dual_line;
mod valley_load;
pub(crate) use valley_load::loaded_valley;

fn p(x: f32, z: f32) -> Vec3 {
    Vec3::new(x, valley::height(x, z), z)
}

fn area(feet: Vec3) -> Area<'static> {
    Area {
        feet,
        ground: &|q| valley::height(q.x, q.z),
        blocked: &|_| false,
    }
}

fn rig() -> Installations {
    // Full catalogs are exercised separately by solfall_sim::first_shift.
    let mut rig = Installations::default();
    for &i in Item::ALL {
        rig.factory.inventory.add(i, 1000);
    }
    rig.factory.progress.studies.extend(Study::ALL);
    rig.factory.progress.copper_trial = true;
    rig.factory.progress.electric_plates = 1;
    rig
}

fn place(i: &mut Installations, v: &mut Valley, k: StationKind, base: Vec3, t: u8) -> Id {
    let a = area(base + Vec3::Z * 3.);
    let (ghost, check) = i.preview(v, a, k, base, t);
    assert!(ghost.valid, "{k:?} at {base}: {check:?}");
    assert!(check.is_ok());
    i.place(v, a, k, base, t).unwrap()
}

#[test]
fn snap_turn_reach_and_pick_use_physical_dimensions() {
    let mut v = Valley::new(0);
    let mut i = rig();
    let base = p(-8., 0.);
    let id = place(&mut i, &mut v, Workbench, base + Vec3::new(0.4, 0., 0.6), 5);
    assert_eq!(i.pose(id), Some((base, 1)));
    let eye = base + Vec3::new(0., 1., -4.);
    let (picked, d) = i.pick(eye, Vec3::Z, 5.).unwrap();
    assert_eq!(picked, id);
    assert!((d - 3.06).abs() < 0.001);
    assert!(i.pick(eye, Vec3::Z, 3.).is_none());
    assert!(i.pick(eye, Vec3::ZERO, 5.).is_none());
    assert!(i.pick(eye, Vec3::NAN, 5.).is_none());
    let far = eye - Vec3::Z * 5.;
    assert!(i.pick(far, Vec3::Z, REACH).is_none());
    assert_eq!(i.pick(far, Vec3::Z, BUILD_REACH).unwrap().0, id);
    assert!(i.pick(eye - Vec3::Z * 12., Vec3::Z, 50.).is_none());
    assert!(i.dismantle(&mut v, base + 100. * Vec3::X, id).is_err());
    let mut obstacles = Vec::new();
    i.blocks(&mut obstacles);
    assert_eq!(obstacles.len(), 1);
    assert_eq!(obstacles[0].min, plant::hitbox(Workbench, base, 1).min);
    assert!(i.blocked(Block::new(base + Vec3::Y, Vec3::ONE)));
    assert!(i.covers(base));
    i.dismantle(&mut v, base + 3. * Vec3::Z, id).unwrap();
    assert!(!i.covers(base));
    assert!(i.turns.is_empty() && i.levels.is_empty());
    assert_eq!(i.factory.inventory, rig().factory.inventory);
}

#[test]
fn construction_reaches_the_nearest_face_without_extending_machine_operation() {
    let mut v = Valley::new(0);
    let mut i = rig();
    let site = p(-8., 0.);
    let edge = plant::size(Workbench).x * 0.5;
    let near = area(site - Vec3::X * (BUILD_REACH + edge - 0.01));
    let far = area(near.feet - Vec3::X * 0.02);
    assert!(!i.preview(&v, far, Workbench, site, 0).0.valid);
    let id = i.place(&mut v, near, Workbench, site, 0).unwrap();
    assert!(!i.reachable(near.feet, id));
    assert!(i.can_move(near.feet, id).is_ok());
    assert!(i.can_move(far.feet, id).is_err());
    assert!(i.dismantle(&mut v, far.feet, id).is_err());
    i.relocate(&v, near, id, site - Vec3::X * 2., 1).unwrap();
    i.dismantle(&mut v, near.feet, id).unwrap();
    assert!(i.factory.stations.is_empty());
    assert_eq!(i.factory.inventory, rig().factory.inventory);
}

#[test]
fn valid_preview_goes_stale_without_spending_and_shore_is_required() {
    let mut v = Valley::new(0);
    let mut i = rig();
    let base = p(-10., 0.);
    let a = area(base + 3. * Vec3::Z);
    assert!(i.preview(&v, a, Hearth, base, 0).0.valid);
    let obstructed = Area {
        blocked: &|_| true,
        ..a
    };
    assert!(i.place(&mut v, obstructed, Hearth, base, 0).is_err());
    assert!(i.place(&mut v, area(base), Hearth, base, 0).is_err());
    for bad in [Vec3::NAN, p(502., 0.), p(24., 0.), p(0., -4.)] {
        assert!(
            i.place(&mut v, area(bad + 3. * Vec3::Z), Hearth, bad, 0)
                .is_err()
        );
    }
    assert!(i.place(&mut v, a, Intake, base, 0).is_err());
    assert_eq!(i, rig());
    let mut intakes = 0;
    for x in (12..=20).step_by(2) {
        let base = p(x as f32, 0.);
        if i.place(&mut v, area(base - Vec3::Z * 3.), Intake, base, 0)
            .is_ok()
        {
            intakes += 1;
        }
    }
    assert!(intakes > 0);
    i.validate(&mut v, a).unwrap();
}

#[test]
fn deck_support_and_upgraded_height_rechecked() {
    let mut v = Valley::new(0);
    let mut i = rig();
    let deck = Vec3::new(-16., 2., 0.);
    let a = Area {
        ground: &|_| 2.,
        ..area(deck + Vec3::Z * 3.)
    };
    let id = i.place(&mut v, a, Hearth, deck, 1).unwrap();
    assert_eq!(i.pose(id), Some((deck, 1)));
    let low_roof = Area {
        blocked: &|b| b.max.y > 4.,
        ..a
    };
    let before = i.clone();
    assert!(i.upgrade(&v, low_roof, id, Boiler).is_err());
    assert_eq!(i, before);
    assert!(i.validate(&mut v, area(a.feet)).is_err());
    i.upgrade(&v, a, id, Boiler).unwrap();
    i.validate(&mut v, a).unwrap();
    assert_eq!(i.factory.stations[&id].kind, Boiler);
    assert_eq!(i.factory.inventory.get(Item::Casing), 999);
    assert_eq!(i.factory.inventory.get(Item::Valve), 999);
    assert_eq!(i.factory.inventory.get(Item::Stone), 992);
    i.dismantle(&mut v, a.feet, id).unwrap();
    assert_eq!(i.factory.inventory, rig().factory.inventory);
}

#[test]
fn a_drill_on_the_outer_bay_owns_the_whole_ore_bed_through_reload() {
    for layout in 0..=2 {
        let mut v = Valley::new(layout);
        let mut i = rig();
        let center = p(-42., -14.);
        let node = *v.drill_site(center.x, center.z).unwrap();
        assert!(node.requires_drill());
        assert_eq!(v.harvest(node.id, 7, 0), 0);
        for dx in [-2., 0., 2.] {
            for dz in [-2., 0., 2.] {
                let point = center + Vec3::new(dx, 0., dz);
                let (ghost, check) = i.preview(&v, area(center + 5. * Vec3::Z), Drill, point, 0);
                assert!(ghost.valid, "{point:?}: {check:?}");
            }
        }
        let outside = center + 4. * Vec3::X;
        let near = area(center + 5. * Vec3::Z);
        assert!(i.place(&mut v, near, Drill, outside, 0).is_err());
        let edge = center + Vec3::new(2., 0., 2.);
        let id = place(&mut i, &mut v, Drill, edge, 0);
        assert_eq!(i.deposits[&id], node.id);
        assert_eq!(
            i.factory.stations[&id].deposit,
            Some((node.kind.item(), INFINITE_RESERVE))
        );
        assert!(
            i.place(&mut v, near, Drill, center - 2. * Vec3::X, 0)
                .is_err()
        );
        let mut restored = Valley::restore(layout, v.state().clone()).unwrap();
        i.validate(&mut restored, near).unwrap();
        assert!(restored.drill_site(center.x, center.z).is_none());
        // Dismantling must not respawn the spire through the player.
        assert!(i.dismantle(&mut restored, center, id).is_err());
        i.dismantle(&mut restored, near.feet, id).unwrap();
        assert_eq!(restored.drill_site(center.x, center.z).unwrap().id, node.id);
        assert_eq!(restored.drill_reserve(node.id), INFINITE_RESERVE);
    }
}

#[test]
fn each_layout_claims_its_actual_seam_once_across_edits_and_load() {
    for layout in 0..=2 {
        let mut v = Valley::new(layout);
        let mut i = rig();
        for k in [
            ResourceKind::Copper,
            ResourceKind::Iron,
            ResourceKind::Tin,
            ResourceKind::Coal,
        ] {
            let node = *v.nearest(k, Vec3::ZERO).unwrap();
            assert_eq!(v.harvest(node.id, 7, 0), 7);
            let id = place(&mut i, &mut v, Drill, node.position, layout);
            assert_eq!(i.deposits[&id], node.id);
            assert_eq!(
                i.factory.stations[&id].deposit,
                Some((k.item(), node.capacity - 7))
            );
            assert!(v.drill_site(node.position.x, node.position.z).is_none());
        }
        let a = area(p(-12., 0.));
        let mut restored = Valley::restore(layout, v.state().clone()).unwrap();
        let mut bad = i.clone();
        let drill = *bad.deposits.keys().next().unwrap();
        let seam = bad.deposits[&drill];
        let n = *v.node(seam).unwrap();
        bad.factory.set_deposit(drill, n.kind.item(), 0).unwrap();
        assert!(bad.validate(&mut restored, a).is_err());
        assert_eq!(
            restored.drill_site(n.position.x, n.position.z).unwrap().id,
            seam
        );
        i.validate(&mut restored, a).unwrap();
        assert!(restored.drill_site(n.position.x, n.position.z).is_none());
        i.dismantle(&mut restored, n.position + Vec3::Z * 3., drill)
            .unwrap();
        assert_eq!(
            restored.drill_site(n.position.x, n.position.z).unwrap().id,
            seam
        );
        assert_eq!(restored.remaining(seam), n.capacity - 7);
    }
}

#[test]
fn moving_keeps_a_live_batch_and_rechecks_both_sites() {
    let mut v = Valley::new(0);
    let mut i = Installations::default();
    let bag = &mut i.factory.inventory;
    bag.add(Item::Stone, 8);
    bag.add(Item::RawCopper, 2);
    bag.add(Item::Coal, 1);
    let source = p(-8., 0.);
    let dest = p(-12., 0.);
    let a = area(p(-10., 3.));
    let id = place(&mut i, &mut v, Hearth, source, 0);
    i.factory.auto_feed(id).unwrap();
    assert!(i.factory.inventory.is_empty());
    for _ in 0..7 * HZ {
        i.tick(&mut v);
    }
    assert_eq!(i.factory.stations[&id].output.get(Item::Copper), 1);
    assert!(i.factory.stations[&id].fraction() > 0.);
    let before = i.clone();
    assert!(!i.preview_move(&v, a, id, source, 0).0.unwrap().valid);
    assert!(i.preview_move(&v, a, id, dest, 1).0.unwrap().valid);
    let blocked = Area {
        blocked: &|_| true,
        ..a
    };
    assert!(i.relocate(&v, blocked, id, dest, 1).is_err());
    assert!(i.relocate(&v, area(p(-23., 0.)), id, dest, 1).is_err());
    assert!(i.relocate(&v, area(dest), id, dest, 1).is_err());
    assert!(i.relocate(&v, a, id, Vec3::NAN, 1).is_err());
    assert_eq!(i, before);

    i.relocate(&v, a, id, source, 1).unwrap();
    assert_eq!(i.factory, before.factory);
    assert_eq!(i.pose(id), Some((source, 1)));
    i.relocate(&v, a, id, dest, 3).unwrap();
    let mut expected = before.factory;
    expected.stations.get_mut(&id).unwrap().tile = Tile::new(-6, 0, 0);
    assert_eq!(i.factory, expected);
    assert_eq!(i.pose(id), Some((dest, 3)));
    i.validate(&mut v, a).unwrap();
    for _ in 0..3 * HZ {
        i.tick(&mut v);
    }
    assert_eq!(i.factory.stations[&id].output.get(Item::Copper), 2);
}

#[test]
fn moving_never_retrofits_a_hearth_or_detaches_a_new_line() {
    let mut v = Valley::new(0);
    let mut i = rig();
    place(&mut i, &mut v, Workbench, p(-14., -6.), 0);
    let boiler = place(&mut i, &mut v, Boiler, p(-8., -10.), 0);
    let consumer = place(&mut i, &mut v, Turbine, p(-8., -12.), 1);
    let hearth = p(-12., -10.);
    place(&mut i, &mut v, Hearth, hearth, 0);
    let a = area(p(-11., -12.));
    let before = i.clone();
    assert!(i.relocate(&v, a, boiler, hearth, 2).is_err());
    assert_eq!(i, before);
    let here = i.pose(boiler).unwrap().0;
    assert!(i.preview_move(&v, a, boiler, here, 1).1.is_ok());
    i.connect(&v, a, boiler, consumer, LinkKind::Steam).unwrap();
    let linked = i.clone();
    for id in [boiler, consumer] {
        assert!(i.can_move(a.feet, id).unwrap_err().contains("Disconnect"));
        assert!(i.relocate(&v, a, id, here, 2).is_err());
    }
    assert_eq!(i, linked);
    i.validate(&mut v, a).unwrap();
}

#[test]
fn delivery_to_a_drill_consumes_existing_world_stock_only_on_completion() {
    let mut v = Valley::new(0);
    let mut i = rig();
    let ore = *v.nearest(ResourceKind::Copper, Vec3::ZERO).unwrap();
    v.harvest(ore.id, ore.capacity - 2, 0);
    place(&mut i, &mut v, Workbench, p(-14., -6.), 0);
    let boiler = place(&mut i, &mut v, Boiler, p(-8., -10.), 0);
    let turbine = place(&mut i, &mut v, Turbine, p(-8., -12.), 1);
    let drill = place(&mut i, &mut v, Drill, ore.position, 2);
    let near = area(ore.position + 3. * Vec3::Z);
    assert!(i.can_move(near.feet, drill).unwrap_err().contains("seam"));
    assert!(i.relocate(&v, near, drill, ore.position, 3).is_err());
    let a = area(p(-11., -12.));
    i.connect(&v, a, boiler, turbine, LinkKind::Steam).unwrap();
    i.connect(&v, a, turbine, drill, LinkKind::Power).unwrap();
    i.factory.insert(boiler, Item::Water, 1).unwrap();
    i.factory.insert(boiler, Item::Coal, 1).unwrap();
    for _ in 0..125 * HZ - 1 {
        i.tick(&mut v);
    }
    assert_eq!(v.remaining(ore.id), 2);
    i.tick(&mut v);
    assert_eq!(v.remaining(ore.id), 1);
    assert_eq!(i.factory.stations[&drill].output.get(Item::RawCopper), 1);
    i.validate(&mut v, a).unwrap();
    for _ in 0..10 * HZ {
        i.tick(&mut v);
    }
    assert_eq!(v.remaining(ore.id), 0);
    assert_eq!(i.factory.stations[&drill].output.get(Item::RawCopper), 2);
    i.validate(&mut v, a).unwrap();
    i.dismantle(&mut v, a.feet, drill).unwrap();
    assert!(v.drill_site(ore.position.x, ore.position.z).is_none());
    assert_eq!(i.factory.inventory.get(Item::RawCopper), 1002);
}

#[test]
fn all_adjacent_turns_use_the_rendered_socket_pair() {
    let mut v = Valley::new(0);
    for t1 in 0..4 {
        for t2 in 0..4 {
            let mut i = rig();
            let a = place(&mut i, &mut v, IndustrialCrate, p(-10., 0.), t1);
            let b = place(&mut i, &mut v, Merger, p(-8., 0.), t2);
            i.connect(&v, area(p(-8., 3.)), a, b, LinkKind::Belt)
                .unwrap();
            let mut render = Plant::default();
            i.sync(&mut render);
            let (start, end) = render.endpoints(a, b, LinkKind::Belt).unwrap();
            let run = i.runs().next().unwrap();
            assert_eq!((run.a, run.b), (start, end));
            assert_eq!(i.factory.links[0].sections, 1);
        }
    }
}

#[test]
fn route_and_station_mutually_interlock_and_belt_can_be_jumped() {
    let mut v = Valley::new(0);
    let mut i = rig();
    let a = place(&mut i, &mut v, IndustrialCrate, p(-14., 0.), 0);
    let b = place(&mut i, &mut v, IndustrialCrate, p(-6., 0.), 0);
    let stock = i.factory.inventory.get(Item::Belt);
    let mid = p(-10., 0.);
    let area = area(mid + 3. * Vec3::Z);
    let obstruction = place(&mut i, &mut v, Hearth, mid, 0);
    let before = i.clone();
    assert!(i.connect(&v, area, a, b, LinkKind::Belt).is_err());
    assert_eq!(i, before);
    i.dismantle(&mut v, area.feet, obstruction).unwrap();
    let wall = Area {
        blocked: &|b| b.min.x < -10. && b.max.x > -10.,
        ..area
    };
    assert!(i.connect(&v, wall, a, b, LinkKind::Belt).is_err());
    i.connect(&v, area, a, b, LinkKind::Belt).unwrap();
    assert!(i.validate(&mut v, wall).is_err());
    i.validate(&mut v, area).unwrap();
    assert!(i.place(&mut v, area, Hearth, mid, 0).is_err());
    let mut blocks = Vec::new();
    i.blocks(&mut blocks);
    let mut player = Motion::new(mid - 1.35 * Vec3::Z);
    for _ in 0..40 {
        player.step(1. / 60., Vec3::Z, false, false, &blocks);
    }
    assert!(player.feet.z < -0.5);
    player = Motion::new(mid - 1.35 * Vec3::Z);
    for t in 0..50 {
        player.step(1. / 60., Vec3::Z, false, t == 0, &blocks);
    }
    assert!(player.feet.z > 1.0);
    i.disconnect(area.feet, a, b, LinkKind::Belt).unwrap();
    assert_eq!(i.factory.inventory.get(Item::Belt), stock);
    i.place(&mut v, area, Hearth, mid, 0).unwrap();
}

#[test]
fn diagonal_belt_clearance_matches_wall_placement_and_reload() {
    let mut v = Valley::new(0);
    let mut i = rig();
    let a = place(&mut i, &mut v, IndustrialCrate, p(-14., 0.), 0);
    let b = place(&mut i, &mut v, IndustrialCrate, p(-12., 4.), 0);
    let area = area(p(-10., 4.));
    i.connect(&v, area, a, b, LinkKind::Belt).unwrap();
    let wall = Block::new(Vec3::new(-12., 1.91, 2.), Vec3::new(2., 3.82, 0.18));
    let blocked = |other| overlap(wall, other);
    let with_wall = Area {
        blocked: &blocked,
        ..area
    };
    assert_eq!(i.blocked(wall), i.validate(&mut v, with_wall).is_err());
    assert!(i.blocked(wall));
    i.validate(&mut v, area).unwrap();
}

#[test]
fn hearth_placement_and_save_validation_agree_on_ceiling_clearance() {
    let mut valley = Valley::new(0);
    let mut works = rig();
    let base = p(-10., 0.);
    let a = area(base + 3. * Vec3::Z);
    let hearth = plant::hitbox(Hearth, base, 0);
    let flush = Block {
        min: hearth.min.with_y(hearth.max.y),
        max: hearth.max + Vec3::Y * 0.18,
    };
    // One millimetre of penetration was hidden by the old 2 mm placement inset.
    let low = Block {
        min: flush.min - Vec3::Y * 0.001,
        ..flush
    };
    let blocked = Area {
        blocked: &|b| crate::building::overlaps(b, low),
        ..a
    };
    let clear = Area {
        blocked: &|b| crate::building::overlaps(b, flush),
        ..a
    };

    let before = works.clone();
    assert!(!works.preview(&valley, blocked, Hearth, base, 0).0.valid);
    assert!(works.place(&mut valley, blocked, Hearth, base, 0).is_err());
    assert_eq!(works, before);

    assert!(works.preview(&valley, clear, Hearth, base, 0).0.valid);
    works.place(&mut valley, clear, Hearth, base, 0).unwrap();
    assert!(!works.blocked(flush));
    assert!(works.blocked(low));
    works.validate(&mut valley, clear).unwrap();
    assert!(works.validate(&mut valley, blocked).is_err());
}

#[test]
fn crossing_inclines_give_the_same_result_in_either_install_order() {
    let mut v = Valley::new(0);
    let mut i = rig();
    let decks = Area {
        ground: &|q| q.y,
        ..area(p(-24., -1.))
    };
    let ids = [
        (-22., 0., 0.),
        (-18., 2., 0.),
        (-20., 0., -4.),
        (-20., 3., 2.),
    ]
    .map(|(x, y, z)| {
        let base = Vec3::new(x, y, z);
        i.place(
            &mut v,
            Area {
                feet: base + 3. * Vec3::Z,
                ..decks
            },
            IndustrialCrate,
            base,
            0,
        )
        .unwrap()
    });
    let mut results = vec![];
    for [a, b, c, d] in [ids, [ids[2], ids[3], ids[0], ids[1]]] {
        let mut test = i.clone();
        let mut link = |x, y| {
            test.connect(
                &v,
                Area {
                    feet: p(-16., -1.),
                    ..decks
                },
                x,
                y,
                LinkKind::Belt,
            )
        };
        link(a, b).unwrap();
        results.push(link(c, d).is_ok());
        test.validate(&mut v, decks).unwrap();
    }
    assert_eq!(results[0], results[1]);
}

#[test]
fn long_service_branch_crosses_the_bank_and_stays_walk_through() {
    let mut v = Valley::new(0);
    let mut i = rig();
    place(&mut i, &mut v, Workbench, p(-8., 0.), 0);
    let b = place(&mut i, &mut v, Boiler, p(0., 0.), 0);
    let intake = place(&mut i, &mut v, Intake, p(16., 0.), 0);
    let a = area(p(2., 0.));
    i.connect(&v, a, intake, b, LinkKind::Water).unwrap();
    i.tick(&mut v);
    assert!(i.factory.progress.shore_water);
    let mut blocks = Vec::new();
    i.blocks(&mut blocks);
    assert_eq!(blocks.len(), 3);
    i.validate(&mut v, a).unwrap();
    let mut plant = Plant::default();
    i.sync(&mut plant);
    let run = i.runs().next().unwrap();
    assert_eq!(
        (run.a, run.b),
        plant.endpoints(intake, b, LinkKind::Water).unwrap()
    );
    let post = i
        .runs()
        .next()
        .unwrap()
        .parts()
        .find(|b| b.min.x > 5. && b.max.x < 12. && b.min.y < 0.1)
        .unwrap();
    assert!(i.blocked(Block::new(
        (post.min + post.max).with_y(0.1) * 0.5,
        Vec3::splat(0.08)
    )));
}

#[test]
fn physical_socket_must_match_and_can_be_reused_only_after_recovery() {
    use LinkKind::{Power, Steam};
    let mut v = Valley::new(0);
    let mut i = rig();
    place(&mut i, &mut v, Workbench, p(-4., -2.), 0);
    let turbine = place(&mut i, &mut v, Turbine, p(-12., 0.), 0);
    let receiver = place(&mut i, &mut v, Bender, p(-6., 2.), 1);
    let other = place(&mut i, &mut v, Bender, p(-6., -2.), 0);
    let site = area(p(-9., 0.));
    let before = i.clone();
    for (source, dest, kind) in [(receiver, turbine, Power), (turbine, receiver, Steam)] {
        assert!(i.service_ports(source, dest, kind).is_none());
        assert!(
            i.connect(&v, site, source, dest, kind)
                .unwrap_err()
                .contains("ports")
        );
        assert_eq!(i, before);
    }
    let ports = i.service_ports(turbine, receiver, Power).unwrap();
    assert_eq!(ports.faces(), ["East", "West"]);
    i.connect(&v, site, turbine, receiver, Power).unwrap();
    let after = i.clone();
    let busy = i.quote_link(&v, site, turbine, other, Power).unwrap_err();
    assert!(busy.contains("port already in use"), "{busy}");
    assert_eq!(
        i.connect(&v, site, turbine, other, Power).unwrap_err(),
        busy
    );
    assert_eq!(i, after);
    let mut plant = Plant::default();
    i.sync(&mut plant);
    assert_eq!(
        plant.endpoints(turbine, receiver, Power),
        Some((ports.a, ports.b))
    );
    let mut copy: Installations =
        serde_json::from_str(&serde_json::to_string(&i).unwrap()).unwrap();
    assert!(copy.validate(&mut v, site).unwrap().is_empty());
    let restored = copy.service_ports(turbine, receiver, Power).unwrap();
    assert_eq!(
        (restored.a, restored.b, restored.leads()),
        (ports.a, ports.b, ports.leads())
    );
    copy.disconnect(site.feet, turbine, receiver, Power)
        .unwrap();
    assert_eq!(copy.factory.inventory, before.factory.inventory);
    copy.connect(&v, site, turbine, other, Power).unwrap();
}

#[test]
fn fixed_socket_clears_a_low_rail_but_not_a_wall() {
    let mut v = Valley::new(0);
    let mut i = rig();
    place(&mut i, &mut v, Workbench, p(-4., 0.), 0);
    let boiler = place(&mut i, &mut v, Boiler, p(-10., 0.), 0);
    let turbine = place(&mut i, &mut v, Turbine, p(-8., 0.), 0);
    let feet = p(-8., 3.);
    let rail = Block::new(p(-9., 0.) + Vec3::Y * 0.55, Vec3::new(0.12, 1.1, 1.));
    let platform = Area {
        blocked: &|b| overlap(b, rail),
        ..area(feet)
    };
    i.connect(&v, platform, boiler, turbine, LinkKind::Steam)
        .unwrap();
    assert!(i.validate(&mut v, platform).unwrap().is_empty());
    let tall = Block {
        max: rail.max + Vec3::Y,
        ..rail
    };
    let wall = Area {
        blocked: &|b| overlap(b, tall),
        ..area(feet)
    };
    assert!(i.validate(&mut v, wall).is_err());
    i.disconnect(feet, boiler, turbine, LinkKind::Steam)
        .unwrap();
    assert!(
        i.quote_link(&v, platform, boiler, turbine, LinkKind::Steam)
            .is_ok()
    );
    assert!(
        i.quote_link(&v, wall, boiler, turbine, LinkKind::Steam)
            .is_err()
    );
}

#[test]
fn old_low_cable_that_would_intersect_an_overhang_is_returned() {
    let mut v = Valley::new(0);
    let mut i = rig();
    place(&mut i, &mut v, Workbench, p(-4., -2.), 0);
    let turbine = place(&mut i, &mut v, Turbine, p(-14., 0.), 0);
    let press = place(&mut i, &mut v, Bender, p(-4., 0.), 1);
    let alternate = place(&mut i, &mut v, Bender, p(-6., 4.), 1);
    let beam = Block::new(p(-9., 0.) + Vec3::Y * 1.78, Vec3::new(1., 0.12, 1.));
    let platform = Area {
        blocked: &|b| overlap(b, beam),
        ..area(p(-4., 3.))
    };
    let funds = i.factory.inventory.clone();
    assert!(
        i.quote_link(&v, platform, turbine, press, LinkKind::Power)
            .is_err()
    );
    i.factory.connect(turbine, press, LinkKind::Power).unwrap();
    // A blocked branch must not reserve the outlet ahead of a clear one.
    i.factory
        .connect(turbine, alternate, LinkKind::Power)
        .unwrap();
    let recover = i.validate(&mut v, platform).unwrap();
    assert_eq!(recover, [(turbine, press, LinkKind::Power)]);
    for (from, to, kind) in recover {
        i.factory.disconnect(from, to, kind).unwrap();
    }
    assert!(!i.blocked(beam));
    assert!(i.validate(&mut v, platform).unwrap().is_empty());
    i.factory
        .disconnect(turbine, alternate, LinkKind::Power)
        .unwrap();
    assert_eq!(i.factory.inventory, funds);
}

#[test]
fn belt_can_pass_under_a_pipe_but_not_through_a_support_in_either_order() {
    let mut v = Valley::new(0);
    for (x, blocked) in [(-10., true), (-12., false)] {
        let mut i = rig();
        place(&mut i, &mut v, Workbench, p(-4., -2.), 0);
        let boiler = place(&mut i, &mut v, Boiler, p(-16., 0.), 0);
        let crusher = place(&mut i, &mut v, Crusher, p(-4., 0.), 0);
        let a = place(&mut i, &mut v, IndustrialCrate, p(x, -4.), 0);
        let b = place(&mut i, &mut v, IndustrialCrate, p(x, 4.), 0);
        let steam = (boiler, crusher, LinkKind::Steam, area(p(-4., 3.)));
        let belt = (a, b, LinkKind::Belt, area(p(x + 2., 4.)));
        for [(l, r, first, start), (from, to, second, end)] in [[steam, belt], [belt, steam]] {
            let mut test = i.clone();
            test.connect(&v, start, l, r, first).unwrap();
            let quote = test.quote_link(&v, end, from, to, second);
            assert_eq!(quote.is_err(), blocked, "{first:?} at {x} {quote:?}");
        }
    }
}

#[test]
fn steam_can_pass_under_a_cable_between_its_supports() {
    let mut v = Valley::new(0);
    let mut i = rig();
    place(&mut i, &mut v, Workbench, p(-4., 0.), 0);
    let turbine = place(&mut i, &mut v, Turbine, p(-14., 0.), 0);
    let press = place(&mut i, &mut v, Bender, p(-6., 0.), 0);
    let boiler = place(&mut i, &mut v, Boiler, p(-10., -4.), 0);
    let mill = place(&mut i, &mut v, Wiremill, p(-10., 4.), 0);
    let a = area(p(-7., 2.));
    let power = (turbine, press, LinkKind::Power);
    let steam = (boiler, mill, LinkKind::Steam);
    for order in [[power, steam], [steam, power]] {
        let mut test = i.clone();
        for (from, to, kind) in order {
            test.connect(&v, a, from, to, kind).unwrap();
        }
        assert!(test.validate(&mut v, a).unwrap().is_empty());
    }
}

#[test]
fn services_cannot_cross_a_machine_a_wall_or_a_support() {
    use LinkKind::{Power, Steam};
    let mut v = Valley::new(0);
    let mut i = rig();
    place(&mut i, &mut v, Workbench, p(-4., -2.), 0);
    let turbine = place(&mut i, &mut v, Turbine, p(-16., 0.), 0);
    let press = place(&mut i, &mut v, Bender, p(-4., 0.), 0);
    let boiler = place(&mut i, &mut v, Boiler, p(-10., -4.), 0);
    let mill = place(&mut i, &mut v, Wiremill, p(-10., 4.), 0);
    let a = area(p(-7., 2.));
    let center = p(-10., 0.);
    let obstruction = place(&mut i, &mut v, Wiremill, center, 0);
    for (from, to, kind) in [(turbine, press, Power), (boiler, mill, Steam)] {
        assert!(
            i.quote_link(&v, a, from, to, kind)
                .unwrap_err()
                .contains("station")
        );
    }
    i.dismantle(&mut v, a.feet, obstruction).unwrap();
    let wall = Block::new(center + Vec3::Y, Vec3::new(0.1, 2., 1.));
    let blocked = Area {
        blocked: &|b| overlap(b, wall),
        ..a
    };
    assert!(
        i.quote_link(&v, blocked, turbine, press, Power)
            .unwrap_err()
            .contains("structure")
    );
    // A support at the midpoint of the LV span must block a crossing
    // despite the new cable height clearing the actual steam pipe.
    let power = (turbine, press, Power);
    let steam = (boiler, mill, Steam);
    for [(src, dst, first), (from, to, next)] in [[power, steam], [steam, power]] {
        let mut test = i.clone();
        test.connect(&v, a, src, dst, first).unwrap();
        assert!(!test.preview(&v, a, Wiremill, center, 0).0.valid);
        let before = test.clone();
        let why = test.quote_link(&v, a, from, to, next).unwrap_err();
        assert!(why.contains(first.name()), "{why}");
        assert_eq!(test.connect(&v, a, from, to, next).unwrap_err(), why);
        assert_eq!(test, before);
        // Preserve the first line and return the obstructed branch.
        test.factory.connect(from, to, next).unwrap();
        assert_eq!(test.validate(&mut v, a).unwrap(), [(from, to, next)]);
        test.disconnect(a.feet, from, to, next).unwrap();
        assert_eq!(test.factory.inventory, before.factory.inventory);
    }
}

#[test]
fn terrace_starter_needs_no_clearing_in_any_layout() {
    for layout in 0..=2 {
        let mut i = Installations::default();
        let mut v = Valley::new(layout);
        let initial = v.state().clone();
        for (item, n) in [
            (Item::Wood, 4),
            (Item::Stone, 8),
            (Item::RawCopper, 1),
            (Item::Coal, 1),
        ] {
            i.factory.inventory.add(item, n);
        }
        let a = area(Vec3::ZERO);
        let workbench = i.place(&mut v, a, Workbench, p(-4., 0.), 1).unwrap();
        assert!(i.preview(&v, a, Hearth, p(-4., 2.), 1).0.valid);
        assert!(i.preview(&v, a, Hearth, p(-4., -2.), 1).0.valid);
        let hearth = i.place(&mut v, a, Hearth, p(-4., -2.), 1).unwrap();
        assert_eq!(i.turns[&workbench], 1);
        assert_eq!(i.turns[&hearth], 1);
        i.factory.auto_feed(hearth).unwrap();
        for _ in 0..5 * HZ {
            i.tick(&mut v);
        }
        i.factory.collect(hearth).unwrap();
        assert_eq!(i.factory.inventory.get(Item::Copper), 1);
        assert_eq!(v.state(), &initial);
        let side = i.bounds(workbench).unwrap().max.x + crate::motion::RADIUS;
        i.validate(&mut v, area(Vec3::X * side)).unwrap();
    }
}

#[test]
fn nearby_query_matches_full_belt_and_station_geometry_on_long_spans() {
    for (a, b) in [
        ((-42., 4.), (-6., 4.)),
        ((-14., 12.), (-22., -8.)),
        ((-26., -8.), (-8., 10.)),
    ] {
        let mut i = rig();
        let mut v = Valley::new(0);
        let from = place(&mut i, &mut v, IndustrialCrate, p(a.0, a.1), 1);
        let to = place(&mut i, &mut v, IndustrialCrate, p(b.0, b.1), 2);
        // Compare collision queries independently of any flora along the run.
        i.factory.connect(from, to, LinkKind::Belt).unwrap();
        let mut all = Vec::new();
        i.blocks(&mut all);
        for j in 0..20 {
            let feet = p(a.0, a.1).lerp(p(b.0, b.1), j as f32 / 19.);
            let mut local = Vec::new();
            i.nearby_blocks(feet, &mut local);
            let query = Block::new(feet + Vec3::Y, Vec3::new(6., 10., 6.));
            let key = |b: &Block| (b.min, b.max);
            let expected: Vec<_> = all
                .iter()
                .filter(|&&b| overlap(query, b))
                .map(key)
                .collect();
            assert_eq!(local.iter().map(key).collect::<Vec<_>>(), expected);
        }
    }
}

#[test]
fn a_return_belt_needs_a_different_physical_path() {
    let mut v = Valley::new(0);
    let mut i = rig();
    let a = place(&mut i, &mut v, IndustrialCrate, p(-10., 0.), 0);
    let b = place(&mut i, &mut v, IndustrialCrate, p(-8., 0.), 1);
    let area = area(p(-8., 3.));
    i.connect(&v, area, a, b, LinkKind::Belt).unwrap();
    let before = i.clone();
    assert!(i.can_connect(&v, area, b, a, LinkKind::Belt).is_err());
    assert!(i.connect(&v, area, b, a, LinkKind::Belt).is_err());
    assert_eq!(i, before);
    i.validate(&mut v, area).unwrap();

    let mut corrupt = i.clone();
    corrupt.factory.connect(b, a, LinkKind::Belt).unwrap();
    assert!(corrupt.validate(&mut v, area).is_err());
    i.disconnect(area.feet, a, b, LinkKind::Belt).unwrap();
    i.connect(&v, area, b, a, LinkKind::Belt).unwrap();
    i.validate(&mut v, area).unwrap();
}

#[test]
fn a_paid_arch_clears_the_middle_bay_and_retains_its_shape_until_refunded() {
    let mut v = Valley::new(0);
    let mut i = rig();
    let a = place(&mut i, &mut v, BeltPost, p(-18., 0.), 0);
    let b = place(&mut i, &mut v, BeltPost, p(-6., 0.), 0);
    place(&mut i, &mut v, Hearth, p(-12., 0.), 0);
    let area = area(p(-12., 3.));
    let before = i.clone();
    let mut plan = BeltRequest {
        anchor: Some(a),
        end: BeltEnd::Station(b),
        arch: false,
        reverse: false,
    };
    assert!(
        i.lay_belt(&mut v, area, plan)
            .unwrap_err()
            .contains("station")
    );
    assert_eq!(i, before);
    plan.arch = true;
    assert_eq!(i.quote_belt(&v, area, plan).cost.unwrap(), 6);
    assert_eq!(i.lay_belt(&mut v, area, plan).unwrap(), b);
    let restored: Installations = serde_json::from_slice(&serde_json::to_vec(&i).unwrap()).unwrap();
    assert_eq!(restored, i);
    restored.validate(&mut v, area).unwrap();
    assert!(restored.blocked(Block::new(Vec3::new(-12., 2.94, 0.), Vec3::splat(0.1))));
    assert!(!restored.blocked(Block::new(Vec3::new(-12., 2., 0.), Vec3::splat(0.1))));
    let mut invalid = restored.clone();
    invalid.arches.insert((b, a));
    assert!(
        invalid
            .validate(&mut v, area)
            .unwrap_err()
            .contains("Missing conveyor")
    );
    i.disconnect(area.feet, a, b, LinkKind::Belt).unwrap();
    assert_eq!(i, before);
    i.lay_belt(&mut v, area, plan).unwrap();
    i.dismantle(&mut v, area.feet, a).unwrap();
    assert!(i.arches.is_empty());
    i.validate(&mut v, area).unwrap();
}

#[test]
fn a_free_end_is_requoted_before_commit_even_when_building_backwards() {
    let mut v = Valley::new(0);
    let mut i = rig();
    let a = place(&mut i, &mut v, IndustrialCrate, p(-6., 0.), 0);
    let area = area(p(-14., 3.));
    let plan = BeltRequest {
        anchor: Some(a),
        end: BeltEnd::Ground(p(-14., 0.)),
        arch: false,
        reverse: true,
    };
    let quote = i.quote_belt(&v, area, plan);
    assert_eq!(quote.cost.unwrap(), 5);
    let before = i.clone();
    let wall = Area {
        blocked: &|part| part.min.x < -10. && part.max.x > -10.,
        ..area
    };
    assert!(
        i.lay_belt(&mut v, wall, plan)
            .unwrap_err()
            .contains("structure")
    );
    assert_eq!(i, before);
    let b = i.lay_belt(&mut v, area, plan).unwrap();
    let run = i.runs().next().unwrap();
    assert_eq!(quote.ports, Some((run.a, run.b)));
    assert_eq!((i.factory.links[0].from, i.factory.links[0].to), (b, a));
    // A narrow rail would pass below the deck and through its rollers.
    assert!(i.blocked(Block::new(p(-10., 0.) + Vec3::Y * 0.59, Vec3::splat(0.025))));
    assert!(!i.blocked(Block::new(p(-10., 0.) + Vec3::Y * 0.52, Vec3::splat(0.025))));
    // The lane above the deck is reserved for parcels, but the player can
    // still stand on the metal surface and reload at the same position.
    let feet = p(-10., 0.) + Vec3::Y * 0.835;
    assert!(i.blocked(Block::new(feet + Vec3::Y * 0.1, Vec3::splat(0.05))));
    i.validate(&mut v, Area { feet, ..area }).unwrap();
}

#[test]
fn near_contact_wall_matches_construction_tolerance_on_reload() {
    let mut v = Valley::new(0);
    let mut i = rig();
    let a = place(&mut i, &mut v, IndustrialCrate, p(-46., -8.), 0);
    let b = place(&mut i, &mut v, IndustrialCrate, p(-28., 14.), 0);
    let area = area(p(-26., 14.));
    i.connect(&v, area, a, b, LinkKind::Belt).unwrap();
    // The rounded route now follows X first. Touch the guard rail by
    // 0.2 mm: greater than the shared construction/save tolerance.
    let wall = Block::new(
        Vec3::new(-42., 1.91, -8. + 0.295 + 0.09 - 0.0002),
        Vec3::new(2., 3.82, 0.18),
    );
    let blocked =
        |other: Block| (wall.max.min(other.max) - wall.min.max(other.min)).min_element() > 0.0001;
    let with_wall = Area {
        blocked: &blocked,
        ..area
    };
    assert!(i.validate(&mut v, with_wall).is_err());
    assert!(i.blocked(wall));
    i.validate(&mut v, area).unwrap();
}
