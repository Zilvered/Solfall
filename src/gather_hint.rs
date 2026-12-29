//! Short prompt for the interaction already resolved by the operator.
//! Feed the hint during Update and clear it when focus or gameplay ends.
use bevy::{prelude::*, text::LineBreak, ui::UiSystem};
use std::fmt::Write;

const FONT_BOLD: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/assets/fonts/Lato-Bold.ttf"
));
const FONT_REGULAR: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/assets/fonts/Lato-Regular.ttf"
));

/// Install with the UI plugins. No asset paths or user input are required.
pub struct GatherHintPlugin;

impl Plugin for GatherHintPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<GatherHint>()
            .add_systems(PostStartup, setup)
            .add_systems(PostUpdate, refresh.before(UiSystem::Prepare));
    }
}

#[derive(Resource)]
pub struct GatherHint {
    title: String,
    detail: String,
    scale: f32,
}

impl Default for GatherHint {
    fn default() -> Self {
        Self {
            title: String::new(),
            detail: String::new(),
            scale: 1.,
        }
    }
}

impl GatherHint {
    /// Labels come from current bindings. Omit the group action if it isn't available.
    pub fn show(
        &mut self,
        title: &str,
        key: &str,
        action: impl std::fmt::Display,
        group: Option<(&str, &str)>,
    ) {
        title.clone_into(&mut self.title);
        self.detail.clear();
        write!(self.detail, "[{key}] {action}").unwrap();
        if let Some((key, action)) = group {
            write!(self.detail, "     [{key}] {action}").unwrap();
        }
    }

    /// Show the selected station and its available controls.
    pub fn describe(&mut self, title: &str, detail: &str) {
        title.clone_into(&mut self.title);
        detail.clone_into(&mut self.detail);
    }

    /// Keep the resource name visible and replace all key prompts with the cause.
    pub fn blocked(&mut self, title: &str, reason: &str) {
        self.describe(title, reason);
    }

    pub fn clear(&mut self) {
        self.title.clear();
        self.detail.clear();
    }

    pub fn is_empty(&self) -> bool {
        self.title.is_empty()
    }

    /// Additional user preference. Leave at 1 if already applied through UiScale.
    pub fn set_scale(&mut self, scale: f32) {
        self.scale = if scale.is_finite() && scale > 0. {
            scale
        } else {
            1.
        };
    }
}

#[derive(Component)]
struct HintRoot;

#[derive(Component, Clone, Copy, PartialEq, Eq)]
enum Line {
    Title,
    Detail,
}

// The HUD normally loads both embedded fonts during Startup. Reuse its handles.
fn face(fonts: &mut Assets<Font>, bytes: &[u8]) -> Handle<Font> {
    let found = fonts
        .iter()
        .find(|(_, f)| f.data.as_slice() == bytes)
        .map(|(id, _)| id);
    found
        .and_then(|id| fonts.get_strong_handle(id))
        .unwrap_or_else(|| fonts.add(Font::try_from_bytes(bytes.to_vec()).expect("Bundled Lato")))
}

fn setup(mut commands: Commands, fonts: Option<ResMut<Assets<Font>>>) {
    let (bold, regular) = if let Some(mut fonts) = fonts {
        (face(&mut fonts, FONT_BOLD), face(&mut fonts, FONT_REGULAR))
    } else {
        // The input-only test app has no renderer or asset server.
        default()
    };
    let line = |role: Line, font: Handle<Font>, color: Color| {
        (
            role,
            Text::default(),
            TextFont { font, ..default() },
            TextColor(color),
            TextLayout::new(JustifyText::Center, LineBreak::WordOrCharacter),
            Node {
                max_width: Val::Percent(100.),
                ..default()
            },
        )
    };

    commands
        .spawn((
            HintRoot,
            Node {
                display: Display::None,
                position_type: PositionType::Absolute,
                width: Val::Percent(100.),
                bottom: Val::Px(134.),
                justify_content: JustifyContent::Center,
                ..default()
            },
        ))
        .with_children(|root| {
            root.spawn((
                Node {
                    max_width: Val::Percent(84.),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    padding: UiRect::axes(Val::Px(20.), Val::Px(10.)),
                    border: UiRect::all(Val::Px(2.)),
                    row_gap: Val::Px(3.),
                    ..default()
                },
                BorderColor(Color::srgb_u8(70, 97, 110)),
                BorderRadius::all(Val::Px(10.)),
                BackgroundColor(Color::srgba_u8(16, 29, 38, 244)),
            ))
            .with_child(line(Line::Title, bold, Color::srgb_u8(244, 241, 232)))
            .with_child(line(Line::Detail, regular, Color::srgb_u8(237, 179, 103)));
        });
}

