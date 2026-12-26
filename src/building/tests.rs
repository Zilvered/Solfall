use super::*;
use crate::motion::{Block, Motion};
use bevy::{asset::ron, render::mesh::VertexAttributeValues};

const AWAY: Vec3 = Vec3::new(6., 0., 6.);

fn flat(_: f32, _: f32) -> f32 {
    0.
}

fn plan(shape: Shape) -> Plan {
    Plan::new(shape, Finish::Timber, 0, 0, 0, 0)
}

fn add(world: &mut Buildings, p: Plan) -> Id {
    world.place(p, flat, AWAY, |_| false).unwrap()
}

fn result(world: &Buildings, p: Plan) -> Result<(), BuildError> {
    world.preview(p, flat, AWAY, |_| false).result
}

fn base() -> Buildings {
    let mut world = Buildings::default();
    add(&mut world, plan(Shape::Foundation));
    world
}

#[test]
fn complete_room_both_finishes_and_reverse_order_refunds() {
    for finish in [Finish::Timber, Finish::Metal] {
        let mut world = Buildings::default();
        let mut receipt = Vec::new();
        for (shape, turn) in [
            (Shape::Foundation, 0),
            (Shape::Doorway, 0),
            (Shape::Window, 1),
            (Shape::Wall, 2),
            (Shape::Railing, 3),
            (Shape::Sign, 0),
            (Shape::Lamp, 0),
            (Shape::Column, 1),
            (Shape::PitchedRoof, 0),
        ] {
            let p = Plan::new(shape, finish, 0, 0, 0, turn);
            assert!(!p.bill().is_empty() && p.bill().iter().all(|(_, count)| *count > 0));
            let id = add(&mut world, p.clone());
            receipt.push((id, p));
        }
        assert_eq!(world.iter().len(), receipt.len());
        assert_eq!(world.can_remove(1), Err(BuildError::InUse(2)));
        for (id, original) in receipt.into_iter().rev() {
            let returned = world.remove(id).unwrap();
            assert_eq!(returned.bill(), original.bill());
            assert_eq!(returned, original);
            assert_eq!(world.remove(id), Err(BuildError::Missing));
        }
        assert_eq!(world.iter().len(), 0);
        assert_eq!(world.at(0, 0).count(), 0);
        assert!(world.raycast(Vec3::Y, Vec3::NEG_Y, 2.).is_none());
    }
}

#[test]
fn opposite_edges_and_shared_corners_reject_duplicates() {
    let mut world = base();
    add(&mut world, plan(Shape::Foundation).next());
    let north = add(&mut world, plan(Shape::Window));
    let duplicate = Plan::new(Shape::Doorway, Finish::Metal, 0, 0, -1, 2);
    assert_eq!(result(&world, duplicate), Err(BuildError::Occupied(north)));
    let corner = add(&mut world, plan(Shape::Column));
    let duplicate = Plan::new(Shape::Column, Finish::Metal, 0, 0, -1, 3);
    assert_eq!(result(&world, duplicate), Err(BuildError::Occupied(corner)));
    let mut p = plan(Shape::Wall);
    for expected in [Vec3::NEG_Z, Vec3::X, Vec3::Z, Vec3::NEG_X] {
        assert_eq!(p.anchor(), expected);
        assert_eq!(p.forward(), expected);
        assert_eq!(p.next().center(), p.right() * BAY);
        p.rotate();
    }
    assert_eq!(p, plan(Shape::Wall));
}

