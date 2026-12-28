//! Only installed for an interactive valley. Observe committed actions and
//! station counters without writing audio state into the player's save.
use super::{Field, saves::Report};
use crate::{Player, Session};
use bevy::{audio::Volume, prelude::*};
use solfall::sound::{Cue, MAX_SHOTS, Sounds};
use solfall_sim::{Id, StationKind};
use std::collections::HashMap;

pub fn install(app: &mut App) {
    // Retire old players before Bevy attaches sinks after transform propagation.
    app.add_systems(Startup, load).add_systems(
        PostUpdate,
        listen.before(bevy::transform::TransformSystem::TransformPropagate),
    );
}

#[derive(Resource)]
struct Output {
    clips: HashMap<Cue, Handle<AudioSource>>,
    sounds: Sounds,
    slots: [Option<Entity>; MAX_SHOTS],
    steam: Entity,
    fire: Entity,
    hit_index: usize,
    stride_index: usize,
}

fn load(mut commands: Commands, mut assets: ResMut<Assets<AudioSource>>) {
    let clips: HashMap<_, _> = Cue::ALL
        .into_iter()
        .map(|cue| {
            (
                cue,
                assets.add(AudioSource {
                    bytes: cue.wav().into(),
                }),
            )
        })
        .collect();
    let mut looping = |cue: Cue| {
        commands
            .spawn((
                AudioPlayer::new(clips[&cue].clone()),
                PlaybackSettings::LOOP.with_volume(Volume::Linear(0.)),
            ))
            .id()
    };
    let steam = looping(Cue::Steam);
    let fire = looping(Cue::Fire);
    commands.insert_resource(Output {
        clips,
        sounds: Sounds::new(true),
        slots: [None; MAX_SHOTS],
        steam,
        fire,
        hit_index: 0,
        stride_index: 0,
    });
}

impl Output {
    fn play(&mut self, commands: &mut Commands, cue: Cue, distance: f32) {
        if let Some(shot) = self.sounds.play_at(cue, distance) {
            // A missing output device leaves players pending. Bound that queue too.
            if let Some(old) = self.slots[shot.slot]
                && let Ok(mut player) = commands.get_entity(old)
            {
                player.try_despawn();
            }
            let speed = if matches!(cue, Cue::StepDirt | Cue::StepMetal) {
                const VARIANTS: [f32; 6] = [0.92, 1.01, 0.96, 0.89, 0.98, 0.94];
                self.stride_index = (self.stride_index + 1) % VARIANTS.len();
                VARIANTS[self.stride_index]
            } else if matches!(
                cue,
                Cue::Chop
                    | Cue::Grass
                    | Cue::HarvestWood
                    | Cue::HarvestStone
                    | Cue::Iron
                    | Cue::Copper
                    | Cue::Tin
                    | Cue::Coal
                    | Cue::Earth
            ) {
                const PITCH: [f32; 5] = [0.96, 1., 1.045, 0.98, 1.02];
                self.hit_index = (self.hit_index + 1) % PITCH.len();
                PITCH[self.hit_index]
            } else {
                1.
            };
            let entity = commands
                .spawn((
                    AudioPlayer::new(self.clips[&cue].clone()),
                    PlaybackSettings::DESPAWN
                        .with_speed(speed)
                        .with_volume(Volume::Linear(shot.gain)),
                ))
                .id();
            self.slots[shot.slot] = Some(entity);
        }
    }
}

#[derive(Default)]
struct Listener {
    restores: u64,
    feet: Option<Vec3>,
    stride: f32,
    pack: bool,
    tick: Option<u64>,
    produced: HashMap<Id, u64>,
    nearest_steam: Option<Vec3>,
    nearest_fire: Option<Vec3>,
}

impl Listener {
    fn walked(&mut self, feet: Vec3, grounded: bool) -> bool {
        let last = self.feet.replace(feet).unwrap_or(feet);
        let moved = feet.xz().distance(last.xz());
        if !grounded || moved > 2. {
            self.stride = 0.;
            return false;
        }
        self.stride += moved;
        if self.stride < 1.85 {
            return false;
        }
        self.stride %= 1.85;
        true
    }

