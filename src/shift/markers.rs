//! Retained status plates. The simulation owns production and transport.
//! This adapter reads its counters and buffers without formatting HUD text.
use super::{Field, guide::Guide, saves::Report};
use crate::{Session, plant::Plant};
use bevy::{prelude::*, render::view::VisibilitySystems, transform::TransformSystem};
use solfall::{
    console_view::ConsoleView,
    indicators::{Indicator, Plates},
};
use solfall_sim::{Factory, HZ, Id, LinkKind, StationKind, StationState};
use std::collections::{HashMap, HashSet};

const RANGE: f32 = 14.;

// Reuse the marker pass for compass clearance, including newly placed stations.
#[derive(Resource, Default)]
pub(super) struct VisiblePlates(pub Vec<Vec3>);

#[derive(SystemSet, Debug, Clone, Copy, Hash, Eq, PartialEq)]
pub(super) struct UpdatePlates;

pub(super) fn install(app: &mut App) {
    app.init_resource::<VisiblePlates>()
        .add_systems(Startup, setup)
        .add_systems(
            PostUpdate,
            refresh
                .in_set(UpdatePlates)
                .before(TransformSystem::TransformPropagate)
                .before(VisibilitySystems::CalculateBounds),
        );
}

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    commands.insert_resource(Plates::new(&mut meshes, &mut materials));
}

#[derive(Component)]
struct Badge {
    id: Id,
    face: Indicator,
}

#[derive(Default, Clone, Copy)]
struct Belt {
    moving: bool,
    jammed: bool,
}

#[derive(Default)]
struct Cache {
    belts: HashMap<Id, Belt>,
    seen: HashSet<Id>,
}

impl Cache {
    /// Station diagnosis covers the machine. Also flag a parcel already due
    /// or a full destination that prevents the first parcel leaving.
    fn sample(&mut self, f: &Factory) {
        self.belts.clear();
        for link in f.links.iter().filter(|link| link.kind == LinkKind::Belt) {
            let (Some(src), Some(dst)) = (f.stations.get(&link.from), f.stations.get(&link.to))
            else {
                continue;
            };
            let belt = self.belts.entry(link.from).or_default();
            belt.jammed |= link.cargo.front().is_some_and(|c| c.arrival <= f.ticks);
            // A splitter can switch branches and a junction can release its
            // staged item this tick. Only flag a due parcel in those cases.
            if src.kind != StationKind::Splitter && !src.output.is_empty() {
                belt.jammed |= dst.paused
                    || (!matches!(dst.kind, StationKind::Merger | StationKind::Splitter)
                        && src.output.iter().all(|(item, _)| dst.space(item) == 0));
            }
            // Keep one-tick transfer symbols visible until the next dispatch.
            belt.moving |= matches!(
                src.kind,
                StationKind::Crate | StationKind::Merger | StationKind::Splitter
            ) && link.transfers != 0
                && f.ticks.saturating_sub(link.last_tick) < 2 * u64::from(HZ);
        }
    }

    fn face(&self, f: &Factory, id: Id) -> Option<Indicator> {
        use StationState::*;
        let belt = self.belts.get(&id).copied().unwrap_or_default();
        Some(match f.station_state(id) {
            Removed => return None,
            Paused => Indicator::Paused,
            VentBlocked => Indicator::VentBlocked,
            _ if belt.jammed => Indicator::OutputFull,
            NeedsInput | Ready if belt.moving => Indicator::Running,
            Running => Indicator::Running,
            WaitingTurn => Indicator::WaitingTurn,
            NeedsInput => Indicator::NeedsInput,
            OutputFull => Indicator::OutputFull,
            NeedsService => Indicator::NeedsService,
            Warming => Indicator::Warming,
            Ready => Indicator::Ready,
        })
    }
}

fn pose(plant: &Plant, id: Id, camera: Option<&Transform>) -> Option<Transform> {
    let camera = camera?;
    let position = plant.marker(id)?;
    let delta = position - camera.translation;
    let d2 = delta.length_squared();
    if d2 > RANGE * RANGE || camera.forward().dot(delta) <= 0. {
        return None;
    }
    // Keep a nearby marker out of the way of the instrument face.
    Some(
        Transform::from_translation(position)
            .with_rotation(camera.rotation)
            .with_scale(Vec3::splat((d2.sqrt() / 6.).clamp(0.45, 1.))),
    )
}