#[test]
fn exact_fit_supports_and_validation_failures_are_atomic() {
    let mut world = Buildings::default();
    let ground = |x: f32, z: f32| 1.25 + x * 0.21 + z * 0.44;
    let mut p = plan(Shape::Foundation);
    assert_eq!(foundation_level(0, 0, ground), Ok(2));
    assert_eq!(
        world.place(p.clone(), ground, AWAY, |_| false),
        Err(BuildError::Buried)
    );
    p.y = 10;
    assert_eq!(
        world.place(p.clone(), ground, AWAY, |_| false),
        Err(BuildError::TooHigh)
    );
    p.y = 2;
    let preview = world.preview(p.clone(), ground, AWAY, |_| false);
    assert_eq!(preview.result, Ok(()));
    assert!(preview.piece.piers[0] > preview.piece.piers[2] + 0.95);
    assert!(
        preview
            .piece
            .intersects(Block::new(Vec3::new(-0.76, 1.4, -0.76), Vec3::splat(0.10)))
    );
    assert!(
        !preview
            .piece
            .intersects(Block::new(Vec3::new(0., 1.4, 0.), Vec3::splat(0.1)))
    );
    assert_eq!(
        world.place(p.clone(), ground, Vec3::Y, |_| false),
        Err(BuildError::PlayerInWay)
    );
    assert_eq!(
        world.place(p.clone(), ground, AWAY, |b| b.min.y < 1.),
        Err(BuildError::Obstructed)
    );
    assert_eq!(world.iter().len(), 0);
    assert_eq!(world.place(p, ground, AWAY, |_| false), Ok(1));
    assert_eq!(world.get(1), Some(&preview.piece));
    assert_eq!(world.validate_terrain(ground), Ok(()));
    assert_eq!(world.validate_terrain(flat), Err(BuildError::InvalidSave));
    assert_eq!(
        foundation_level(250, 0, ground),
        Err(BuildError::OutOfBounds)
    );
    assert_eq!(
        foundation_level(0, 0, |_, _| f32::NAN),
        Err(BuildError::OutOfBounds)
    );
    assert_eq!(foundation_level(249, -249, flat), Ok(0));
}

#[test]
fn reachability_accepts_alternate_support_but_rejects_floating_loops() {
    let mut world = base();
    let mut p = plan(Shape::Floor).next();
    assert_eq!(result(&world, p.next()), Err(BuildError::Unsupported));
    let first = add(&mut world, p.clone());
    p = p.next();
    let second = add(&mut world, p.clone());
    p.rotate();
    let third = add(&mut world, p.next());
    assert_eq!(world.remove(1), Err(BuildError::InUse(first)));
    let mut other = p.next().next();
    other.shape = Shape::Foundation;
    let new_root = add(&mut world, other);
    world.remove(1).unwrap();
    assert_eq!(world.remove(new_root), Err(BuildError::InUse(first)));
    assert_eq!(world.remove(second), Err(BuildError::InUse(first)));
    for id in [first, second, third, new_root] {
        world.remove(id).unwrap();
    }
}

#[test]
fn an_upper_story_needs_a_wall_or_column_and_clear_headroom() {
    let mut world = base();
    let mut floor = plan(Shape::Floor);
    floor.y = STORY;
    assert_eq!(result(&world, floor.clone()), Err(BuildError::Unsupported));
    let wall = add(&mut world, plan(Shape::Wall));
    let deck = add(&mut world, floor);
    assert_eq!(
        result(&world, plan(Shape::FlatRoof)),
        Err(BuildError::Occupied(deck))
    );
    let column = add(&mut world, plan(Shape::Column));
    world.remove(wall).unwrap();
    let mut wall = plan(Shape::Wall);
    wall.y = STORY;
    add(&mut world, wall);
    assert_eq!(world.remove(column), Err(BuildError::InUse(deck)));
    assert_eq!(world.walk_height(Vec3::Y * 4., 0.), 4.);
    assert_eq!(world.walk_height(Vec3::ZERO, 0.), 0.);
}

#[test]
fn interact_with_actual_shutter_and_guard_people_and_routes() {
    let mut world = base();
    let door = add(&mut world, plan(Shape::Doorway));
    let ray = |world: &Buildings| world.raycast(Vec3::Y * 1.6, Vec3::NEG_Z * 6., 3.);
    let hit = ray(&world).unwrap();
    assert_eq!(hit.id, door);
    assert_eq!(hit.normal, Vec3::Z);
    assert!((hit.distance - 0.91).abs() < 0.001);
    assert!(world.raycast(Vec3::Y, Vec3::NEG_Z, 0.8).is_none());
    assert!(world.raycast(Vec3::Y, Vec3::ZERO, 3.).is_none());
    assert!(world.raycast(Vec3::Y, Vec3::NAN, 3.).is_none());
    let line = Block::new(Vec3::new(0., 1., -1.), Vec3::new(1.4, 1., 2.5));
    assert!(world.intersects(line));
    assert_eq!(world.toggle_door(door, AWAY), Ok(true));
    assert!(ray(&world).is_none());
    assert!(!world.intersects(line));
    assert_eq!(
        world
            .raycast(Vec3::new(0.88, 1., 0.), Vec3::NEG_Z, 2.)
            .unwrap()
            .id,
        door
    );
    assert_eq!(
        world.raycast(Vec3::Y * 2.6, Vec3::NEG_Z, 2.).unwrap().id,
        door
    );
    assert_eq!(
        world.toggle_door(door, Vec3::NEG_Z),
        Err(BuildError::PlayerInWay)
    );
    assert_eq!(
        world.toggle_door_checked(door, AWAY, |b| space::overlaps(line, b)),
        Err(BuildError::Obstructed)
    );
    assert!(world.get(door).unwrap().open);
    assert_eq!(world.toggle_door(door, AWAY), Ok(false));
    assert_eq!(world.toggle_door(1, AWAY), Err(BuildError::NotDoor));
}

