use super::*;
use solfall_sim::{Study, Tile};

fn factory() -> Factory {
    let mut f = Factory::default();
    for &item in Item::ALL {
        f.inventory.add(item, 1000);
    }
    f.progress.studies.extend(Study::ALL);
    f
}

#[test]
fn exhaust_warning_retints_the_ghost_and_resets_at_the_next_site() {
    let mut app = App::new();
    app.init_resource::<Assets<Mesh>>()
        .init_resource::<Assets<StandardMaterial>>()
        .add_plugins(PlantPlugin);
    let mut preview = |valid, warning| {
        let mut plant = app.world_mut().resource_mut::<Plant>();
        plant.preview(Some(Preview {
            kind: StationKind::Hearth,
            base: Vec3::Z * 3.,
            turns: 0,
            valid,
        }));
        if warning {
            plant.warn_preview();
        }
        app.update();
        let world = app.world_mut();
        world
            .query::<(Entity, &MeshMaterial3d<StandardMaterial>)>()
            .iter(world)
            .map(|(e, material)| (e, material.0.id()))
            .collect::<BTreeMap<_, _>>()
    };
    let clear = preview(true, false);
    let covered = preview(true, true);
    assert!(!clear.is_empty());
    assert!(clear.keys().eq(covered.keys()));
    assert_ne!(covered, clear);
    assert_eq!(preview(true, false), clear);
    let invalid = preview(false, false);
    assert_eq!(preview(false, true), invalid);
    assert_ne!(invalid.values().next(), covered.values().next());
}

#[test]
fn public_turns_follow_the_building_grid() {
    let mut f = factory();
    let id = f
        .place(StationKind::Workbench, Tile::new(4, 1, -6))
        .unwrap();
    let mut plant = Plant::default();
    plant.sync(&f);
    let p = Vec3::new(8., 1., -12.);
    assert_eq!(plant.station(id).unwrap().base, p);
    for (i, forward) in [Vec3::NEG_Z, Vec3::X, Vec3::Z, Vec3::NEG_X]
        .into_iter()
        .enumerate()
    {
        let turns = i as u8;
        let q = rotation(turns);
        assert!((q * Vec3::Z - forward).length() < 1e-5);
        plant.pose(id, p, turns);
        let preview = plant.station(id).unwrap();
        assert_eq!(preview.turns, turns);
        let b = hitbox(preview.kind, p, turns);
        let s = size(preview.kind);
        assert!((b.max - b.min - (q * s).abs()).length() < 1e-5);
        assert!(plant.marker(id).unwrap().y > b.max.y);
    }
}

#[test]
fn whole_station_meshes_fit_one_tile_in_motion() {
    for &kind in StationKind::ALL {
        let bounds = hitbox(kind, Vec3::ZERO, 2);
        assert!((bounds.max - bounds.min).xz().max_element() <= 2.);
        let parts = models::build(kind);
        let triangles: usize = parts.iter().map(|(_, shape)| shape.triangles.len()).sum();
        assert!((100..6500).contains(&triangles), "{kind:?} {triangles}");
        for (motion, shape) in parts {
            for tick in 0..24 {
                let status = Activity {
                    ticks: tick,
                    running: tick % 2 == 0,
                    fraction: tick as f32 / 23.,
                    samples: [tick % 2 == 0, tick % 2 == 1],
                };
                let offset = motion.offset(status);
                for (points, _) in &shape.triangles {
                    for &p in points {
                        let w = offset.transform_point(p);
                        assert!(
                            w.is_finite()
                                && w.cmpge(bounds.min - Vec3::splat(0.001)).all()
                                && w.cmple(bounds.max + Vec3::splat(0.001)).all(),
                            "{kind:?} {motion:?} {w:?}"
                        );
                    }
                }
                if matches!(motion, models::Motion::Fixed) {
                    break;
                }
            }
        }
    }
}

#[test]
fn running_mechanisms_advance_by_paid_ticks_only() {
    for kind in [
        StationKind::Crusher,
        StationKind::ForgeHammer,
        StationKind::Wiremill,
        StationKind::Turbine,
    ] {
        let before = Activity::default();
        let after = Activity {
            ticks: 4,
            running: true,
            ..before
        };
        let stopped = Activity {
            running: false,
            ..after
        };
        let parts = models::build(kind);
        assert!(
            parts
                .iter()
                .any(|(motion, _)| motion.offset(before) != motion.offset(after))
        );
        for (motion, _) in parts {
            assert_eq!(motion.offset(stopped), motion.offset(after));
        }
    }
}