#[derive(bevy::ecs::system::SystemParam)]
struct Screens<'w> {
    session: Res<'w, Session>,
    guide: Option<Res<'w, Guide>>,
    console: Option<Res<'w, ConsoleView>>,
    saves: Option<Res<'w, Report>>,
}

impl Screens<'_> {
    fn open(&self) -> bool {
        self.session.paused
            || self.session.pack
            || self.guide.as_ref().is_some_and(|g| g.open)
            || self.console.as_ref().is_some_and(|view| view.is_open())
            || self.saves.as_ref().is_some_and(|s| s.recovery != 0)
    }
}

fn refresh(
    mut commands: Commands,
    (field, plant, plates): (Res<Field>, Res<Plant>, Res<Plates>),
    screens: Screens,
    camera: Query<&Transform, (With<Camera3d>, Without<Badge>)>,
    mut badges: Query<(
        Entity,
        &mut Badge,
        &mut Mesh3d,
        &mut Transform,
        &mut Visibility,
    )>,
    mut cache: Local<Cache>,
    mut visible: ResMut<VisiblePlates>,
) {
    visible.0.clear();
    let f = &field.works.factory;
    let camera = camera
        .single()
        .ok()
        // The placement verdict must stay distinct from an installed machine
        // behind the ghost, especially when that machine is ready to work.
        .filter(|_| !screens.open() && !field.building());
    cache.seen.clear();
    if camera.is_some() {
        cache.sample(f);
    }
    for (entity, mut badge, mut mesh, mut transform, mut visibility) in &mut badges {
        if !f.stations.contains_key(&badge.id) {
            commands.entity(entity).try_despawn();
            continue;
        }
        cache.seen.insert(badge.id);
        let Some(next) = pose(&plant, badge.id, camera) else {
            visibility.set_if_neq(Visibility::Hidden);
            continue;
        };
        visible.0.push(next.translation);
        visibility.set_if_neq(Visibility::Inherited);
        transform.set_if_neq(next);
        if let Some(face) = cache.face(f, badge.id)
            && face != badge.face
        {
            *mesh = plates.mesh(face);
            badge.face = face;
        }
    }
    if camera.is_none() {
        return;
    }
    for &id in f.stations.keys() {
        if !cache.seen.contains(&id)
            && let Some(next) = pose(&plant, id, camera)
            && let Some(face) = cache.face(f, id)
        {
            visible.0.push(next.translation);
            commands
                .spawn(plates.marker(face, next.translation, next.rotation))
                .insert((Badge { id, face }, next));
        }
    }
}

#[cfg(test)]
mod marker_checks {
    use super::*;
    use Indicator::*;
    use StationKind::*;
    use bevy::pbr::NotShadowCaster;
    use solfall_sim::{BUFFER, CRATE_CAPACITY, Item, Study, Tile};

    fn stocked() -> Factory {
        let mut f = Factory::default();
        for &item in Item::ALL {
            f.inventory.add(item, 1000);
        }
        f.progress.studies.extend(Study::ALL);
        f.progress.electric_plates = 1;
        f
    }
    fn read(f: &Factory, id: Id) -> Indicator {
        let mut cache = Cache::default();
        cache.sample(f);
        cache.face(f, id).unwrap()
    }

    #[test]
    fn hearth_local_diagnostics_and_priority() {
        let mut f = stocked();
        let h = f.place(Hearth, Tile::default()).unwrap();
        assert_eq!(read(&f, h), NeedsInput);
        f.insert(h, Item::RawCopper, 1).unwrap();
        assert_eq!(read(&f, h), NeedsService);
        f.insert(h, Item::Coal, 1).unwrap();
        f.tick();
        assert_eq!(read(&f, h), Running);
        f.stations
            .get_mut(&h)
            .unwrap()
            .output
            .add(Item::Copper, BUFFER);
        assert_eq!(read(&f, h), OutputFull);
        f.stations.get_mut(&h).unwrap().blocked_vent = true;
        assert_eq!(read(&f, h), VentBlocked);
        f.set_paused(h, true).unwrap();
        assert_eq!(read(&f, h), Paused);
    }

