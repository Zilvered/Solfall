//! An exploration heading above the optional destination and steering instructions.
use super::*;
use crate::{
    hud::Fonts,
    shift::{Method, markers},
};
use bevy::{
    image::ImageSampler,
    render::{
        render_asset::RenderAssetUsages,
        render_resource::{Extent3d, TextureDimension, TextureFormat},
    },
    ui::{
        UiSystem,
        Val::{Percent, Px},
    },
};
use std::fmt::Write;

pub(super) fn install(app: &mut App) {
    app.add_systems(PostStartup, setup).add_systems(
        PostUpdate,
        refresh
            .after_ignore_deferred(markers::UpdatePlates)
            .before(UiSystem::Prepare),
    );
}

#[derive(Component)]
struct Compass;

#[derive(Component)]
struct Guidance;

#[derive(Component)]
enum Line {
    Heading(usize),
    Destination,
    Instruction,
}

#[derive(Clone, Copy)]
enum Face {
    Arrow,
    Located,
    Missing,
}

#[derive(Component)]
struct Dial([Handle<Image>; 3]);

// A smooth brass pointer, a bullseye on acquisition and an empty dial on loss.
// The textures are shared for the whole session. Only the pointer rotates.
fn dial(face: Face) -> Image {
    const SIDE: u32 = 96;
    let mut rgba = Vec::with_capacity((SIDE * SIDE * 4) as usize);
    for y in 0..SIDE {
        for x in 0..SIDE {
            let p =
                (Vec2::new(x as f32, y as f32) + Vec2::splat(0.5)) * (2. / SIDE as f32) - Vec2::ONE;
            let r = p.length();
            let rim = (r - 0.88).abs() - 0.04;
            let mark = match face {
                Face::Arrow => {
                    ((2.4 * p.x.abs() - p.y - 0.67) / 2.6).max(p.y - 0.13 - 0.7 * p.x.abs())
                }
                Face::Located => ((r - 0.47).abs() - 0.055).min(r - 0.17),
                Face::Missing => (p.x.abs() - 0.43).max(p.y.abs() - 0.08),
            };
            let rgb = if rim < mark {
                [142, 177, 176]
            } else {
                [248, 185, 105]
            };
            let coverage = (0.5 - 16. * rim.min(mark)).clamp(0., 1.);
            rgba.extend_from_slice(&rgb);
            rgba.push((255. * coverage).round() as u8);
        }
    }
    let mut image = Image::new(
        Extent3d {
            width: SIDE,
            height: SIDE,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        rgba,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    );
    image.sampler = ImageSampler::linear();
    image
}

fn setup(mut commands: Commands, fonts: Res<Fonts>, mut images: Option<ResMut<Assets<Image>>>) {
    let faces = [Face::Arrow, Face::Located, Face::Missing].map(|face| {
        images
            .as_mut()
            .map_or_else(Handle::default, |assets| assets.add(dial(face)))
    });
    let strip = Node {
        width: Percent(100.),
        max_width: Px(MAX_WIDTH),
        align_items: AlignItems::Center,
        justify_content: JustifyContent::Center,
        ..default()
    };
    commands
        .spawn((
            Compass,
            Node {
                display: Display::None,
                position_type: PositionType::Absolute,
                left: Percent((100. - WIDTH) * 0.5),
                top: Px(TOP),
                width: Percent(WIDTH),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: Px(GAP),
                ..default()
            },
        ))
        .with_children(|root| {
            root.spawn((
                Node {
                    height: Px(HEADING),
                    ..strip.clone()
                },
                BackgroundColor(Color::srgba_u8(14, 26, 30, 208)),
                BorderRadius::all(Px(6.)),
            ))
            .with_children(|row| {
                for i in 0..3 {
                    if i != 0 {
                        row.spawn((
                            Node {
                                width: Percent(22.),
                                height: Px(13.),
                                border: UiRect::bottom(Px(2.)),
                                align_items: AlignItems::End,
                                justify_content: JustifyContent::SpaceEvenly,
                                ..default()
                            },
                            BorderColor(MUTED),
                        ))
                        .with_children(|scale| {
                            for j in 0..5 {
                                scale.spawn((
                                    Node {
                                        width: Px(2.),
                                        height: Px(if j == 2 { 11. } else { 6. }),
                                        ..default()
                                    },
                                    BackgroundColor(MUTED),
                                ));
                            }
                        });
                    }
                    row.spawn(Node {
                        width: Percent(if i == 1 { 28. } else { 14. }),
                        justify_content: JustifyContent::Center,
                        ..default()
                    })
                    .with_child((
                        Line::Heading(i),
                        fonts.label("", 21., true, if i == 1 { AMBER } else { CREAM }),
                    ));
                }
            });
            root.spawn((
                Guidance,
                Node {
                    display: Display::None,
                    height: Px(TRACK),
                    column_gap: Px(10.),
                    ..strip
                },
                BackgroundColor(Color::srgba_u8(14, 26, 30, 235)),
                BorderRadius::all(Px(6.)),
            ))
            .with_children(|row| {
                row.spawn((
                    Dial(faces),
                    ImageNode::default(),
                    Node {
                        width: Px(46.),
                        height: Px(46.),
                        flex_shrink: 0.,
                        ..default()
                    },
                ));
                row.spawn(Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: Px(2.),
                    ..default()
                })
                .with_child((Line::Destination, fonts.label("", 22., true, CREAM)))
                .with_child((Line::Instruction, fonts.label("", 19., true, AMBER)));
            });
        });
}