fn refresh(
    hint: Res<GatherHint>,
    scale: Option<Res<UiScale>>,
    mut root: Single<&mut Node, With<HintRoot>>,
    mut lines: Query<(&Line, &mut Text, &mut TextFont)>,
) {
    let display = if hint.is_empty() {
        Display::None
    } else {
        Display::Flex
    };
    if root.display != display {
        root.display = display;
    }

    // At 800 x 500 the stock HUD scales down to 60%. Keep the action legible.
    let ui = scale.map_or(1., |s| s.0.max(0.01));
    let size = (22. * hint.scale).max(16. / ui);
    for (line, mut text, mut font) in &mut lines {
        let (value, font_size) = match line {
            Line::Title => (&hint.title, size * 1.1),
            Line::Detail => (&hint.detail, size),
        };
        // A steady aim should not invalidate text layout every frame.
        if text.0 != *value {
            text.0.clone_from(value);
        }
        if font.font_size != font_size {
            font.font_size = font_size;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rig() -> App {
        let mut app = App::new();
        app.add_plugins(GatherHintPlugin);
        app.update();
        app
    }

    fn visible(app: &mut App) -> bool {
        let world = app.world_mut();
        let mut roots = world.query_filtered::<&Node, With<HintRoot>>();
        roots.single(world).unwrap().display != Display::None
    }

    fn read(app: &mut App, line: Line) -> (String, f32) {
        let world = app.world_mut();
        let mut labels = world.query::<(&Line, &Text, &TextFont)>();
        let (_, text, font) = labels.iter(world).find(|(id, ..)| **id == line).unwrap();
        (text.0.clone(), font.font_size)
    }

    #[test]
    fn focus_uses_only_supplied_actions_and_clears_old_keys() {
        let mut app = rig();
        assert!(!visible(&mut app));
        app.world_mut().resource_mut::<GatherHint>().show(
            "Copper ore · 96 left",
            "F",
            "Gather",
            Some(("Shift", "Gather 12")),
        );
        app.update();
        assert!(visible(&mut app));
        assert_eq!(read(&mut app, Line::Title).0, "Copper ore · 96 left");
        assert_eq!(
            read(&mut app, Line::Detail).0,
            "[F] Gather     [Shift] Gather 12"
        );

        app.world_mut()
            .resource_mut::<GatherHint>()
            .blocked("Copper ore", "Pick required");
        app.update();
        assert_eq!(read(&mut app, Line::Detail).0, "Pick required");

        app.world_mut()
            .resource_mut::<GatherHint>()
            .show("Fresh water", "E", "Fill pail", None);
        app.update();
        assert_eq!(read(&mut app, Line::Title).0, "Fresh water");
        assert_eq!(read(&mut app, Line::Detail).0, "[E] Fill pail");

        // Door prompts have a title but no detail and still occupy the focus area.
        app.world_mut()
            .resource_mut::<GatherHint>()
            .describe("E    Close door", "");
        app.update();
        assert!(!app.world().resource::<GatherHint>().is_empty());
        assert!(visible(&mut app));

        app.world_mut().resource_mut::<GatherHint>().clear();
        app.update();
        assert!(app.world().resource::<GatherHint>().is_empty());
        assert!(!visible(&mut app));
        assert!(read(&mut app, Line::Detail).0.is_empty());
    }

    #[test]
    fn resizing_and_user_scale_keep_the_action_legible() {
        let mut app = rig();
        app.insert_resource(UiScale(0.6));
        app.world_mut()
            .resource_mut::<GatherHint>()
            .show("Loose wood", "E", "Gather", None);
        app.update();
        let small = read(&mut app, Line::Detail).1;
        assert!(small * 0.6 >= 15.99);
        assert!(read(&mut app, Line::Title).1 > small);

        app.insert_resource(UiScale(1.));
        app.world_mut().resource_mut::<GatherHint>().set_scale(1.5);
        app.update();
        assert_eq!(read(&mut app, Line::Detail).1, 33.);
        app.world_mut()
            .resource_mut::<GatherHint>()
            .set_scale(f32::NAN);
        app.update();
        assert_eq!(read(&mut app, Line::Detail).1, 22.);
    }

    #[test]
    fn existing_bundled_font_handles_are_reused() {
        let mut fonts = Assets::<Font>::default();
        let handle = face(&mut fonts, FONT_BOLD);
        assert_eq!(face(&mut fonts, FONT_BOLD), handle);
        assert_eq!(fonts.len(), 1);
    }
}
