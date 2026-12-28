//! Workshop instruments. Geometry is in 1600 x 1000 reference pixels.
use crate::{FONT_BOLD, FONT_REGULAR, Session, VERSION};
use Val::{Percent, Px};
use bevy::{
    app::AppExit,
    ecs::hierarchy::ChildSpawnerCommands,
    prelude::*,
    render::{
        render_asset::RenderAssetUsages,
        render_resource::{Extent3d, TextureDimension, TextureFormat},
    },
};
use solfall::preferences::{Action as Binding, Movement, key_label};

pub(crate) const fn rgb(hex: u32) -> Color {
    Color::srgb_u8((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}
pub(crate) const GOLD: Color = rgb(0xedb367);
pub(crate) const IVORY: Color = rgb(0xf4f1e8);
pub(crate) const INK: Color = rgb(0x192328);
pub(crate) const PALE: Color = rgb(0xafc9c9);
pub(crate) const STEEL: Color = rgb(0x28383c);
pub(crate) const SLATE: Color = rgb(0x324247);

#[derive(Component)]
pub enum Layer {
    Aim,
    Menu,
    Debug,
}

#[derive(Component, Copy, Clone)]
pub enum Readout {
    Fov,
    Sensitivity,
    Directions,
    Sprint,
    Jump,
    Footsteps,
    Tutorial,
    FocusPause,
    Telemetry,
}

#[derive(Component, Copy, Clone)]
pub enum Action {
    Play,
    Restart,
    Quit,
    Controls,
    Audio,
    Tutorial,
    FocusPause,
    Fov(f32),
    Sensitivity(f32),
}

/// Shared by the pause menu and gameplay panels built after Startup.
#[derive(Resource, Default)]
pub(crate) struct Fonts {
    regular: Handle<Font>,
    bold: Handle<Font>,
}

impl Fonts {
    fn load(assets: Option<ResMut<Assets<Font>>>) -> Self {
        // Input tests intentionally build an ECS world without the renderer.
        let Some(mut assets) = assets else {
            return Self::default();
        };
        let mut load = |bytes: &[u8]| {
            assets.add(Font::try_from_bytes(bytes.to_vec()).expect("Invalid embedded UI font"))
        };
        Self {
            regular: load(FONT_REGULAR),
            bold: load(FONT_BOLD),
        }
    }

    pub(crate) fn label(
        &self,
        value: &str,
        size: f32,
        bold: bool,
        color: Color,
    ) -> impl Bundle + use<> {
        (
            Text::new(value),
            TextFont {
                font: if bold {
                    self.bold.clone()
                } else {
                    self.regular.clone()
                },
                font_size: size,
                ..default()
            },
            TextColor(color),
        )
    }

    // Spread short, all-capital headings across the specified design width.
    fn heading(
        &self,
        parent: &mut ChildSpawnerCommands,
        name: &str,
        node: Node,
        size: f32,
        color: Color,
    ) {
        parent
            .spawn(Node {
                justify_content: JustifyContent::SpaceBetween,
                ..node
            })
            .with_children(|row| {
                for letter in name.chars() {
                    row.spawn(self.label(&letter.to_string(), size, true, color));
                }
            });
    }
}

pub(crate) fn at(x: f32, y: f32, w: f32, h: f32) -> Node {
    Node {
        position_type: PositionType::Absolute,
        left: Px(x),
        top: Px(y),
        width: Px(w),
        height: Px(h),
        align_items: AlignItems::Center,
        ..default()
    }
}

pub(crate) fn centered(x: f32, y: f32, w: f32, h: f32) -> Node {
    Node {
        justify_content: JustifyContent::Center,
        ..at(x, y, w, h)
    }
}

// A few tiny startup textures keep the icon edges smooth without a custom shader.
pub(crate) fn texture(
    images: &mut Option<ResMut<Assets<Image>>>,
    width: u32,
    height: u32,
    pixel: impl Fn(f32, f32) -> [u8; 4],
) -> ImageNode {
    let Some(images) = images else {
        return ImageNode::default();
    };
    let mut rgba = Vec::with_capacity((width * height * 4) as usize);
    for y in 0..height {
        for x in 0..width {
            rgba.extend(pixel(
                (x as f32 + 0.5) / width as f32,
                (y as f32 + 0.5) / height as f32,
            ));
        }
    }
    let image = Image::new(
        Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        rgba,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    ImageNode::new(images.add(image)).with_mode(NodeImageMode::Stretch)
}

#[derive(Copy, Clone)]
enum Icon {
    Sun,
    Play,
    Reset,
    Exit,
}

impl Icon {
    // Distance to the edge in local artwork units. Negative is inside the ink.
    fn distance(self, u: f32, v: f32) -> f32 {
        let p = Vec2::new(u, v) * 20.;
        let segment = |x0, y0, x1, y1| {
            let a = Vec2::new(x0, y0);
            let d = Vec2::new(x1, y1) - a;
            let t = ((p - a).dot(d) / d.length_squared()).clamp(0., 1.);
            (p - a - d * t).length() - 0.86
        };
        match self {
            Icon::Sun => {
                let x = (42. * u - 21.).abs();
                let y = 42. * v;
                let arc = (x.hypot(y - 23.) - 19.).max(y - 23.);
                let bar = |w: f32, h: f32| (x - w).max((y - h).abs() - 1.25);
                (arc.min(bar(18., 27.)).min(bar(12., 32.)).min(bar(6., 37.))) / 2.1
            }
            Icon::Play => (4. - p.x).max(((p.x - 17.) * 8. + (p.y - 10.).abs() * 13.) / 15.26),
            Icon::Reset => {
                let q = p - Vec2::splat(10.);
                let arc = (q.length() - 7.).abs() - 0.86;
                let cut = (q.y + 1.).min(4. - q.y).min(-q.x);
                arc.max(cut)
                    .min(segment(2.5, 3., 2.5, 9.))
                    .min(segment(2.5, 9., 8.5, 9.))
            }
            Icon::Exit => segment(10., 2., 3., 2.)
                .min(segment(3., 2., 3., 18.))
                .min(segment(3., 18., 10., 18.))
                .min(segment(7., 10., 18., 10.))
                .min(segment(13., 5., 18., 10.))
                .min(segment(13., 15., 18., 10.)),
        }
    }

    fn image(self, images: &mut Option<ResMut<Assets<Image>>>, color: Color) -> ImageNode {
        let sharpness = if matches!(self, Self::Sun) { 2.3 } else { 1.2 };
        texture(images, 96, 96, |u, v| {
            let coverage = (0.5 - self.distance(u, v) * sharpness).clamp(0., 1.);
            [255, 255, 255, (coverage * 255.) as u8]
        })
        .with_color(color)
    }
}

impl Action {
    fn color(self, interaction: Interaction) -> Color {
        match (self, interaction) {
            (Self::Play, Interaction::None) => GOLD,
            (Self::Play, Interaction::Hovered) => rgb(0xffc880),
            (Self::Play, Interaction::Pressed) => rgb(0xe29c4b),
            (_, Interaction::Hovered) => rgb(0x465c61),
            (_, Interaction::Pressed) => rgb(0x203034),
            (Self::Fov(_) | Self::Sensitivity(_), _) => SLATE,
            _ => STEEL,
        }
    }

    fn button(self, node: Node) -> impl Bundle {
        (
            Button,
            self,
            node,
            BorderRadius::all(Px(4.)),
            BackgroundColor(self.color(Interaction::None)),
        )
    }
}

fn menu(
    panel: &mut ChildSpawnerCommands,
    f: &Fonts,
    images: &mut Option<ResMut<Assets<Image>>>,
    site: &'static str,
    can_save: bool,
) {
    panel.spawn((at(0., 0., 584., 3.), BackgroundColor(rgb(0xecac5b))));
    panel.spawn((
        at(38., 45., 53., 53.),
        Icon::Sun.image(images, rgb(0xf6b966)),
    ));
    let name = crate::brand::NAME.to_uppercase();
    f.heading(
        panel,
        &name,
        at(108., 45., 327., 53.),
        crate::brand::size(&name, 327., 39.),
        IVORY,
    );
    for x in [453., 461.] {
        panel.spawn((at(x, 63., 4., 16.), BackgroundColor(rgb(0xf5bf7c))));
    }
    f.heading(
        panel,
        "PAUSED",
        at(476., 58., 69., 26.),
        15.5,
        rgb(0xf5bf7c),
    );
    let place = rgb(0xb8c5c4);
    panel.spawn(at(38., 112., 508., 30.)).with_children(|bar| {
        bar.spawn(f.label(site, 18.5, false, place));
        bar.spawn((
            Node {
                margin: UiRect::horizontal(Px(16.)),
                ..default()
            },
            f.label("/", 18., false, rgb(0x84979a)),
        ));
        bar.spawn(f.label(&format!("Prototype {VERSION}"), 18.5, false, place));
    });
    panel
        .spawn(Action::Play.button(at(38., 171., 508., 71.)))
        .with_children(|button| {
            button.spawn((at(23., 23., 24., 24.), Icon::Play.image(images, INK)));
            button
                .spawn(at(62., 0., 300., 71.))
                .with_child(f.label("Resume", 25., true, INK));
            button
                .spawn(centered(456., 0., 34., 71.))
                .with_child(f.label("Esc", 17.5, true, rgb(0x463a28)));
        });
    for (x, width, action, icon, title) in [
        (38., 305., Action::Restart, Icon::Reset, "Reset position"),
        (
            355.,
            191.,
            Action::Quit,
            Icon::Exit,
            if can_save { "Save / quit" } else { "Quit" },
        ),
    ] {
        let node = Node {
            border: UiRect::all(Px(1.)),
            ..at(x, 255., width, 63.)
        };
        panel
            .spawn((action.button(node), BorderColor(rgb(0x3e5458))))
            .with_children(|button| {
                if can_save && matches!(action, Action::Quit) {
                    button
                        .spawn(centered(12., 0., 36., 61.))
                        .with_child(f.label("F6", 18., true, GOLD));
                } else {
                    button.spawn((at(22., 19., 24., 24.), icon.image(images, PALE)));
                }
                button
                    .spawn(at(61., 0., width - 66., 61.))
                    .with_child(f.label(title, 21., true, rgb(0xe4ecea)));
            });
    }
    crate::graphics::menu::shortcut(panel, f, can_save);
    if can_save {
        for (x, action, title, key) in [
            (212., Action::Audio, "Audio", "A"),
            (386., Action::Controls, "Controls", "F2"),
        ] {
            panel
                .spawn(action.button(at(x, 330., 160., 52.)))
                .with_children(|button| {
                    button
                        .spawn(at(16., 0., 98., 52.))
                        .with_child(f.label(title, 21., true, IVORY));
                    button
                        .spawn(centered(114., 0., 34., 52.))
                        .with_child(f.label(key, 18., true, PALE));
                });
        }
    }
    for (name, width, y) in [("CAMERA", 77., 408.), ("CONTROLS", 98., 561.)] {
        f.heading(
            panel,
            name,
            at(38., y - 13., width, 26.),
            15.5,
            rgb(0xa8bfbe),
        );
        panel.spawn((
            at(58. + width, y, 488. - width, 1.5),
            BackgroundColor(rgb(0x506063)),
        ));
    }
    for (y, title, field, minus, plus) in [
        (
            431.,
            "Vertical field of view",
            Readout::Fov,
            Action::Fov(-5.),
            Action::Fov(5.),
        ),
        (
            486.,
            "Mouse sensitivity",
            Readout::Sensitivity,
            Action::Sensitivity(-0.01),
            Action::Sensitivity(0.01),
        ),
    ] {
        panel
            .spawn(at(38., y, 320., 46.))
            .with_child(f.label(title, 21., false, IVORY));
        panel
            .spawn(centered(411., y, 89., 46.))
            .with_child((field, f.label("", 23., true, rgb(0xf3c186))));
        for (x, action) in [(365., minus), (500., plus)] {
            panel
                .spawn(action.button(centered(x, y, 46., 46.)))
                .with_children(|button| {
                    button.spawn((at(16., 22., 14., 2.5), BackgroundColor(IVORY)));
                    if x == 500. {
                        button.spawn((at(22., 16., 2.5, 14.), BackgroundColor(IVORY)));
                    }
                });
        }
    }
    panel
        .spawn(at(38., 686., 166., 40.))
        .with_child(f.label("Footsteps", 21., false, IVORY));
    panel
        .spawn((
            Button,
            FootstepSlider,
            bevy::ui::RelativeCursorPosition::default(),
            centered(189., 685., 269., 44.),
            BackgroundColor(SLATE),
        ))
        .with_children(|bar| {
            bar.spawn((
                FootstepFill,
                at(0., 17., 0., 10.),
                BackgroundColor(GOLD),
                bevy::ui::FocusPolicy::Pass,
            ));
        });
    panel
        .spawn(centered(461., 686., 85., 40.))
        .with_child((Readout::Footsteps, f.label("", 21., true, GOLD)));
    for (x, y, width, key, action, binding) in [
        (38., 594., 78., "", "Move", Some(Readout::Directions)),
        (207., 594., 65., "", "Sprint", Some(Readout::Sprint)),
        (377., 594., 65., "", "Jump", Some(Readout::Jump)),
        (38., 642., 36., "R", "Reset", None),
        (207., 642., 43., "Esc", "Pause", None),
        (377., 642., 38., "F3", "Stats", None),
    ] {
        let keycap = Node {
            border: UiRect::all(Px(2.)),
            ..centered(x, y, width, 32.)
        };
        panel
            .spawn((
                keycap,
                BorderColor(rgb(0x647578)),
                BorderRadius::all(Px(5.)),
            ))
            .with_children(|cap| {
                let mut text = cap.spawn(f.label(key, 16.5, true, IVORY));
                if let Some(field) = binding {
                    text.insert(field);
                }
            });
        panel
            .spawn(at(x + width + 10., y, 165., 32.))
            .with_child(f.label(action, 18.5, false, rgb(0xd1dddd)));
    }
}

pub fn setup(
    mut commands: Commands,
    valley: Option<Res<crate::valley::Valley>>,
    fonts: Option<ResMut<Assets<Font>>>,
    mut images: Option<ResMut<Assets<Image>>>,
) {
    let f = Fonts::load(fonts);
    let screen = Node {
        position_type: PositionType::Absolute,
        width: Percent(100.),
        height: Percent(100.),
        align_items: AlignItems::Center,
        ..default()
    };
    commands
        .spawn((
            Layer::Aim,
            Node {
                justify_content: JustifyContent::Center,
                ..screen.clone()
            },
        ))
        .with_child((
            Node {
                width: Px(9.),
                height: Px(9.),
                border: UiRect::all(Px(2.)),
                ..default()
            },
            BorderColor(INK),
            BorderRadius::MAX,
            BackgroundColor(IVORY),
        ));
    commands
        .spawn((
            Layer::Debug,
            Node {
                display: Display::None,
                position_type: PositionType::Absolute,
                left: Px(24.),
                top: Px(24.),
                width: Px(324.),
                border: UiRect::left(Px(4.)),
                padding: UiRect::all(Px(20.)),
                flex_direction: FlexDirection::Column,
                row_gap: Px(10.),
                ..default()
            },
            BorderColor(GOLD),
            BackgroundColor(Color::srgba_u8(15, 25, 29, 242)),
        ))
        .with_children(|debug| {
            debug.spawn(f.label(
                &format!(
                    "{}    /    {VERSION}     F3",
                    crate::brand::NAME.to_uppercase()
                ),
                18.,
                true,
                GOLD,
            ));
            debug
                .spawn(Node {
                    width: Percent(100.),
                    justify_content: JustifyContent::SpaceBetween,
                    ..default()
                })
                .with_children(|row| {
                    row.spawn(f.label(
                        "FPS\nX\nY\nZ\nSpeed\nState\nFOV\nLast 10 m\nF4 Look\nPeak\nX moves",
                        20.,
                        false,
                        PALE,
                    ));
                    row.spawn((
                        Readout::Telemetry,
                        f.label("", 20., false, IVORY),
                        TextLayout::new_with_justify(JustifyText::Right),
                    ));
                });
        });
    let veil = texture(&mut images, 128, 1, |u, _| {
        let alpha = 0.82 - 0.48 * (u / 0.8).min(1.);
        [8, 18, 23, (255. * alpha) as u8]
    });
    let paint = texture(&mut images, 32, 32, |u, v| {
        let k = 0.52 * u + 0.48 * v;
        [
            (23. - 10. * k) as u8,
            (35. - 12. * k) as u8,
            (39. - 12. * k) as u8,
            254,
        ]
    });
    commands
        .spawn((
            Layer::Menu,
            Node {
                display: Display::None,
                padding: UiRect::left(Px(40.)),
                ..screen
            },
        ))
        .with_children(|root| {
            root.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: Px(0.),
                    top: Px(0.),
                    width: Percent(100.),
                    height: Percent(100.),
                    ..default()
                },
                veil,
            ));
            root.spawn((
                Node {
                    width: Px(584.),
                    height: Px(784.),
                    ..default()
                },
                BoxShadow::new(
                    Color::srgba_u8(8, 15, 21, 114),
                    Px(0.),
                    Px(14.),
                    Px(0.),
                    Px(40.),
                ),
            ))
            .with_children(|panel| {
                panel.spawn((at(0., 0., 584., 784.), paint));
                let site = if valley.is_some() {
                    "River Valley"
                } else {
                    "Workshop Yard"
                };
                menu(panel, &f, &mut images, site, valley.is_some());
                for (x, action, readout, title) in [
                    (
                        38.,
                        Action::FocusPause,
                        Readout::FocusPause,
                        "Pause on Alt-Tab",
                    ),
                    (
                        298.,
                        Action::Tutorial,
                        Readout::Tutorial,
                        "Workshop tutorial",
                    ),
                ] {
                    if matches!(action, Action::Tutorial) && valley.is_none() {
                        continue;
                    }
                    panel
                        .spawn(action.button(at(x, 733., 248., 39.)))
                        .with_children(|row| {
                            row.spawn(at(10., 0., 187., 39.))
                                .with_child(f.label(title, 19., false, IVORY));
                            row.spawn(centered(192., 0., 54., 39.))
                                .with_child((readout, f.label("", 19., true, GOLD)));
                        });
                }
            });
        });
    commands.insert_resource(f);
}