// North is -Z. In-game yaw turns left, compass headings increase to the right.
fn heading(yaw: f32) -> ([&'static str; 3], u32) {
    let degrees = (-yaw.to_degrees()).rem_euclid(360.);
    let center = ((degrees + 22.5) / 45.) as usize;
    let points = ["N", "NE", "E", "SE", "S", "SW", "W", "NW"];
    let labels = [center + 7, center, center + 1].map(|i| points[i % 8]);
    (labels, degrees.round() as u32 % 360)
}

fn action(target: Target, field: &Field, valley: &Valley) -> &'static str {
    match target {
        Target::Station(_) => "[RMB] Station panel",
        Target::Resource(id) => match valley
            .node(id)
            .filter(|_| valley.remaining(id) > 0)
            .map(|node| field.method(node))
        {
            Some(Method::Gather) => "[LMB] Gather",
            Some(Method::Chip) => "[LMB] Chip by hand",
            Some(Method::Mine) => "[LMB] Mine",
            Some(Method::Needs("axe")) => "[E] Equip an axe",
            Some(Method::Needs("shovel")) => "[E] Equip a shovel",
            Some(Method::Needs(_)) => "[E] Equip a pick",
            None => "Target unavailable",
        },
        Target::River if field.pail_space().is_ok() => "[LMB] Fill pail",
        Target::River | Target::Air => "On target",
    }
}

fn steer(out: &mut String, fix: &Fix, pitch: f32) {
    let turn = fix.turn.abs();
    let vertical = fix.pitch - pitch;
    if turn >= 165. {
        out.push_str("Turn around");
    } else if turn > 5. {
        let side = if fix.turn > 0. { "right" } else { "left" };
        write!(out, "Turn {side}  {turn:.0}°").unwrap();
    } else if fix.meters > crate::shift::REACH {
        out.push_str("Straight ahead");
    } else if vertical.abs() > 5. {
        out.push_str(if vertical > 0. {
            "Look up"
        } else {
            "Look down"
        });
    } else {
        out.push_str("Aim at the target");
    }
}

const AMBER: Color = Color::srgb_u8(248, 185, 105);
const CREAM: Color = Color::srgb_u8(244, 242, 230);
const MUTED: Color = Color::srgb_u8(161, 186, 183);
const WIDTH: f32 = 40.;
const MAX_WIDTH: f32 = 560.;
const TOP: f32 = 12.;
const HEADING: f32 = 34.;
const GAP: f32 = 2.;
const TRACK: f32 = 72.;