    #[test]
    fn service_dependency_and_flow() {
        let mut f = stocked();
        f.place(Workbench, Tile::new(0, 0, 0)).unwrap();
        let b = f.place(Boiler, Tile::new(1, 0, 0)).unwrap();
        let c = f.place(Crusher, Tile::new(2, 0, 0)).unwrap();
        f.insert(c, Item::RawCopper, 1).unwrap();
        assert_eq!(read(&f, c), NeedsService);
        f.connect(b, c, LinkKind::Steam).unwrap();
        assert_eq!(read(&f, b), NeedsService);
        f.insert(b, Item::Water, 2).unwrap();
        f.insert(b, Item::Coal, 2).unwrap();
        f.tick();
        assert_eq!(read(&f, b), Warming);
        assert_eq!(read(&f, c), Warming);
        for _ in 0..120 * HZ {
            f.tick();
        }
        assert_eq!(read(&f, c), Running);
        f.set_paused(b, true).unwrap();
        f.tick();
        assert_eq!(read(&f, c), NeedsService);
    }

    #[test]
    fn a_boiler_with_less_than_one_tick_of_fuel_reports_service() {
        let mut f = stocked();
        f.place(Workbench, Tile::default()).unwrap();
        let boiler = f.place(Boiler, Tile::new(1, 0, 0)).unwrap();
        let crusher = f.place(Crusher, Tile::new(2, 0, 0)).unwrap();
        let hammer = f.place(ForgeHammer, Tile::new(1, 0, 1)).unwrap();
        f.connect(boiler, crusher, LinkKind::Steam).unwrap();
        f.connect(boiler, hammer, LinkKind::Steam).unwrap();
        f.insert(boiler, Item::Water, 2).unwrap();
        f.insert(boiler, Item::Coal, 1).unwrap();
        f.insert(crusher, Item::RawCopper, 16).unwrap();
        // After warm-up, 1,999 crusher ticks leave six quanta of fuel.
        // One hammer stroke consumes four. The second cannot start.
        for _ in 0..120 * HZ + 1999 {
            f.tick();
        }
        f.set_paused(crusher, true).unwrap();
        f.insert(hammer, Item::Steel, 1).unwrap();
        f.tick();
        assert!(f.stations[&hammer].running);
        f.tick();
        assert!(!f.stations[&hammer].running);
        assert!(f.stations[&boiler].fuel_coal() > 0.);
        assert_eq!(read(&f, boiler), NeedsService);
        assert_eq!(read(&f, hammer), NeedsService);
        f.insert(boiler, Item::Coal, 1).unwrap();
        f.tick();
        assert_eq!(read(&f, boiler), Running);
        assert_eq!(read(&f, hammer), Running);
    }

    #[test]
    fn due_parcel_conveys_backpressure_until_destination_accepts() {
        let mut f = stocked();
        let a = f.place(Crate, Tile::default()).unwrap();
        let b = f.place(Crate, Tile::new(2, 0, 0)).unwrap();
        f.connect(a, b, LinkKind::Belt).unwrap();
        f.insert(a, Item::Stone, 1).unwrap();
        for _ in 0..2 * HZ {
            f.tick();
        }
        assert_eq!(read(&f, a), Running);
        f.set_paused(b, true).unwrap();
        let arrival = f.links[0].cargo[0].arrival;
        while f.ticks < arrival {
            f.tick();
        }
        assert_eq!(read(&f, a), OutputFull);
        f.set_paused(b, false).unwrap();
        f.tick();
        assert_ne!(read(&f, a), OutputFull);
        for _ in 0..2 * HZ {
            f.tick();
        }
        assert_eq!(read(&f, a), NeedsInput);
    }

    #[test]
    fn full_destination_blocks_dispatch_before_first_parcel() {
        let mut f = stocked();
        let a = f.place(Crate, Tile::default()).unwrap();
        let b = f.place(Crate, Tile::new(2, 0, 0)).unwrap();
        f.connect(a, b, LinkKind::Belt).unwrap();
        f.insert(a, Item::Stone, 1).unwrap();
        f.insert(b, Item::Stone, CRATE_CAPACITY).unwrap();
        for _ in 0..2 * HZ {
            f.tick();
        }
        assert!(f.links[0].cargo.is_empty());
        assert_eq!(read(&f, a), OutputFull);
        f.collect(b).unwrap();
        assert_ne!(read(&f, a), OutputFull);
    }