#[derive(Component)]
pub struct FootstepSlider;

#[derive(Component)]
pub struct FootstepFill;

pub fn load_pause_settings(panel: Res<crate::graphics::Panel>, mut session: ResMut<Session>) {
    if let Some(path) = &panel.root
        && let Ok(settings) = solfall::preferences::video::pause_settings(path)
    {
        session.mix = (&settings).into();
        session.movement = Movement::from_settings(&settings);
        session.tutorial = settings.tutorial;
        session.pause_on_focus_loss = settings.pause_on_focus_loss;
    }
}

pub fn buttons(
    (panel, saves): (
        Option<Res<crate::graphics::Panel>>,
        Option<Res<crate::shift::saves::Report>>,
    ),
    (window, mut focus, mut session): (Single<&Window>, crate::InputFocus, ResMut<Session>),
    mut controls: Query<(&mut Interaction, &Action, &mut BackgroundColor), Without<FootstepSlider>>,
    mut exit: EventWriter<AppExit>,
    mut slider: Query<(&mut Interaction, &bevy::ui::RelativeCursorPosition), With<FootstepSlider>>,
    mut fill: Query<&mut Node, With<FootstepFill>>,
    mut dirty: Local<bool>,
) {
    if focus.background(&window) {
        // A release outside the game might never reach Bevy. Cancel the drag
        // and allow the first fresh click on the same control after refocus.
        if let Ok((mut state, _)) = slider.single_mut() {
            state.set_if_neq(Interaction::None);
        }
        for (mut state, action, mut color) in &mut controls {
            if state.set_if_neq(Interaction::None) {
                color.0 = action.color(Interaction::None);
            }
        }
        return;
    }
    if session.title || session.save_menu || session.controls_menu || session.audio_menu.is_some() {
        return;
    }
    if session.paused
        && panel.as_ref().is_none_or(|p| !p.open)
        && let Ok((Interaction::Pressed, pos)) = slider.single()
        && let Some(xy) = pos.normalized
    {
        let level = ((xy.x * 1.06 - 0.03).clamp(0., 1.) * 100.).round() / 100.;
        if level != session.mix.footstep_volume {
            session.mix.footstep_volume = level;
            *dirty = true;
        }
    } else if std::mem::take(&mut *dirty)
        && let Some(path) = panel.as_ref().and_then(|p| p.root.as_ref())
        && let Err(error) =
            solfall::preferences::video::save_footsteps(path, session.mix.footstep_volume)
    {
        warn!("Could not save footstep volume: {error}");
    }
    if session.paused
        && let Ok(mut bar) = fill.single_mut()
    {
        let width = Percent(session.mix.footstep_volume * 100.);
        if bar.width != width {
            bar.width = width;
        }
    }
    for (interaction, action, mut background) in &mut controls {
        if !interaction.is_changed() {
            continue;
        }
        background.0 = action.color(*interaction);
        if !session.paused
            || panel.as_ref().is_some_and(|p| p.open)
            || *interaction != Interaction::Pressed
        {
            continue;
        }
        match *action {
            Action::Play => session.paused = false,
            Action::Restart => {
                session.reset = true;
                session.paused = false;
            }
            Action::Controls => session.controls_menu = true,
            Action::Audio => session.open_audio(),
            Action::Quit if saves.is_some() => session.save_menu = true,
            Action::Quit => {
                exit.write(AppExit::Success);
            }
            Action::FocusPause => {
                session.pause_on_focus_loss = !session.pause_on_focus_loss;
                if let Some(path) = panel.as_ref().and_then(|p| p.root.as_ref())
                    && let Err(error) = solfall::preferences::video::save_focus_pause(
                        path,
                        session.pause_on_focus_loss,
                    )
                {
                    warn!("Could not save focus preference: {error}");
                }
            }
            Action::Tutorial => {
                session.tutorial = !session.tutorial;
                if let Some(path) = panel.as_ref().and_then(|p| p.root.as_ref())
                    && let Err(error) =
                        solfall::preferences::video::save_tutorial(path, session.tutorial)
                {
                    warn!("Could not save tutorial preference: {error}");
                }
            }
            Action::Fov(step) => session.fov = (session.fov + step).clamp(50., 95.),
            Action::Sensitivity(step) => {
                session.sensitivity = (session.sensitivity + step).clamp(0.03, 0.40);
            }
        }
    }
}