// Keep both positions above the 23% toast line. Nearby station plates take
// priority over navigation when neither centered position is free.
fn safe_top(
    view: Vec2,
    scale: f32,
    fov: f32,
    tracked: bool,
    anchors: impl Iterator<Item = Vec3>,
) -> Option<f32> {
    let width = (view.x * WIDTH / 100.).min(MAX_WIDTH * scale);
    let left = (view.x - width) * 0.5;
    let height = (HEADING + if tracked { GAP + TRACK } else { 0. }) * scale;
    let first = TOP * scale;
    let second = (first + height + 6. * scale)
        .min(0.216 * view.y - height)
        .max(first);
    let rows = [first, second].map(|y| Rect::new(left, y, left + width, y + height));
    let mut free = [true; 2];
    let focal = 0.5 * view.y / (0.5 * fov.to_radians()).tan();
    for p in anchors {
        // Camera-space bottom centre, using the plate range and distance scale
        // from shift::markers::pose. Round the enamel bounds out for clearance.
        let d2 = p.length_squared();
        if p.z >= -0.01 || d2 > 14. * 14. {
            continue;
        }
        let px = focal / -p.z;
        let base = view * 0.5 + Vec2::new(p.x, -p.y) * px;
        let k = px * (d2.sqrt() / 6.).clamp(0.45, 1.);
        let plate = Rect::new(
            base.x - 0.31 * k,
            base.y - 0.48 * k,
            base.x + 0.31 * k,
            base.y,
        );
        for i in 0..2 {
            free[i] &= rows[i].intersect(plate).is_empty();
        }
        if free == [false; 2] {
            return None;
        }
    }
    Some(if free[0] { TOP } else { second / scale })
}

#[derive(bevy::ecs::system::SystemParam)]
struct View<'w, 's> {
    window: Query<'w, 's, &'static Window>,
    session: Res<'w, Session>,
    scale: Option<Res<'w, UiScale>>,
    plates: Option<Res<'w, markers::VisiblePlates>>,
}

impl View<'_, '_> {
    fn top(&self, player: &Player, scale: f32, tracked: bool) -> Option<f32> {
        let (Ok(window), Some(plates)) = (self.window.single(), self.plates.as_deref()) else {
            return Some(TOP);
        };
        let eye = crate::shift::ray(player).0;
        let local = Quat::from_rotation_x(-player.pitch) * Quat::from_rotation_y(-player.yaw);
        let anchors = plates.0.iter().map(|&p| local * (p - eye));
        safe_top(
            Vec2::new(window.width(), window.height()),
            scale,
            self.session.fov,
            tracked,
            anchors,
        )
    }
}

