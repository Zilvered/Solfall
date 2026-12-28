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
fn picking_a_station_marks_only_industrial_ports_without_a_phantom_deck() {
    let mut f = factory();
    let manual = f.place(StationKind::Crate, Tile::default()).unwrap();
    let industrial = f
        .place(StationKind::IndustrialCrate, Tile::new(3, 0, 0))
        .unwrap();
    let mut plant = Plant::default();
    plant.sync(&f);
    plant.preview_port(manual, Vec3::X, false, false);
    assert!(plant.port_marker.is_none());
    plant.preview_port(industrial, Vec3::X, false, true);
    let (_, outlet, tip, _) = plant.port_marker.unwrap();
    assert!(tip.x < outlet.x);
    plant.preview_port(industrial, Vec3::X, true, true);
    assert_eq!(plant.port_marker, Some((LinkKind::Belt, tip, outlet, true)));
    assert!(plant.proposed.is_none());
    plant.preview_link(None);
    assert!(plant.port_marker.is_none());
}

#[test]
fn reversing_a_bent_incline_preserves_the_corridor_and_hits_both_ports() {
    let source = Preview {
        kind: StationKind::IndustrialCrate,
        base: Vec3::ZERO,
        turns: 1,
        valid: true,
    };
    let target = Preview {
        kind: StationKind::ElectricFurnace,
        base: Vec3::new(8., 1., -6.),
        turns: 2,
        valid: true,
    };
    let (a, b) = belt_endpoints(source, target);
    assert_eq!(belt_endpoints(target, source), (b, a));
    assert_eq!(a.x, hitbox(source.kind, source.base, source.turns).max.x);
    assert_eq!(b.z, hitbox(target.kind, target.base, target.turns).max.z);
    for arch in [false, true] {
        let forward = belt::Deck::new(a, b, arch);
        let reverse = belt::Deck::new(b, a, arch);
        assert_eq!(forward.points().len(), reverse.points().len());
        assert!(forward.points().len() >= 7);
        assert_eq!(forward.points().first(), Some(&a));
        assert_eq!(forward.points().last(), Some(&b));
        for (x, y) in forward.points().iter().zip(reverse.points().iter().rev()) {
            assert!(x.distance(*y) < 0.0001);
        }
        assert_eq!(forward.points().iter().any(|p| p.y > b.y + 1.), arch);
    }
}

#[test]
fn a_parcel_stopped_on_an_unfinished_post_stays_visible() {
    let mut f = factory();
    let a = f
        .place(StationKind::IndustrialCrate, Tile::default())
        .unwrap();
    let post = f.place(StationKind::BeltPost, Tile::new(3, 0, 0)).unwrap();
    f.connect(a, post, LinkKind::Belt).unwrap();
    f.insert(a, Item::RawCopper, 1).unwrap();
    for _ in 0..5 * solfall_sim::HZ {
        f.tick();
    }
    let mut plant = Plant::default();
    plant.sync(&f);
    let cargo: Vec<_> = plant.cargo_poses().collect();
    assert_eq!(cargo.len(), 1);
    assert_eq!(cargo[0].0, Item::RawCopper);
    assert!(cargo[0].1.translation.distance(Vec3::new(6., 0.749, 0.)) < 0.001);
    f.dismantle(post).unwrap();
    plant.sync(&f);
    assert!(plant.cargo_poses().next().is_none());
}