#[test]
fn routed_cargo_follows_a_bend_and_stops_at_a_blocked_receiver() {
    let mut f = factory();
    let a = f.place(StationKind::Crate, Tile::default()).unwrap();
    let b = f.place(StationKind::Crate, Tile::new(8, 0, 0)).unwrap();
    f.connect(a, b, LinkKind::Belt).unwrap();
    f.stations
        .get_mut(&a)
        .unwrap()
        .output
        .add(Item::RawCopper, 2);
    let mut plant = Plant::default();
    for _ in 0..40 {
        f.tick();
    }
    plant.sync(&f);
    let deck = Vec3::Y * 0.74;
    plant.route(
        a,
        b,
        LinkKind::Belt,
        vec![deck, deck + Vec3::X * 3., deck + Vec3::new(3., 1., 7.)],
    );
    let (item, t) = plant.cargo_poses().next().unwrap();
    assert_eq!(item, Item::RawCopper);
    assert!((t.rotation * Vec3::Z - Vec3::X).length() < 1e-4);
    assert!((t.translation.y - 0.749).abs() < 1e-4);
    for _ in 0..44 {
        f.tick();
    }
    plant.sync(&f);
    let (_, on_ramp) = plant.cargo_poses().next().unwrap();
    assert!(on_ramp.translation.y > 1.);
    assert!((on_ramp.rotation * Vec3::Z).z > 0.97);
    f.set_paused(b, true).unwrap();
    for _ in 0..100 {
        f.tick();
    }
    plant.sync(&f);
    let queued = plant.cargo_poses().collect::<Vec<_>>();
    assert_eq!(queued.len(), 2);
    assert!(queued[0].1.translation.distance(queued[1].1.translation) > 0.38);
    for _ in 0..16 {
        f.tick();
    }
    plant.sync(&f);
    assert_eq!(plant.cargo_poses().collect::<Vec<_>>(), queued);
    f.disconnect(a, b, LinkKind::Belt).unwrap();
    plant.sync(&f);
    assert_eq!(plant.cargo_poses().count(), 0);
    assert!(plant.routes.is_empty());
}