fn refresh(
    (guide, player, field, valley): (Res<Guide>, Res<Player>, Res<Field>, Res<Valley>),
    view: View,
    mut root: Single<&mut Node, With<Compass>>,
    mut card: Single<&mut Node, (With<Guidance>, Without<Compass>)>,
    pointer: Single<(&Dial, &mut ImageNode, &mut Transform)>,
    mut lines: Query<(&Line, &mut Text, &mut TextFont)>,
    mut scratch: Local<String>,
) {
    let scale = view.scale.as_ref().map_or(1., |s| s.0.max(0.01));
    let Some(top) = (guide.show_heading && !view.session.debug)
        .then(|| view.top(&player, scale, guide.show_compass))
        .flatten()
    else {
        if root.display != Display::None {
            root.display = Display::None;
        }
        return;
    };
    if root.display != Display::Flex {
        root.display = Display::Flex;
    }
    if root.top != Px(top) {
        root.top = Px(top);
    }
    let display = if guide.show_compass {
        Display::Flex
    } else {
        Display::None
    };
    if card.display != display {
        card.display = display;
    }
    let (face, turn) = match &guide.route {
        None => (Face::Missing, 0.),
        Some(_) if guide.aimed => (Face::Located, 0.),
        Some(fix) => (Face::Arrow, fix.turn),
    };
    let (dial, mut image, mut pose) = pointer.into_inner();
    let handle = &dial.0[face as usize];
    if image.image != *handle {
        image.image = handle.clone();
    }
    let rotation = Quat::from_rotation_z(turn.to_radians());
    if pose.rotation != rotation {
        pose.rotation = rotation;
    }

    let (labels, degrees) = heading(player.yaw);
    for (line, mut text, mut font) in &mut lines {
        scratch.clear();
        let size = match line {
            Line::Heading(i) => {
                scratch.push_str(labels[*i]);
                if *i == 1 {
                    write!(scratch, "  {degrees:03}°").unwrap();
                }
                21_f32.max(13. / scale)
            }
            _ if !guide.show_compass => continue,
            Line::Destination => {
                if let Some(fix) = &guide.route {
                    write!(scratch, "{} · {:.1} m", fix.name, fix.meters).unwrap();
                } else {
                    scratch.push_str("Target unavailable");
                }
                // At 800x500 the 286 px beside the dial fits 34 bytes of our Lato labels.
                let minimum = if scratch.len() > 34 { 14. } else { 16. };
                22_f32.max(minimum / scale)
            }
            Line::Instruction => {
                if let Some(fix) = &guide.route {
                    if guide.aimed {
                        scratch.push_str(action(fix.target, &field, &valley));
                    } else {
                        write!(scratch, "{}    ·    ", fix.bearing).unwrap();
                        steer(&mut scratch, fix, player.pitch.to_degrees());
                    }
                } else {
                    scratch.push_str("[J] Choose another target");
                }
                19_f32.max(14. / scale)
            }
        };
        if text.0 != *scratch {
            text.0.clone_from(&scratch);
        }
        if font.font_size != size {
            font.font_size = size;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fix() -> Fix {
        Fix {
            name: "Hearth #7".into(),
            position: Vec3::X * 4.26,
            meters: 4.26,
            turn: 90.,
            bearing: "E",
            pitch: -15.,
            target: Target::Station(7),
        }
    }

    #[test]
    fn close_station_symbols_have_priority_over_both_compass_rows() {
        let view = Vec2::new(800., 500.);
        let dock = |points: &[Vec3]| safe_top(view, 0.6, 90., true, points.iter().copied());
        let upper = Vec3::new(0., 5.4, -6.);
        let lower = Vec3::new(0., 3.4, -6.);
        let normal = dock(&[]).unwrap();
        let left = Vec3::new(-7.2, 5.4, -6.);
        assert_eq!(dock(&[upper * 2., -upper, lower, left]), Some(normal));
        let shifted = dock(&[upper]).unwrap();
        assert!(shifted > normal && (shifted + HEADING + GAP + TRACK) * 0.6 < 0.23 * view.y);
        assert_eq!(dock(&[upper, lower]), None);
    }

    #[test]
    fn heading_wraps_at_north_and_turns_clockwise() {
        assert_eq!(heading(0.), (["NW", "N", "NE"], 0));
        assert_eq!(heading(45_f32.to_radians()), (["W", "NW", "N"], 315));
        assert_eq!(heading(-90_f32.to_radians()), (["NE", "E", "SE"], 90));
        assert_eq!(heading(0.1_f32.to_radians()).1, 0);
    }

    #[test]
    fn turn_before_vertical_guidance_and_only_look_down_nearby() {
        for (turn, meters, pitch, expected) in [
            (175., 2., 0., "Turn around"),
            (-35., 2., 0., "Turn left  35°"),
            (90., 2., 0., "Turn right  90°"),
            (2., 12., 0., "Straight ahead"),
            (2., 2., 1., "Look down"),
            (2., 2., -40., "Look up"),
            (2., 2., -15., "Aim at the target"),
        ] {
            let mut text = String::new();
            steer(
                &mut text,
                &Fix {
                    turn,
                    meters,
                    ..fix()
                },
                pitch,
            );
            assert_eq!(text, expected);
        }
    }

    #[test]
    fn action_tracks_actual_pick_and_pail_space() {
        use crate::valley::{ResourceKind, SPAWN};
        let valley = Valley::new(0);
        let ore = Target::Resource(valley.nearest(ResourceKind::Copper, SPAWN).unwrap().id);
        let mut field = Field::default();
        assert_eq!(action(ore, &field, &valley), "[E] Equip a pick");
        field.works.factory.inventory.add(Item::Pick, 1);
        field.pack.layout.reconcile(&field.works.factory.inventory);
        assert_eq!(action(ore, &field, &valley), "[E] Equip a pick");
        field.pack.layout.equip(Item::Pick);
        assert_eq!(action(ore, &field, &valley), "[LMB] Mine");
        assert_eq!(action(Target::River, &field, &valley), "On target");
        field.works.factory.inventory.add(Item::Pail, 1);
        assert_eq!(action(Target::River, &field, &valley), "[LMB] Fill pail");
        field.works.factory.inventory.add(Item::Water, 4);
        assert_eq!(action(Target::River, &field, &valley), "On target");
    }

    fn visible<T: Component>(world: &mut World) -> bool {
        world
            .query_filtered::<&Node, With<T>>()
            .single(world)
            .unwrap()
            .display
            == Display::Flex
    }

    fn check(world: &mut World, expected: [&str; 2], face: Face, direction: Vec3) {
        assert!(visible::<Compass>(world) && visible::<Guidance>(world));
        let scale = world.resource::<UiScale>().0;
        let mut labels = world.query::<(&Line, &Text, &TextFont)>();
        assert_eq!(labels.iter(world).count(), 5);
        for (line, text, font) in labels.iter(world) {
            let (i, min) = match line {
                Line::Heading(_) => continue,
                Line::Destination => (0, 15.99),
                Line::Instruction => (1, 13.99),
            };
            assert_eq!(text.0, expected[i]);
            assert!(font.font_size * scale >= min);
        }
        let mut icons = world.query::<(&Dial, &ImageNode, &Transform)>();
        let (dial, icon, pose) = icons.single(world).unwrap();
        assert_eq!(icon.image, dial.0[face as usize]);
        assert!((pose.rotation * Vec3::NEG_Y).distance(direction) < 0.001);
    }

    #[test]
    fn small_window_keeps_heading_while_untracked_and_hides_both_for_debug() {
        let mut app = App::new();
        app.init_resource::<Fonts>()
            .init_resource::<Assets<Image>>()
            .init_resource::<Guide>()
            .init_resource::<Player>()
            .init_resource::<Session>()
            .init_resource::<Field>()
            .insert_resource(Valley::new(0))
            .insert_resource(UiScale(0.6));
        install(&mut app);
        app.update();
        assert!(!visible::<Compass>(app.world_mut()));

        app.world_mut().resource_mut::<Guide>().show_heading = true;
        app.update();
        assert!(visible::<Compass>(app.world_mut()));
        let world = app.world_mut();
        assert!(!visible::<Guidance>(world));
        assert!(
            world
                .query::<(&Line, &Text)>()
                .iter(world)
                .any(|(l, t)| matches!(l, Line::Heading(1)) && t.0 == "E  090°")
        );

        app.insert_resource(Guide {
            show_heading: true,
            show_compass: true,
            route: Some(fix()),
            ..default()
        });
        app.update();
        let title = "Hearth #7 · 4.3 m";
        check(
            app.world_mut(),
            [title, "E    ·    Turn right  90°"],
            Face::Arrow,
            Vec3::X,
        );
        app.world_mut().resource_mut::<Guide>().aimed = true;
        app.update();
        check(
            app.world_mut(),
            [title, "[RMB] Station panel"],
            Face::Located,
            Vec3::NEG_Y,
        );
        app.world_mut().resource_mut::<Guide>().route = Some(Fix {
            name: "Firebrick furnace #4294967295".into(),
            meters: 1414.2,
            ..fix()
        });
        app.update();
        let world = app.world_mut();
        assert!(world.query::<(&Line, &Text, &TextFont)>().iter(world).any(
            |(line, title, font)| {
                matches!(line, Line::Destination)
                    && title.0 == "Firebrick furnace #4294967295 · 1414.2 m"
                    && (font.font_size * 0.6 - 14.).abs() < 0.01
            }
        ));
        app.world_mut().resource_mut::<Guide>().route = None;
        app.update();
        check(
            app.world_mut(),
            ["Target unavailable", "[J] Choose another target"],
            Face::Missing,
            Vec3::NEG_Y,
        );
        app.world_mut().resource_mut::<Session>().debug = true;
        app.update();
        assert!(!visible::<Compass>(app.world_mut()));
        assert_eq!(app.world().resource::<Assets<Image>>().len(), 3);
    }
}
