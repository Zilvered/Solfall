//! Fixed widgets share the pause menu's reference pixels, font atlas and palette.
use super::{Aa, Filter, Panel, Setting, Video};
use crate::hud::{Fonts, GOLD, INK, IVORY, PALE, SLATE, STEEL, at, centered, rgb};
use Val::{Percent, Px};
use bevy::{ecs::hierarchy::ChildSpawnerCommands, prelude::*};

#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Action {
    Open,
    Focus(Setting),
    Edit(Setting, i8),
    Reset,
    Defaults,
    Cancel,
    Apply,
    Keep,
    Revert,
}

#[derive(Component)]
pub(crate) enum Page {
    Editor,
    Preview,
}
#[derive(Component)]
pub(crate) struct Row(Setting);

#[derive(Component)]
pub(crate) enum Label {
    Value(Setting),
    Title,
    Help,
    Cost,
    Standard,
    Status,
    Timer,
    Warning,
}

impl Setting {
    fn name(self) -> &'static str {
        match self {
            Self::Preset => "Quality preset",
            Self::Aa => "Anti-aliasing",
            Self::Hdr => "Tone mapping",
            Self::Vsync => "VSync",
            Self::Shadows => "Dynamic shadows",
            Self::Size => "Shadow map size",
            Self::Distance => "Shadow distance",
            Self::Cascades => "Shadow cascades",
            Self::Filter => "Shadow filtering",
            Self::Detail => "Valley detail",
            Self::Grass => "Grass distance",
            Self::Shade => "Ground shadows",
        }
    }

    fn value(self, v: Video) -> String {
        let toggle = |on| if on { "On" } else { "Off" };
        match self {
            Self::Preset => format!("{:?}", v.preset),
            Self::Aa => match v.aa {
                Aa::Off => "Off",
                Aa::Fxaa => "FXAA",
                Aa::Msaa4 => "MSAA 4×",
            }
            .to_owned(),
            Self::Hdr => toggle(v.hdr).to_owned(),
            Self::Vsync => toggle(v.vsync).to_owned(),
            Self::Shadows => toggle(v.shadows).to_owned(),
            Self::Size => format!("{} px", v.shadow_size),
            Self::Distance => format!("{} m", v.shadow_distance),
            Self::Cascades => v.cascades.to_string(),
            Self::Filter => match v.filter {
                Filter::Hardware => "Hardware",
                Filter::Gaussian => "Gaussian",
            }
            .to_owned(),
            Self::Detail => format!("{} m", v.detail_distance),
            Self::Grass if v.grass_distance == 0 => "Off".to_owned(),
            Self::Grass => format!("{} m", v.grass_distance),
            Self::Shade => toggle(v.vegetation_shadows).to_owned(),
        }
    }

    fn info(self, video: Video) -> (&'static str, &'static str) {
        if self.disabled(video) {
            return (
                "Turn on Dynamic shadows to change this setting. Your current value is kept while shadows are off.",
                "Inactive. This setting has no cost until you enable sun shadows.",
            );
        }
        match self {
            Self::Preset => (
                "Choose a starting point for all graphics settings. Adjust any row to make a custom profile.",
                "Try Low for faster frames. High is the original look. Ultra needs more graphics memory.",
            ),
            Self::Aa => (
                "Smooths diagonal edges. FXAA softens edges across the image. MSAA keeps fine details sharper.",
                "FXAA is light. MSAA 4× uses more memory and falls back to FXAA on unsupported hardware.",
            ),
            Self::Hdr => (
                "Preserves detail in bright light. Uses an internal HDR buffer and works on a standard display.",
                "Off uses less graphics memory and skips the color pass.",
            ),
            Self::Vsync => (
                "Syncs frames to the display to prevent tearing. With VSync off, the driver can still limit frame delivery.",
                "On can lower GPU load. Off can reduce control latency, but may cause tearing.",
            ),
            Self::Shadows => (
                "Casts sun shadows from machines and structures onto bare ground. Tree and rock shading is separate.",
                "Turning shadows off avoids rendering the scene from the sun.",
            ),
            Self::Size => (
                "Sets the width and height of each sun shadow map. Larger maps give edges more definition.",
                "Twice the resolution takes four times the memory.",
            ),
            Self::Distance => (
                "Sets how far sun shadows reach. For sharper nearby shadows, use a shorter distance.",
                "Longer distances can draw more objects in the shadow pass.",
            ),
            Self::Cascades => (
                "Divides the shadow range into near and far sections so nearby shadows keep their detail.",
                "Each extra cascade adds a render pass.",
            ),
            Self::Filter => (
                "Hardware gives a crisper edge. Gaussian softens the edges of sun shadows.",
                "Hardware uses fewer texture samples and is faster on most GPUs.",
            ),
            Self::Detail => (
                "Adds detail to nearby trees and rocks. The valley checks the centers of 100 m sections. Resources stay visible.",
                "Longer distances add geometry. New sections update one at a time.",
            ),
            Self::Grass => (
                "Sets how far meadow plants and reeds appear in the valley, measured to 100 m section centers.",
                "Lower values draw fewer blades and reeds. Off removes decorative plants.",
            ),
            Self::Shade => (
                "Adds soft ground shading under detailed trees and rocks in the valley. Follows Valley detail.",
                "Off draws fewer transparent surfaces. This works independently of sun shadows.",
            ),
        }
    }
}