#[derive(Default)]
pub struct HudCache {
    controls: Option<(f32, f32, f32, bool, bool)>,
    movement: Movement,
    next_sample: Option<f64>,
}

fn short_key(key: KeyCode) -> &'static str {
    use KeyCode::*;
    match key {
        ArrowUp => "↑",
        ArrowLeft => "←",
        ArrowDown => "↓",
        ArrowRight => "→",
        ShiftRight => "R Shift",
        _ => key_label(key),
    }
}

fn directions(movement: &Movement) -> String {
    use Binding::{Backward, Forward, Left, Right};
    let labels = [Forward, Left, Backward, Right].map(|action| short_key(movement.key(action)));
    if labels.iter().all(|label| label.chars().count() == 1) {
        labels.concat()
    } else {
        "Custom".into()
    }
}

// Bevy caches an atlas for each scaled font size. Limit resizes to eight scales.
// At the first step up, a 630 px window still fits the 784 px panel at 0.8x.
fn hud_scale(width: f32, height: f32) -> f32 {
    let fit = (width / 1600.).min(height / 900.);
    (fit * 5.).round().clamp(3., 10.) / 5.
}

pub fn refresh(
    session: Res<Session>,
    (panel, guide): (
        Option<Res<crate::graphics::Panel>>,
        Option<Res<crate::shift::guide::Guide>>,
    ),
    mut layers: Query<(&Layer, &mut Node)>,
    mut readouts: Query<(&Readout, &mut Text)>,
    window: Single<&Window>,
    scale: Option<ResMut<UiScale>>,
    (time, mut cache): (Res<Time<Real>>, Local<HudCache>),
) {
    if let Some(mut scale) = scale {
        let target = hud_scale(window.width(), window.height());
        if scale.0 != target {
            scale.0 = target;
        }
    }
    let visible = !session.paused && !session.pack && !guide.as_ref().is_some_and(|g| g.open);
    let debug = visible && session.debug;
    for (layer, mut node) in &mut layers {
        let show = match layer {
            Layer::Aim => visible,
            Layer::Debug => debug,
            Layer::Menu => {
                !session.title
                    && !session.save_menu
                    && !session.controls_menu
                    && session.audio_menu.is_none()
                    && session.paused
                    && panel.as_ref().is_none_or(|p| !p.open)
            }
        };
        let display = if show { Display::Flex } else { Display::None };
        if node.display != display {
            node.display = display;
        }
    }
    let now = time.elapsed_secs_f64();
    let sample = debug && cache.next_sample.is_none_or(|next| now >= next);
    if !debug {
        cache.next_sample = None;
    } else if sample {
        cache.next_sample = Some(now + 0.1);
    }
    let controls = (
        session.fov,
        session.sensitivity,
        session.mix.footstep_volume,
        session.tutorial,
        session.pause_on_focus_loss,
    );
    let changed =
        session.paused && (cache.controls != Some(controls) || cache.movement != session.movement);
    if !sample && !changed {
        return;
    }
    if changed {
        cache.controls = Some(controls);
        cache.movement = session.movement;
    }
    for (field, mut text) in &mut readouts {
        let value = match field {
            Readout::Directions if changed => directions(&session.movement),
            Readout::Sprint if changed => short_key(session.movement.key(Binding::Sprint)).into(),
            Readout::Jump if changed => short_key(session.movement.key(Binding::Jump)).into(),
            Readout::FocusPause if changed => if session.pause_on_focus_loss {
                "On"
            } else {
                "Off"
            }
            .into(),
            Readout::Tutorial if changed => if session.tutorial { "On" } else { "Off" }.into(),
            Readout::Footsteps if changed && session.mix.footstep_volume == 0. => "Muted".into(),
            Readout::Footsteps if changed => format!("{:.0}%", session.mix.footstep_volume * 100.),
            Readout::Fov if changed => format!("{:.0}°", session.fov),
            Readout::Sensitivity if changed => format!("{:.2}", session.sensitivity),
            Readout::Telemetry if sample => {
                let p = session.position;
                let lane = session
                    .lane_seconds
                    .map_or_else(|| "--".to_owned(), |t| format!("{t:.2} s"));
                let state = if session.grounded {
                    "Grounded"
                } else {
                    "Airborne"
                };
                let mode = if session.smooth { "Smooth" } else { "Raw" };
                format!(
                    "{:.0}\n{:.2} m\n{:.2} m\n{:.2} m\n{:.2} m/s\n{state}\n{:.0}°\n{lane}\n{mode}\n{:.1} ms\n{}/{}",
                    session.fps,
                    p.x,
                    p.y,
                    p.z,
                    session.speed,
                    session.fov,
                    session.samples.peak_ms,
                    session.samples.moved,
                    session.samples.total,
                )
            }
            _ => continue,
        };
        if text.0 != value {
            text.0 = value;
        }
    }
}

#[cfg(test)]
#[test]
fn resize_limits_font_scales_and_keeps_the_panel_visible() {
    for (w, h, scale) in [
        (800., 500., 0.6),
        (1280., 720., 0.8),
        (1600., 1000., 1.0),
        (1920., 1080., 1.2),
        (2560., 1440., 1.6),
        (3840., 2160., 2.0),
    ] {
        assert_eq!(hud_scale(w, h), scale);
    }
    let mut scales = Vec::new();
    for height in 500..=2160 {
        let scale = hud_scale(3840., height as f32);
        assert!(784. * scale <= height as f32);
        scales.push(scale);
    }
    scales.dedup();
    assert_eq!(scales.len(), 8);
}