#[test]
fn extending_a_flat_roof_preserves_its_story_but_a_wall_uses_the_upper_deck() {
    let mut world = base();
    add(&mut world, plan(Shape::Wall));
    add(&mut world, plan(Shape::FlatRoof));
    let edge = world
        .raycast(Vec3::new(2., 3.92, 0.), Vec3::NEG_X, 4.)
        .unwrap();
    for shape in [Shape::FlatRoof, Shape::PitchedRoof] {
        let roof = world.snap(&plan(shape), edge.point, Some(edge), flat);
        assert_eq!((roof.x, roof.y, roof.z), (1, 0, 0));
        assert_eq!(result(&world, roof), Ok(()));
    }
    let top = world
        .raycast(Vec3::new(-0.8, 5., 0.), Vec3::NEG_Y, 4.)
        .unwrap();
    let roof = world.snap(&plan(Shape::FlatRoof), top.point, Some(top), flat);
    assert_eq!((roof.x, roof.y, roof.z), (-1, 0, 0));
    add(&mut world, roof);
    let wall = world.snap(&plan(Shape::Wall), top.point, Some(top), flat);
    assert_eq!((wall.x, wall.y, wall.z), (0, STORY, 0));
    assert_eq!(result(&world, wall), Ok(()));
}

#[test]
fn actual_motion_passes_open_door_and_stops_before_a_closed_one() {
    let mut world = base();
    let id = add(&mut world, plan(Shape::Doorway));
    let mut body = Motion::new(Vec3::ZERO);
    let mut blocks = Vec::new();
    for stage in 0..2 {
        for _ in 0..18 {
            blocks.clear();
            world.nearby_blocks(body.feet, &mut blocks);
            body.step_on(1. / 60., Vec3::NEG_Z, true, false, &blocks, |feet| {
                world.walk_height(feet, 0.)
            });
        }
        if stage == 0 {
            assert!((body.feet.z + 0.61).abs() < 0.001);
            world.toggle_door(id, body.feet).unwrap();
        }
    }
    assert!(body.feet.z < -2.8);
}

#[test]
fn low_overhead_floor_keeps_the_first_riser_solid() {
    let mut world = base();
    add(&mut world, plan(Shape::Stair));
    add(
        &mut world,
        Plan::new(Shape::Foundation, Finish::Timber, 1, 2, 0, 0),
    );
    let slab = add(
        &mut world,
        Plan::new(Shape::Floor, Finish::Timber, 0, 2, 0, 0),
    );
    let mut player = Motion::new(Vec3::new(0., 0., 1.4));
    let mut blocks = Vec::new();
    for _ in 0..6 {
        blocks.clear();
        world.nearby_blocks(player.feet, &mut blocks);
        player.step_on(1. / 60., Vec3::NEG_Z, true, false, &blocks, |p| {
            world.walk_height(p, 0.)
        });
        assert!(!world.occupies_player(player.feet));
        assert_eq!(player.feet.y, 0.);
    }
    assert!(player.feet.z >= 1.299);
    world.remove(slab).unwrap();
    blocks.clear();
    world.nearby_blocks(player.feet, &mut blocks);
    player.step_on(1. / 60., Vec3::NEG_Z, true, false, &blocks, |p| {
        world.walk_height(p, 0.)
    });
    assert!(player.feet.y > 0.15);
}