impl Action {
    fn color(self, state: Interaction) -> Color {
        let primary = matches!(self, Self::Apply | Self::Keep);
        match (primary, state) {
            (true, Interaction::None) => GOLD,
            (true, Interaction::Hovered) => rgb(0xffc880),
            (true, Interaction::Pressed) => rgb(0xe29c4b),
            (_, Interaction::Hovered) => rgb(0x43585c),
            (_, Interaction::Pressed) => rgb(0x203034),
            _ if matches!(self, Self::Focus(_)) => Color::NONE,
            _ if matches!(self, Self::Edit(..)) => SLATE,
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

pub(crate) fn shortcut(panel: &mut ChildSpawnerCommands, f: &Fonts, split: bool) {
    let width = if split { 160. } else { 508. };
    panel
        .spawn(Action::Open.button(at(38., 330., width, 52.)))
        .with_children(|button| {
            if !split {
                for (y, tick) in [(17., 7.), (25., 15.), (33., 9.)] {
                    button.spawn((at(23., y, 22., 2.), BackgroundColor(PALE)));
                    button.spawn((at(23. + tick, y - 2., 4., 6.), BackgroundColor(PALE)));
                }
            }
            let inset = if split { 16. } else { 62. };
            button
                .spawn(at(inset, 0., width - inset - 46., 52.))
                .with_child(f.label(
                    if split {
                        "Graphics"
                    } else {
                        "Advanced graphics"
                    },
                    21.,
                    true,
                    IVORY,
                ));
            button
                .spawn(centered(width - 46., 0., 34., 52.))
                .with_child(f.label("G", 18., true, PALE));
        });
}

fn editor(panel: &mut ChildSpawnerCommands, f: &Fonts) {
    panel.spawn((at(0., 0., 1140., 3.), BackgroundColor(GOLD)));
    panel
        .spawn(at(36., 19., 560., 57.))
        .with_child(f.label("Advanced graphics", 36., true, IVORY));
    panel.spawn(at(706., 26., 404., 45.)).with_child(f.label(
        "ARROW KEYS    /    Select and adjust",
        18.,
        true,
        PALE,
    ));
    for (index, row) in Setting::ROWS.into_iter().enumerate() {
        let gap = if index >= 9 {
            18.
        } else if index >= 4 {
            9.
        } else {
            0.
        };
        let y = 92. + index as f32 * 44. + gap;
        panel
            .spawn((Row(row), at(32., y, 644., 42.), BackgroundColor(STEEL)))
            .with_children(|bar| {
                bar.spawn(Action::Focus(row).button(at(0., 0., 345., 42.)))
                    .with_children(|button| {
                        button.spawn(at(16., 0., 325., 42.)).with_child(f.label(
                            row.name(),
                            21.,
                            true,
                            IVORY,
                        ));
                    });
                for (x, step, arrow) in [(350., -1, "‹"), (590., 1, "›")] {
                    bar.spawn(Action::Edit(row, step).button(centered(x, 2., 52., 38.)))
                        .with_child(f.label(arrow, 31., true, IVORY));
                }
                bar.spawn(centered(402., 0., 188., 42.))
                    .with_child((Label::Value(row), f.label("", 21., true, GOLD)));
            });
    }
    panel
        .spawn((at(704., 92., 402., 390.), BackgroundColor(rgb(0x202e33))))
        .with_children(|info| {
            info.spawn((at(0., 0., 402., 3.), BackgroundColor(GOLD)));
            info.spawn(at(22., 16., 360., 42.))
                .with_child((Label::Title, f.label("", 26., true, IVORY)));
            info.spawn(at(22., 68., 358., 123.))
                .with_child((Label::Help, f.label("", 21., false, IVORY)));
            info.spawn(at(22., 203., 358., 30.)).with_child(f.label(
                "PERFORMANCE",
                17.,
                true,
                GOLD,
            ));
            info.spawn(at(22., 236., 358., 100.))
                .with_child((Label::Cost, f.label("", 20., false, PALE)));
            info.spawn(at(22., 345., 358., 28.))
                .with_child((Label::Standard, f.label("", 19., true, IVORY)));
        });
    for (y, action, name, key) in [
        (508., Action::Reset, "Reset setting", "R"),
        (578., Action::Defaults, "Restore defaults", "Backspace"),
    ] {
        panel
            .spawn(action.button(at(704., y, 402., 58.)))
            .with_children(|bar| {
                bar.spawn(at(20., 0., 232., 58.))
                    .with_child(f.label(name, 21., true, IVORY));
                bar.spawn(centered(260., 0., 140., 58.))
                    .with_child(f.label(key, 18., true, PALE));
            });
    }
    panel.spawn((at(32., 655., 1074., 1.5), BackgroundColor(rgb(0x42555a))));
    panel
        .spawn(at(36., 670., 636., 61.))
        .with_child((Label::Status, f.label("", 20., false, PALE)));
    panel
        .spawn(Action::Cancel.button(centered(704., 672., 168., 58.)))
        .with_child(f.label("Cancel    Esc", 20., true, IVORY));
    panel
        .spawn(Action::Apply.button(centered(884., 672., 222., 58.)))
        .with_child(f.label("Apply    Enter", 21., true, INK));
}

fn preview(panel: &mut ChildSpawnerCommands, f: &Fonts) {
    panel.spawn((at(0., 0., 1010., 3.), BackgroundColor(GOLD)));
    panel
        .spawn(at(28., 16., 534., 43.))
        .with_child((Label::Timer, f.label("", 26., true, IVORY)));
    panel
        .spawn(at(28., 57., 534., 36.))
        .with_child((Label::Warning, f.label("", 18., false, PALE)));
    panel
        .spawn(Action::Revert.button(centered(585., 25., 186., 60.)))
        .with_child(f.label("Revert    Esc", 21., true, IVORY));
    panel
        .spawn(Action::Keep.button(centered(783., 25., 202., 60.)))
        .with_child(f.label("Keep    Enter", 21., true, INK));
}

pub(crate) fn setup(mut commands: Commands, fonts: Res<Fonts>) {
    for (page, w, h) in [(Page::Editor, 1140., 758.), (Page::Preview, 1010., 110.)] {
        let editing = matches!(page, Page::Editor);
        let node = Node {
            display: Display::None,
            position_type: PositionType::Absolute,
            width: Percent(100.),
            height: Percent(100.),
            justify_content: JustifyContent::Center,
            align_items: if editing {
                AlignItems::Center
            } else {
                AlignItems::End
            },
            padding: UiRect::bottom(Px(if editing { 0. } else { 32. })),
            ..default()
        };
        let scrim = if editing {
            Color::srgba_u8(8, 18, 23, 147)
        } else {
            Color::NONE
        };
        commands
            .spawn((page, node, GlobalZIndex(50), BackgroundColor(scrim)))
            .with_children(|root| {
                root.spawn((
                    Node {
                        width: Px(w),
                        height: Px(h),
                        ..default()
                    },
                    BackgroundColor(INK),
                ))
                .with_children(|panel| {
                    if editing {
                        editor(panel, &fonts)
                    } else {
                        preview(panel, &fonts)
                    }
                });
            });
    }
}

pub(crate) fn paint(
    panel: Res<Panel>,
    mut last_second: Local<Option<u8>>,
    mut pages: Query<(&Page, &mut Node)>,
    mut labels: Query<(&Label, &mut Text, &mut TextColor)>,
    mut rows: Query<(&Row, &mut BackgroundColor), Without<Action>>,
    mut buttons: Query<(&Interaction, &Action, &mut BackgroundColor), Changed<Interaction>>,
) {
    for (state, action, mut color) in &mut buttons {
        color.0 = action.color(*state);
    }
    if !panel.is_changed() {
        return;
    }
    // The timer advances every frame but its readout only changes once a second.
    let second = panel.remaining.map(|t| t.ceil() as u8);
    if second.is_some() && *last_second == second {
        return;
    }
    *last_second = second;
    let previewing = second.is_some();
    for (page, mut node) in &mut pages {
        let show = panel.open && matches!(page, Page::Preview) == previewing;
        let display = if show { Display::Flex } else { Display::None };
        if node.display != display {
            node.display = display;
        }
    }
    if !panel.open {
        return;
    }
    if !previewing {
        for (row, mut color) in &mut rows {
            let tint = if row.0 == panel.selected {
                rgb(0x39575b)
            } else {
                rgb(0x202e33)
            };
            color.set_if_neq(BackgroundColor(tint));
        }
    }
    let selected = panel.selected;
    let (help, cost) = selected.info(panel.draft);
    for (label, mut text, mut color) in &mut labels {
        let preview_label = matches!(label, Label::Timer | Label::Warning);
        if previewing != preview_label {
            continue;
        }
        let value = match *label {
            Label::Value(row) => {
                color.set_if_neq(TextColor(if row.disabled(panel.draft) {
                    PALE
                } else {
                    GOLD
                }));
                row.value(panel.draft)
            }
            Label::Title => selected.name().to_owned(),
            Label::Help => help.to_owned(),
            Label::Cost
                if panel.draft.shadows && matches!(selected, Setting::Size | Setting::Cascades) =>
            {
                // One Depth32Float layer per cascade. The estimate excludes driver overhead.
                let v = panel.draft;
                let mib = v.shadow_size.pow(2) * 4 * v.cascades / (1024 * 1024);
                format!("Shadow maps use about {mib} MiB. {cost}")
            }
            Label::Cost => cost.to_owned(),
            Label::Standard => format!("Default    /    {}", selected.value(Video::default())),
            Label::Status if panel.message.is_empty() => {
                if panel.draft != panel.saved {
                    "Apply to preview for 15 seconds. Keep to save.".to_owned()
                } else {
                    "Changes take effect in preview. No restart required.".to_owned()
                }
            }
            Label::Status => panel.message.to_owned(),
            Label::Timer => format!("Keep these settings?    {} s", second.unwrap_or_default()),
            Label::Warning if panel.message.is_empty() => {
                "Reverts automatically unless you confirm.".to_owned()
            }
            Label::Warning => panel.message.to_owned(),
        };
        if text.0 != value {
            text.0 = value;
        }
    }
}