#[test]
fn routed_cargo_follows_a_bend_and_stops_at_a_blocked_receiver() {
    let mut f = factory();
    let a = f
        .place(StationKind::IndustrialCrate, Tile::default())
        .unwrap();
    let b = f
        .place(StationKind::IndustrialCrate, Tile::new(8, 0, 0))
        .unwrap();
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
fn belt_mouths_meet_the_deck_at_all_rotations_and_leave_the_lane_open() {
    use StationKind::*;
    for &kind in StationKind::ALL {
        if !(kind.can_receive(LinkKind::Belt) || kind.can_send(LinkKind::Belt))
            || matches!(kind, Splitter | Merger | BeltPost)
        {
            continue;
        }
        let fixed = &models::build(kind)[0].1;
        for normal in [Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z] {
            let mouth = belt::mount(kind, 0, normal);
            let across = Vec3::Y.cross(normal);
            // Both cheeks touch the two rails of the external deck. They
            // cannot intersect the item lane on the coupling plane.
            let mut rails = [false; 2];
            for (triangle, _) in &fixed.triangles {
                for &point in triangle {
                    let delta = point - mouth;
                    if delta.dot(normal).abs() < 0.0001 && (0.01..0.1).contains(&delta.y) {
                        let x = delta.dot(across);
                        assert!(x.abs() > 0.19, "{kind:?} {point:?}");
                        if (0.216..0.302).contains(&x.abs()) {
                            rails[usize::from(x > 0.)] = true;
                        }
                    }
                }
            }
            assert_eq!(rails, [true; 2], "{kind:?} {normal:?}");
            for turns in 0..4 {
                let world_normal = (rotation(turns) * normal).round();
                let socket = belt::mount(kind, turns, world_normal);
                assert!(socket.distance(rotation(turns) * mouth) < 0.0001);
                assert_eq!(socket.y, links::port_height(LinkKind::Belt));
            }
        }
    }
}

#[test]
fn side_feeders_and_front_elbows_have_fixed_backing() {
    // A deck can line up with both rails while its other end hangs in
    // space. Check that each pan actually crosses the bender upright.
    let press = &models::build(StationKind::Bender)[0].1;
    for side in [-1., 1.] {
        let x = 0.613 + 0.236 * 0.5; // outer face of the fixed column
        assert!(
            press.triangles.iter().any(|(tri, _)| {
                tri.iter()
                    .all(|p| (0.6..0.71).contains(&p.y) && p.z.abs() < 0.30)
                    && tri.iter().any(|p| p.x * side >= 0.91)
                    && tri.iter().any(|p| p.x * side < x && p.z < 0.)
            }),
            "detached side feeder {side}"
        );
    }

    // The front elbow seats cross the fixed annulus. The rotor is
    // inside the 0.607 m bore and must remain free to spin.
    let turbine = &models::build(StationKind::Turbine)[0].1;
    let center = Vec2::new(0., 1.244);
    for seat in [Vec2::new(-0.695, 1.39), Vec2::new(0., 1.948)] {
        assert!(
            turbine.triangles.iter().any(|(tri, _)| {
                tri.iter().all(|p| {
                    let radial = p.truncate().distance(center);
                    (0.607..0.83).contains(&radial) && p.truncate().distance(seat) < 0.15
                }) && tri.iter().any(|p| p.z < 0.64)
                    && tri.iter().any(|p| p.z > 0.67)
            }),
            "missing turbine seat at {seat:?}"
        );
    }
}

#[test]
fn fixed_utility_fittings_match_each_stations_actual_connections() {
    for &station in StationKind::ALL {
        let parts = models::build(station);
        let fixed = &parts
            .iter()
            .find(|(motion, _)| matches!(motion, models::Motion::Fixed))
            .unwrap()
            .1;
        for &kind in LinkKind::ALL {
            let mut normals = vec![];
            for socket in utility::mounts(station).filter(|p| p.kind == kind) {
                assert_eq!(socket.outlet, station.can_send(kind));
                assert_eq!(!socket.outlet, station.can_receive(kind));
                assert!(!normals.contains(&socket.normal));
                // The open bore has a complete annular rim on the same
                // plane as the hose end, fixed even while the drive turns.
                let mut rim = [false; 4];
                for (triangle, _) in &fixed.triangles {
                    for &point in triangle {
                        let d = point - socket.face;
                        if d.dot(socket.normal).abs() < 0.0001 && (0.05..0.18).contains(&d.length())
                        {
                            let across = d.dot(Vec3::Y.cross(socket.normal));
                            rim[0] |= across > 0.05;
                            rim[1] |= across < -0.05;
                            rim[2] |= d.y > 0.05;
                            rim[3] |= d.y < -0.05;
                        }
                    }
                }
                assert!(rim.into_iter().all(|edge| edge), "{station:?} {socket:?}");
                normals.push(socket.normal);
                assert_eq!(socket.face.y, links::port_height(kind));
                assert_eq!(socket.face.with_y(0.), size(station) * socket.normal * 0.5);
            }
            let usable =
                kind != LinkKind::Belt && (station.can_send(kind) || station.can_receive(kind));
            assert_eq!(
                normals.len(),
                if usable { 4 } else { 0 },
                "{station:?} {kind:?}"
            );
        }
    }
}

#[test]
fn service_fittings_stay_outside_rotated_casings_on_hills_and_tight_bays() {
    use StationKind::*;
    for (source, target, kind) in [
        (Boiler, Wiremill, LinkKind::Steam),
        (Boiler, ForgeHammer, LinkKind::Steam),
        (Boiler, Crusher, LinkKind::Steam),
        (Boiler, Turbine, LinkKind::Steam),
        (Turbine, Bender, LinkKind::Power),
        (Turbine, ElectricFurnace, LinkKind::Power),
        (Turbine, Drill, LinkKind::Power),
        (Intake, Boiler, LinkKind::Water),
        (Turbine, Assembler, LinkKind::Power),
    ] {
        for turns in 0..4 {
            for delta in [
                Vec3::X * 2.,
                Vec3::new(2., 1., 2.),
                Vec3::new(-4., -1., 2.),
                Vec3::new(-2., 1., -2.),
                Vec3::new(2., -1., -4.),
                Vec3::new(0., 1., -2.),
            ] {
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
                let ports = utility::connection(a, b, kind).unwrap();
                assert!(utility::connection(b, a, kind).is_none());
                let path = belt::Deck::service(ports.a, ports.b, ports.leads());
                let line = links::build(kind, path.points());
                for (station, end) in [(a, ports.a), (b, ports.b)] {
                    let socket = utility::mounts(station.kind)
                        .find(|m| {
                            m.kind == kind
                                && (station.base + rotation(station.turns) * m.face).distance(end)
                                    < 0.0001
                        })
                        .expect("link must end on the rotated fitting");
                    let outward = (rotation(station.turns) * socket.normal).round();
                    let mut seated = false;
                    for (triangle, _) in &line.frame.triangles {
                        for point in *triangle {
                            let gap = (point - end).dot(outward);
                            assert!(gap >= -0.0001, "{kind:?} {turns} {delta} {point}");
                            seated |= gap.abs() < 0.0001;
                        }
                    }
                    assert!(seated);
                }
            }
        }
    }
}

#[test]
fn service_preview_and_installed_path_match_and_live_flow_moves_the_needle() {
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
    assert_eq!(steam.x, size(Boiler).x * 0.5);
    assert!(plant.endpoints(boiler, drill, LinkKind::Power).is_none());
    assert!(plant.endpoints(drill, turbine, LinkKind::Power).is_none());
    let cable = (turbine, drill, LinkKind::Power);
    let ports = utility::connection(
        plant.station(turbine).unwrap(),
        plant.station(drill).unwrap(),
        cable.2,
    );
    plant.preview_service(cable.2, ports, true);
    let path = plant.path(cable).unwrap();
    assert_eq!(path.points().len(), 4);
    assert_eq!(plant.preview_path().unwrap().points(), path.points());
    plant.preview_link(None);
    assert!(plant.preview_path().is_none());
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

#[test]
fn inspection_traces_only_connected_suppliers_and_restores_original_materials() {
    use LinkKind::{Power, Steam, Water};
    use StationKind::*;
    let mut f = factory();
    f.place(Workbench, Tile::new(-2, 0, 0)).unwrap();
    let boiler = f.place(Boiler, Tile::new(0, 0, 0)).unwrap();
    let turbine = f.place(Turbine, Tile::new(3, 0, 0)).unwrap();
    let bender = f.place(Bender, Tile::new(5, 0, 1)).unwrap();
    let intake = f.place(Intake, Tile::new(0, 0, -3)).unwrap();
    let crusher = f.place(Crusher, Tile::new(0, 0, 3)).unwrap();
    f.connect(boiler, crusher, Steam).unwrap();
    f.connect(intake, boiler, Water).unwrap();
    f.connect(turbine, bender, Power).unwrap();
    f.connect(boiler, turbine, Steam).unwrap();
    f.set_paused(turbine, true).unwrap();

    let mut app = App::new();
    app.init_resource::<Assets<Mesh>>()
        .init_resource::<Assets<StandardMaterial>>()
        .add_plugins(PlantPlugin);
    let mut render = |f: &Factory, target, expected: &[Id]| {
        let mut plant = app.world_mut().resource_mut::<Plant>();
        plant.sync(f);
        plant.inspect_supply(target);
        assert_eq!(plant.suppliers, expected.iter().copied().collect());
        app.update();
        let world = app.world_mut();
        world
            .query::<(Entity, &MeshMaterial3d<StandardMaterial>)>()
            .iter(world)
            .map(|(e, mat)| (e, mat.0.id()))
            .collect::<BTreeMap<_, _>>()
    };
    let untouched = render(&f, None, &[]);
    let lit = render(&f, Some(bender), &[boiler, turbine, intake]);
    assert_eq!(
        untouched.keys().collect::<Vec<_>>(),
        lit.keys().collect::<Vec<_>>()
    );
    assert!(untouched.iter().filter(|(id, m)| lit[id] != **m).count() >= 6);
    assert_eq!(lit, render(&f, Some(bender), &[boiler, turbine, intake]));
    assert_eq!(untouched, render(&f, None, &[]));
    render(&f, Some(crusher), &[boiler, intake]);
    f.disconnect(boiler, crusher, Steam).unwrap();
    render(&f, Some(crusher), &[]);
    f.connect(boiler, crusher, Steam).unwrap();
    render(&f, Some(crusher), &[boiler, intake]);
}