    #[test]
    fn camera_and_inventory_toggle_reuse_marker_until_removed() {
        let mut field = Field::default();
        field.works.factory = stocked();
        let h = field.works.factory.place(Hearth, Tile::default()).unwrap();
        let mut plant = Plant::default();
        plant.sync(&field.works.factory);
        let mut app = App::new();
        app.init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<StandardMaterial>>()
            .init_resource::<Session>()
            .insert_resource(field)
            .insert_resource(plant);
        install(&mut app);
        let camera = app
            .world_mut()
            .spawn((Camera3d::default(), Transform::from_xyz(0., 1.6, 5.)))
            .id();
        app.update();
        let e = {
            let w = app.world_mut();
            let mut q = w.query::<(Entity, &Badge)>();
            q.single(w).unwrap().0
        };
        assert_eq!(app.world().get::<Badge>(e).unwrap().face, NeedsInput);
        assert_eq!(
            app.world().resource::<VisiblePlates>().0,
            [app.world().get::<Transform>(e).unwrap().translation]
        );
        assert!(app.world().get::<NotShadowCaster>(e).is_some());
        let initial = app.world().get::<Mesh3d>(e).unwrap().clone();
        app.world_mut().resource_mut::<Session>().paused = true;
        app.update();
        assert_eq!(app.world().get::<Visibility>(e), Some(&Visibility::Hidden));
        assert!(app.world().resource::<VisiblePlates>().0.is_empty());
        app.world_mut().resource_mut::<Session>().paused = false;
        app.world_mut().resource_mut::<Session>().pack = true;
        app.update();
        assert_eq!(app.world().get::<Visibility>(e), Some(&Visibility::Hidden));
        app.world_mut().resource_mut::<Session>().pack = false;
        let mut console = ConsoleView::default();
        console
            .open(&app.world().resource::<Field>().works.factory, h)
            .unwrap();
        app.insert_resource(console);
        app.update();
        assert_eq!(app.world().get::<Visibility>(e), Some(&Visibility::Hidden));
        assert!(app.world().resource::<VisiblePlates>().0.is_empty());
        app.world_mut().resource_mut::<ConsoleView>().close();
        let mut keys = ButtonInput::default();
        keys.press(KeyCode::KeyB);
        app.world_mut()
            .resource_scope(|world, mut field: Mut<Field>| {
                let mut plant = world.resource_mut::<Plant>();
                field.handle_workshop(
                    &keys,
                    &crate::Player::in_valley(),
                    &mut crate::valley::Valley::new(0),
                    &mut plant,
                    &crate::building::Buildings::default(),
                );
                assert!(field.building());
            });
        app.update();
        assert_eq!(app.world().get::<Visibility>(e), Some(&Visibility::Hidden));
        assert!(app.world_mut().resource_mut::<Field>().cancel_tool());
        app.update();
        assert_eq!(
            app.world().get::<Visibility>(e),
            Some(&Visibility::Inherited)
        );
        app.world_mut()
            .get_mut::<Transform>(camera)
            .unwrap()
            .translation
            .z = 16.;
        app.update();
        assert_eq!(app.world().get::<Visibility>(e), Some(&Visibility::Hidden));
        app.world_mut()
            .get_mut::<Transform>(camera)
            .unwrap()
            .translation
            .z = -3.;
        app.update();
        assert_eq!(app.world().get::<Visibility>(e), Some(&Visibility::Hidden));
        let yaw = Quat::from_rotation_y(0.15);
        *app.world_mut().get_mut::<Transform>(camera).unwrap() =
            Transform::from_xyz(0., 1.6, 4.).with_rotation(yaw);
        app.world_mut()
            .resource_mut::<Field>()
            .works
            .factory
            .set_paused(h, true)
            .unwrap();
        app.update();
        assert_eq!(
            app.world().get::<Visibility>(e),
            Some(&Visibility::Inherited)
        );
        assert_eq!(app.world().get::<Transform>(e).unwrap().rotation, yaw);
        assert_eq!(app.world().resource::<VisiblePlates>().0.len(), 1);
        assert_eq!(app.world().get::<Badge>(e).unwrap().face, Paused);
        assert_ne!(&initial, app.world().get::<Mesh3d>(e).unwrap());
        app.world_mut()
            .resource_mut::<Field>()
            .works
            .factory
            .dismantle(h)
            .unwrap();
        app.update();
        assert!(app.world().get::<Badge>(e).is_none());
        assert!(app.world().resource::<VisiblePlates>().0.is_empty());
    }
}