#[test]
fn a_ceiling_over_the_approach_also_limits_a_riser() {
    let mut world = base();
    add(&mut world, plan(Shape::Stair));
    add(
        &mut world,
        Plan::new(Shape::Foundation, Finish::Timber, 0, 2, 1, 0),
    );
    let mut player = Motion::new(Vec3::new(0., 0., 1.4));
    let mut blocks = Vec::new();
    world.nearby_blocks(player.feet, &mut blocks);
    player.step_on(1. / 60., Vec3::NEG_Z, true, false, &blocks, |p| {
        world.walk_height(p, 0.)
    });
    assert!(!world.occupies_player(player.feet));
    assert_eq!(player.feet.y, 0.);
    assert!(player.feet.z >= 1.299);
}

#[test]
fn station_support_ignores_neighbouring_stairs_and_decks_above_or_beside_probe() {
    let mut world = Buildings::default();
    let base = Plan::new(Shape::Foundation, Finish::Timber, -8, 1, 0, 0);
    add(&mut world, base.clone());
    let probe = Vec3::new(-16., 1., -0.82);
    assert_eq!(world.support_height(probe, 0.), 1.);
    add(
        &mut world,
        Plan::new(Shape::Stair, Finish::Timber, -8, 1, -1, 0),
    );
    assert!(world.walk_height(probe, 0.) > 1.);
    assert_eq!(world.support_height(probe, 0.), 1.);
    assert_eq!(world.support_height(probe.with_y(0.99999), 0.), 1.);
    assert_eq!(world.support_height(probe.with_y(0.95), 0.), 0.);
    assert_eq!(world.support_height(probe.with_z(-1.05).with_y(2.), 0.), 0.);
    add(
        &mut world,
        Plan {
            shape: Shape::Wall,
            turn: 2,
            ..base.clone()
        },
    );
    add(
        &mut world,
        Plan {
            shape: Shape::FlatRoof,
            ..base
        },
    );
    assert_eq!(world.support_height(probe.with_y(4.), 0.), 1.);
    assert_eq!(world.support_height(probe.with_y(5.), 0.), 5.);
}

#[test]
fn stairs_support_a_four_metre_landing_and_admit_a_sprinting_player() {
    let mut world = base();
    let mut stair = plan(Shape::Stair).next();
    stair.y = 0;
    for _ in 0..4 {
        add(&mut world, stair.clone());
        stair = stair.next();
    }
    stair.shape = Shape::Floor;
    add(&mut world, stair);
    let mut body = Motion::new(Vec3::ZERO);
    let mut blocks = Vec::new();
    let mut highest = 0.0_f32;
    for dir in [Vec3::NEG_Z, Vec3::Z] {
        for _ in 0..75 {
            blocks.clear();
            world.nearby_blocks(body.feet, &mut blocks);
            body.step_on(1. / 60., dir, true, false, &blocks, |feet| {
                world.walk_height(feet, 0.)
            });
            highest = highest.max(body.feet.y);
        }
        if dir == Vec3::NEG_Z {
            assert!(body.feet.z < -9.8, "stalled at {:?}", body.feet);
            assert_eq!(highest, 4.);
        }
    }
    assert!(body.feet.length() < 0.02, "ended at {:?}", body.feet);
}

#[test]
fn snap_a_stair_to_a_hillside_landing_then_continue_the_run() {
    let mut world = Buildings::default();
    let bank = |_: f32, z: f32| ((1. - z) * 0.5).clamp(0., 1.);
    let mut raised = plan(Shape::Foundation).next();
    raised.y = 1;
    world.place(raised, bank, AWAY, |_| false).unwrap();
    let hit = world.raycast(Vec3::Y * 0.96, Vec3::NEG_Z, 2.).unwrap();
    let stair = world.snap(&plan(Shape::Stair), hit.point, Some(hit), bank);
    assert_eq!(stair, plan(Shape::Stair));
    world.place(stair, bank, AWAY, |_| false).unwrap();
    assert_eq!(world.validate_terrain(bank), Ok(()));
    assert_eq!(world.validate_terrain(|_, _| 1.), Err(BuildError::Buried));

    let mut room = base();
    let mut side = plan(Shape::Window);
    side.rotate();
    add(&mut room, side);
    let stair = plan(Shape::Stair);
    add(&mut room, stair.clone());
    let tread = room.raycast(Vec3::Y * 2., Vec3::NEG_Y, 2.).unwrap();
    let next = room.snap(&stair, tread.point, Some(tread), flat);
    assert_eq!(next, stair.next());
    add(&mut room, next);
    let landing = room.snap(&plan(Shape::Floor), tread.point, Some(tread), flat);
    assert_eq!((landing.x, landing.y, landing.z), (0, 1, -1));
}