#[test]
fn service_fittings_stay_outside_rotated_casings_on_hills_and_tight_bays() {
    use StationKind::*;
    for (source, target, kind) in [
        (Boiler, Wiremill, LinkKind::Steam),
        (Intake, Boiler, LinkKind::Water),
        (Turbine, Assembler, LinkKind::Power),
    ] {
        for turns in 0..4 {
            for delta in [Vec3::X * 2., Vec3::new(2., 1., 2.), Vec3::new(-4., -1., 2.)] {
                let a = Preview {
                    kind: source,
                    base: Vec3::ZERO,
                    turns,
                    valid: true,
                };
                let b = Preview {
                    kind: target,
                    base: delta,
                    turns: (turns + 1) % 4,
                    valid: true,
                };
                let (start, end) = endpoints(a, b, kind);
                let dir = delta.with_y(0.).normalize();
                assert!((end - start).dot(dir) > 0.);
                let line = links::build(kind, &[start, end]);
                for (station, outward) in [(a, dir), (b, -dir)] {
                    let bounds = hitbox(station.kind, station.base, station.turns);
                    let extent = (bounds.max - station.base).dot(outward.abs());
                    for (triangle, _) in &line.frame.triangles {
                        for point in *triangle {
                            // The mounting foot is fastened to the plinth.
                            let local = point - station.base;
                            if local.y > 0.18 {
                                assert!(
                                    local.dot(outward) >= extent - 0.0001,
                                    "{kind:?} {turns} {delta} {point}"
                                );
                            }
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn utility_risers_meet_the_plinth_and_live_flow_moves_the_needle() {
    use StationKind::*;
    let mut f = factory();
    f.place(Workbench, Tile::new(-2, 0, 0)).unwrap();
    let boiler = f.place(Boiler, Tile::new(0, 0, 0)).unwrap();
    let turbine = f.place(Turbine, Tile::new(3, 0, 0)).unwrap();
    let drill = f.place(Drill, Tile::new(5, 0, 1)).unwrap();
    let intake = f.place(Intake, Tile::new(0, 0, -3)).unwrap();
    let mut plant = Plant::default();
    plant.sync(&f);
    let (steam, _) = plant.endpoints(boiler, turbine, LinkKind::Steam).unwrap();
    assert!(steam.x > size(Boiler).x * 0.5 && steam.x < 1.);
    let (a, b) = plant.endpoints(turbine, drill, LinkKind::Power).unwrap();
    let line = links::build(LinkKind::Power, &[a, b]);
    let base = plant.station(drill).unwrap().base;
    let plinth = hitbox(Drill, base, 0);
    assert!(line.frame.triangles.iter().any(|(p, _)| {
        p.iter()
            .any(|v| v.y <= 0.18 && v.cmpge(plinth.min).all() && v.cmple(plinth.max).all())
    }));
    for id in [intake, turbine] {
        assert_eq!(plant.stations[&id].activity.fraction, 0.);
        f.stations.get_mut(&id).unwrap().running = true;
    }
    plant.sync(&f);
    for id in [intake, turbine] {
        assert!(plant.stations[&id].activity.fraction > 0.5);
    }
}

#[test]
fn cached_meshes_still_have_bounds_on_later_instances() {
    use bevy::render::primitives::Aabb;
    let mut app = App::new();
    app.init_resource::<Assets<Mesh>>()
        .init_resource::<Assets<StandardMaterial>>()
        .add_plugins(PlantPlugin);
    let mut f = factory();
    let mut ids = Vec::new();
    for i in 0..2 {
        f.place(StationKind::Crate, Tile::new(i * 2, 0, 0)).unwrap();
        app.world_mut().resource_mut::<Plant>().sync(&f);
        app.update();
        let world = app.world_mut();
        let current = world
            .query::<(&Mesh3d, &Aabb)>()
            .iter(world)
            .map(|(m, b)| {
                assert!(b.half_extents.is_finite() && b.half_extents.x > 0.);
                m.id()
            })
            .collect::<Vec<_>>();
        if i == 0 {
            assert_eq!(current.len(), 2);
            ids = current;
        } else {
            assert_eq!(current.len(), 4);
            assert!(current.into_iter().all(|id| ids.contains(&id)));
        }
    }
}

#[test]
fn turning_in_place_never_draws_overlapping_machine_shells() {
    let mut app = App::new();
    app.init_resource::<Assets<Mesh>>()
        .init_resource::<Assets<StandardMaterial>>()
        .add_plugins(PlantPlugin);
    let mut f = factory();
    let id = f.place(StationKind::Hearth, Tile::default()).unwrap();
    let mut plant = Plant::default();
    plant.sync(&f);
    let installed = plant.station(id).unwrap();
    app.insert_resource(plant);
    let mut meshes = |candidate| {
        app.world_mut().resource_mut::<Plant>().preview(candidate);
        app.update();
        app.world_mut()
            .query_filtered::<Entity, With<Mesh3d>>()
            .iter(app.world())
            .count()
    };
    let original = meshes(None);
    assert!(original >= 2);
    let turn = Preview {
        turns: 1,
        ..installed
    };
    // The ghost has the same parts but no contact shadow.
    assert_eq!(meshes(Some(turn)), original - 1);
    assert_eq!(
        meshes(Some(Preview {
            valid: false,
            ..turn
        })),
        original
    );
    assert_eq!(
        meshes(Some(Preview {
            base: Vec3::X * 4.,
            ..turn
        })),
        2 * original - 1
    );
    assert_eq!(meshes(None), original);
}

#[test]
fn meshes_survive_ticks_without_rebuild_and_despawn_on_exit() {
    let mut app = App::new();
    app.init_resource::<Assets<Mesh>>()
        .init_resource::<Assets<StandardMaterial>>()
        .add_plugins(PlantPlugin);
    let mut f = factory();
    let a = f.place(StationKind::Workbench, Tile::default()).unwrap();
    let b = f.place(StationKind::Hearth, Tile::new(2, 0, 0)).unwrap();
    let mut plant = Plant::default();
    plant.sync(&f);
    let (start, end) = plant.endpoints(a, b, LinkKind::Belt).unwrap();
    plant.preview_link(Some((LinkKind::Belt, start, end, true)));
    plant.preview(Some(Preview {
        kind: StationKind::Boiler,
        base: Vec3::Z * 3.,
        turns: 1,
        valid: false,
    }));
    app.insert_resource(plant);
    app.update();
    let geometry = |app: &mut App| {
        app.world_mut()
            .query_filtered::<Entity, With<Mesh3d>>()
            .iter(app.world())
            .collect::<Vec<_>>()
    };
    let original = geometry(&mut app);
    assert!(!original.is_empty());
    // Placed machines cast shadows. The station and belt previews and contact decals must not.
    let world = app.world();
    let materials = world.resource::<Assets<StandardMaterial>>();
    for &entity in &original {
        let handle = world
            .get::<MeshMaterial3d<StandardMaterial>>(entity)
            .unwrap();
        let material = materials.get(&handle.0).unwrap();
        assert_eq!(
            world.get::<bevy::pbr::NotShadowCaster>(entity).is_some(),
            material.alpha_mode == AlphaMode::Blend
        );
    }
    f.tick();
    app.world_mut().resource_mut::<Plant>().sync(&f);
    app.update();
    assert_eq!(geometry(&mut app), original);
    f.upgrade(b, StationKind::Boiler).unwrap();
    app.world_mut().resource_mut::<Plant>().sync(&f);
    app.update();
    assert_ne!(geometry(&mut app), original);
    app.world_mut().resource_mut::<Plant>().clear();
    app.update();
    assert!(geometry(&mut app).is_empty());
}