    fn machines(&mut self, field: &Field, feet: Vec3) -> Option<(Cue, f32)> {
        let factory = &field.works.factory;
        if self.tick.replace(factory.ticks) == Some(factory.ticks) {
            return None;
        }
        let mut nearest = None;
        let mut best = 24.;
        self.nearest_steam = None;
        let mut steam = 24.;
        self.nearest_fire = None;
        let mut fire = 24.;
        self.produced
            .retain(|id, _| factory.stations.contains_key(id));
        for (&id, station) in &factory.stations {
            // A firing furnace sustains a bed of heat. Never play the
            // metal completion clunk when an ingot crosses its output.
            if matches!(
                station.kind,
                StationKind::Hearth | StationKind::FirebrickFurnace | StationKind::ElectricFurnace
            ) {
                if station.running
                    && let Some((pos, _)) = field.works.pose(id)
                {
                    let distance = feet.distance(pos);
                    if distance < fire {
                        fire = distance;
                        self.nearest_fire = Some(pos);
                    }
                }
                continue;
            }
            let finished = self
                .produced
                .insert(id, station.produced)
                .is_some_and(|old| old < station.produced);
            let active = station.running
                && matches!(
                    station.kind,
                    StationKind::Boiler | StationKind::Crusher | StationKind::Turbine
                );
            if !(active || finished) {
                continue;
            }
            let Some((pos, _)) = field.works.pose(id) else {
                continue;
            };
            let distance = feet.distance(pos);
            if active && distance < steam {
                steam = distance;
                self.nearest_steam = Some(pos);
            }
            if finished && distance < best {
                best = distance;
                let cue = if station.kind == StationKind::ResearchBench {
                    Cue::Research
                } else {
                    Cue::Production
                };
                nearest = Some((cue, distance));
            }
        }
        nearest
    }
}