#[test]
fn labels_can_face_both_ways_but_only_one_numbered_plate_exists() {
    let mut world = base();
    add(&mut world, plan(Shape::Doorway));
    let mut p = plan(Shape::Sign);
    p.sign = Some(Sign::FirstPlate(1));
    let first = add(&mut world, p.clone());
    assert_eq!(p.bill(), &[(Supply::SteelPlate, 1)]);
    assert_eq!(world.rename(first, "plate"), Err(BuildError::NotLabel));
    assert_eq!(result(&world, p), Err(BuildError::FirstPlatePlaced));
    let hit = world.raycast(Vec3::Y * 1.6, Vec3::NEG_Z, 2.).unwrap();
    let other = world.snap(&plan(Shape::Sign), hit.point, Some(hit), flat);
    assert_eq!((other.z, other.turn), (-1, 2));
    let second = add(&mut world, other);
    world.rename(second, " hall 02-A ").unwrap();
    assert_eq!(
        world.get(second).unwrap().plan.sign,
        Some(Sign::Label("HALL 02-A".to_owned()))
    );
    for bad in ["", " ", "WORKSHOP☆", "x\ny", "1234567890123456789012345"] {
        assert_eq!(world.rename(second, bad), Err(BuildError::InvalidSign));
    }
    let removed = world.remove(first).unwrap();
    assert_eq!(removed.sign, Some(Sign::FirstPlate(1)));
    add(&mut world, removed);
}

#[test]
fn persistence_keeps_id_holes_fitted_piers_door_and_later_support() {
    let mut world = base();
    let floor = add(&mut world, plan(Shape::Floor).next());
    let mut next = plan(Shape::Foundation).next().next();
    let foundation = add(&mut world, next.clone());
    world.remove(1).unwrap();
    next.shape = Shape::Doorway;
    let door = add(&mut world, next.clone());
    world.toggle_door(door, AWAY).unwrap();
    next.shape = Shape::Sign;
    next.sign = Some(Sign::ExitStamp("2033-10-05".to_owned()));
    add(&mut world, next);
    let mut hills = plan(Shape::Foundation);
    hills.x = 2;
    hills.y = 2;
    add(&mut world, hills);
    let saved = ron::to_string(&world).unwrap();
    let mut loaded: Buildings = ron::from_str(&saved).unwrap();
    assert_eq!(saved, ron::to_string(&loaded).unwrap());
    assert_eq!(loaded.at(0, -2).count(), 3);
    assert_eq!(loaded.get(floor), world.get(floor));
    assert_eq!(loaded.get(foundation), world.get(foundation));
    assert!(loaded.get(door).unwrap().open);
    assert_eq!(loaded.validate_terrain(flat), Ok(()));
    assert_eq!(add(&mut loaded, plan(Shape::Foundation)), 7);
    for corrupt in [
        saved.replace("next_id:7", "next_id:1"),
        saved.replace("turn:0", "turn:4"),
        saved.replace("shape:Foundation", "shape:Floor"),
        saved.replace("2033-10-05", "not a stamp"),
    ] {
        assert_ne!(corrupt, saved);
        assert!(ron::from_str::<Buildings>(&corrupt).is_err());
    }
}

fn positions(mesh: &Mesh) -> &[[f32; 3]] {
    let Some(VertexAttributeValues::Float32x3(values)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION)
    else {
        panic!("positions")
    };
    values
}

#[test]
fn every_shape_has_finite_facets_and_neutral_preview_in_each_orientation() {
    for finish in [Finish::Timber, Finish::Metal] {
        for shape in Shape::ALL {
            for turn in 0..4 {
                let piece = Piece {
                    plan: Plan::new(shape, finish, 248, 12, -248, turn),
                    open: false,
                    piers: if shape == Shape::Foundation {
                        [1.5, 1.2, 0.7, 0.2]
                    } else {
                        [0.; 4]
                    },
                };
                let batch = MeshBatch::new([&piece]);
                let solid = &batch.solid;
                assert!(solid.count_vertices() >= 24);
                assert_eq!(batch.glass.is_some(), shape == Shape::Window);
                assert_eq!(batch.lettering.is_some(), shape == Shape::Sign);
                let Some(VertexAttributeValues::Float32x3(normals)) =
                    solid.attribute(Mesh::ATTRIBUTE_NORMAL)
                else {
                    panic!("normals")
                };
                assert!(normals.iter().all(|n| Vec3::from(*n).is_normalized()));
                let bounds = piece.footprint();
                assert!(
                    positions(solid).iter().all(|v| {
                        let p = Vec3::from(*v);
                        p.is_finite()
                            && p.cmpge(bounds.min - 0.12).all()
                            && p.cmple(bounds.max + 0.12).all()
                    }),
                    "{shape:?} exceeds collider"
                );
                let ghost = piece.ghost();
                assert_eq!(
                    ghost.count_vertices(),
                    solid.count_vertices() + batch.glass.as_ref().map_or(0, Mesh::count_vertices)
                );
                let Some(VertexAttributeValues::Float32x4(colors)) =
                    ghost.attribute(Mesh::ATTRIBUTE_COLOR)
                else {
                    panic!("colors")
                };
                assert!(colors.iter().all(|&c| c == [1.; 4]));
            }
        }
    }
}

#[test]
fn full_editable_alphabet_is_batched_fitted_and_antialiased() {
    let pieces: Vec<_> = [
        "ABCDEFGHIJKLMNOPQRSTUVWX",
        "YZ0123456789-./",
        "WWWWWWWWWWWWWWWWWWWWWWWW",
    ]
    .into_iter()
    .map(|label| {
        let mut p = plan(Shape::Sign);
        p.sign = Some(Sign::label(label).unwrap());
        Piece {
            plan: p,
            open: false,
            piers: [0.; 4],
        }
    })
    .collect();
    let (letters, atlas) = MeshBatch::new(&pieces).lettering.unwrap();
    assert!(
        positions(&letters)
            .iter()
            .all(|p| p[0].abs() <= 0.7 && p[2] < -1.18)
    );
    assert!(atlas.texture_descriptor.mip_level_count > 1);
    assert!(
        atlas
            .data
            .as_ref()
            .unwrap()
            .as_chunks::<4>()
            .0
            .iter()
            .any(|p| (1..255).contains(&p[3]))
    );
}

#[test]
fn an_open_shutter_keeps_the_site_clear_until_dismantled() {
    use crate::valley::{ResourceKind, Valley};

    let mut valley = Valley::new(0);
    let mut world = Buildings::default();
    // The mill terrace has a tree centred on the west edge of this bay.
    let bay = |shape| Plan::new(shape, Finish::Timber, -8, 0, -7, 3);
    let entry = bay(Shape::Doorway);
    let tree = *valley.nearest(ResourceKind::Wood, entry.anchor()).unwrap();
    assert_eq!(tree.position, entry.anchor());
    assert_eq!(valley.harvest(tree.id, tree.capacity, 0), tree.capacity);

    let slab = add(&mut world, bay(Shape::Foundation));
    // This second growth envelope clips the shutter but misses the slab.
    let outside = tree.position + entry.forward() * 0.80;
    assert!(!world.covers_growth(outside));
    let door = add(&mut world, entry);
    assert!(world.occupies_player(tree.position));
    assert_eq!(world.toggle_door(door, AWAY), Ok(true));
    assert!(!world.occupies_player(tree.position));
    assert!(world.covers_growth(outside));
    valley.regrow(600, |root| world.covers_growth(root));
    assert_eq!(valley.remaining(tree.id), 0);

    world.remove(door).unwrap();
    assert!(!world.covers_growth(outside));
    valley.regrow(601, |root| world.covers_growth(root));
    assert_eq!(valley.remaining(tree.id), 0);
    world.remove(slab).unwrap();
    valley.regrow(602, |root| world.covers_growth(root));
    assert_eq!(valley.remaining(tree.id), tree.capacity);
}