fn listen(
    mut commands: Commands,
    mut output: ResMut<Output>,
    mut listener: Local<Listener>,
    mut sinks: Query<&mut AudioSink>,
    (session, player): (Res<Session>, Res<Player>),
    mut field: ResMut<Field>,
    report: Res<Report>,
) {
    if report.restores != listener.restores {
        *listener = Listener {
            restores: report.restores,
            ..default()
        };
    }
    let feet = player.motion.feet;
    output.sounds.mix = session.mix;
    if !session.paused && !session.background {
        if let Some(cue) = field.cue.take() {
            output.play(&mut commands, cue, 0.);
        }
        if listener.pack != session.pack {
            listener.pack = session.pack;
            output.play(&mut commands, Cue::Button, 0.);
        }
        if listener.walked(feet, player.motion.grounded) {
            let built = feet.y - crate::valley::height(feet.x, feet.z) > 0.09;
            output.play(
                &mut commands,
                if built { Cue::StepMetal } else { Cue::StepDirt },
                0.,
            );
        }
        if let Some((cue, distance)) = listener.machines(&field, feet) {
            output.play(&mut commands, cue, distance);
        }
    }
    for (entity, cue, nearest) in [
        (output.steam, Cue::Steam, listener.nearest_steam),
        (output.fire, Cue::Fire, listener.nearest_fire),
    ] {
        if let Ok(mut sink) = sinks.get_mut(entity) {
            let gain = nearest
                .filter(|_| !session.paused && !session.background)
                .map_or(0., |p| output.sounds.gain(cue, feet.distance(p)));
            sink.set_volume(Volume::Linear(gain));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expired_slot_replaces_a_still_pending_player_without_a_device() {
        let mut app = App::new();
        app.init_resource::<Assets<AudioSource>>()
            .add_systems(Startup, load)
            .add_systems(
                Update,
                |mut commands: Commands, mut output: ResMut<Output>| {
                    // Simulate a stall longer than every shot, without sleeping.
                    output.sounds = Sounds::new(true);
                    output.play(&mut commands, Cue::Button, 0.);
                },
            );
        app.update();
        let first = app.world().resource::<Output>().slots[0].unwrap();
        app.update();
        let world = app.world_mut();
        assert!(world.get_entity(first).is_err());
        assert_eq!(world.query::<&AudioPlayer>().iter(world).count(), 3);
    }

    #[test]
    fn the_first_gather_uses_the_profile_even_before_a_footstep() {
        // No AudioPlugin or output device. Check what would reach the source.
        let mut app = App::new();
        app.init_resource::<Assets<AudioSource>>()
            .init_resource::<Session>()
            .init_resource::<Player>()
            .init_resource::<Field>()
            .insert_resource(Report {
                machine_tour: false,
                slot: 1,
                layout: 0,
                busy: false,
                saved: 0,
                restores: 0,
                recovery: 0,
            })
            .add_systems(Startup, load)
            .add_systems(Update, listen);
        app.world_mut()
            .resource_mut::<Session>()
            .mix
            .gathering_volume = 0.;
        app.world_mut().resource_mut::<Field>().cue = Some(Cue::HarvestWood);
        app.update();
        assert!(
            app.world()
                .resource::<Output>()
                .slots
                .iter()
                .all(Option::is_none)
        );
        app.world_mut()
            .resource_mut::<Session>()
            .mix
            .gathering_volume = 0.25;
        app.world_mut().resource_mut::<Field>().cue = Some(Cue::HarvestWood);
        app.update();
        let shot = app.world().resource::<Output>().slots[0].unwrap();
        let playback = app.world().get::<PlaybackSettings>(shot).unwrap();
        assert!(matches!(playback.volume, Volume::Linear(g) if g == 0.125));
    }

    #[test]
    fn steps_use_ground_travel_and_skip_resets() {
        let mut listener = Listener::default();
        assert!(!listener.walked(Vec3::X, true));
        assert!(!listener.walked(Vec3::X * 2., true));
        assert!(listener.walked(Vec3::X * 3., true));
        assert!(!listener.walked(Vec3::X * 5., false));
        assert!(!listener.walked(Vec3::ZERO, true));
        assert!(!listener.walked(Vec3::ZERO, true));
    }

    #[test]
    fn failed_placement_never_plays_a_success_cue() {
        let mut field = Field::default();
        field.tell_as(Err("Too close".into()), Cue::Place);
        assert_eq!(field.cue, Some(Cue::Reject));
        field.tell_as(Ok("Built".into()), Cue::Place);
        assert_eq!(field.cue, Some(Cue::Place));
    }

    #[test]
    fn only_new_local_batches_chime_and_steam_follows_running_machines() {
        use crate::{install::Area, valley::Valley};
        use solfall_sim::Item;
        let mut field = Field::default();
        let mut valley = Valley::new(0);
        let machine = Vec3::new(-12., 0., -2.);
        let feet = machine + Vec3::Z * 3.;
        let area = Area {
            feet,
            ground: &|_| 0.,
            blocked: &|_| false,
        };
        for item in [Item::Stone, Item::Casing, Item::Gear, Item::Wood] {
            field.works.factory.inventory.add(item, 20);
        }
        field
            .works
            .place(
                &mut valley,
                area,
                StationKind::Workbench,
                machine + Vec3::X * 4.,
                2,
            )
            .unwrap();
        let id = field
            .works
            .place(&mut valley, area, StationKind::Crusher, machine, 2)
            .unwrap();
        let mut listener = Listener::default();
        for (i, (at, active, output)) in [
            (feet, true, 8),
            (feet, false, 10),
            (feet, false, 10),
            (feet + Vec3::Z * 30., true, 12),
        ]
        .into_iter()
        .enumerate()
        {
            let station = field.works.factory.stations.get_mut(&id).unwrap();
            station.running = active;
            station.produced = output;
            field.works.factory.ticks += 1;
            let cue = listener.machines(&field, at);
            assert_eq!(cue, (i == 1).then_some((Cue::Production, 3.)));
            assert_eq!(listener.nearest_steam, (i == 0).then_some(machine));
            assert_eq!(listener.machines(&field, at), None);
        }
    }

    #[test]
    fn a_furnace_burns_while_active_without_a_metal_completion_sound() {
        use crate::install::Area;
        let mut field = Field::default();
        let mut valley = crate::valley::Valley::new(0);
        let pos = Vec3::new(-4., 0., 0.);
        let area = Area {
            feet: Vec3::ZERO,
            ground: &|_| 0.,
            blocked: &|_| false,
        };
        field
            .works
            .factory
            .inventory
            .add(solfall_sim::Item::Stone, 8);
        let id = field
            .works
            .place(&mut valley, area, StationKind::Hearth, pos, 0)
            .unwrap();
        let mut l = Listener::default();
        for (running, n) in [(true, 0), (true, 1), (false, 2)] {
            let s = field.works.factory.stations.get_mut(&id).unwrap();
            s.running = running;
            s.produced = n;
            field.works.factory.ticks += 1;
            assert_eq!(l.machines(&field, Vec3::ZERO), None);
            assert_eq!(l.nearest_fire.is_some(), running);
            assert_eq!(l.nearest_steam, None);
        }
        assert!(l.machines(&field, Vec3::Z * 60.).is_none());
    }

    #[test]
    fn embedded_samples_decode_through_the_game_backend() {
        for cue in Cue::ALL {
            let source = AudioSource {
                bytes: cue.wav().into(),
            };
            assert_eq!(source.decoder().count(), (cue.wav().len() - 44) / 2);
        }
    }
}
