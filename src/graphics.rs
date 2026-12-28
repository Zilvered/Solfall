//! Pause-menu editing is separate from the renderer. Only a preview or rollback
//! changes the effective profile, and only an explicit Keep writes settings.
pub(crate) mod menu;
pub(crate) mod render;
#[cfg(feature = "dev-mcp")]
pub(crate) mod report;
#[cfg(test)]
mod tests;

use crate::Session;
use bevy::{prelude::*, render::renderer::RenderAdapter, window::WindowFocused};
use menu::Action;
use solfall::preferences::video::{self, Aa, Filter, Preset, Video};
use std::{io, path::PathBuf};

#[derive(Resource, Default, PartialEq)]
pub(crate) struct Graphics {
    pub active: Video,
}

impl Graphics {
    pub(crate) fn for_launch(low: bool) -> Self {
        Self {
            active: Video::preset(if low { Preset::Low } else { Preset::High }),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Setting {
    #[default]
    Preset,
    Aa,
    Hdr,
    Vsync,
    Shadows,
    Size,
    Distance,
    Cascades,
    Filter,
    Detail,
    Grass,
    Shade,
}

impl Setting {
    const ROWS: [Self; 12] = [
        Self::Preset,
        Self::Aa,
        Self::Hdr,
        Self::Vsync,
        Self::Shadows,
        Self::Size,
        Self::Distance,
        Self::Cascades,
        Self::Filter,
        Self::Detail,
        Self::Grass,
        Self::Shade,
    ];

    fn disabled(self, video: Video) -> bool {
        !video.shadows
            && matches!(
                self,
                Self::Size | Self::Distance | Self::Cascades | Self::Filter
            )
    }

    fn edit(self, v: &mut Video, delta: i8) {
        if self.disabled(*v) {
            return;
        }
        if self == Self::Preset {
            use Preset::*;
            let next = match (v.preset, delta) {
                (_, 0) | (Custom, 1) => High,
                (Custom, _) => Low,
                (now, _) => cycle(now, &[Potato, Low, Medium, High, Ultra], delta),
            };
            *v = Video::preset(next);
            return;
        }
        // A zero step resets this value without changing any other control.
        macro_rules! set {
            ($field:ident, $choices:expr) => {
                v.$field = if delta == 0 {
                    Video::default().$field
                } else {
                    cycle(v.$field, $choices, delta)
                }
            };
        }
        match self {
            Self::Preset => unreachable!(),
            Self::Aa => set!(aa, &[Aa::Off, Aa::Fxaa, Aa::Msaa4]),
            Self::Hdr => set!(hdr, &[false, true]),
            Self::Vsync => set!(vsync, &[false, true]),
            Self::Shadows => set!(shadows, &[false, true]),
            Self::Size => set!(shadow_size, &[512, 1024, 2048, 4096]),
            Self::Distance => set!(
                shadow_distance,
                &[10, 16, 24, 32, 48, 64, 75, 100, 150, 200, 300]
            ),
            Self::Cascades => set!(cascades, &[1, 2, 3, 4]),
            Self::Filter => set!(filter, &[Filter::Hardware, Filter::Gaussian]),
            Self::Detail => set!(detail_distance, &[75, 100, 130, 155, 200, 250, 350, 500]),
            Self::Grass => set!(grass_distance, &[0, 80, 100, 125, 155]),
            Self::Shade => set!(vegetation_shadows, &[false, true]),
        }
        v.normalize();
    }
}

fn cycle<T: PartialEq + Copy>(now: T, choices: &[T], delta: i8) -> T {
    let index = choices.iter().position(|v| *v == now).unwrap_or(0);
    choices[(index as isize + delta as isize).rem_euclid(choices.len() as isize) as usize]
}

#[derive(Resource, Default)]
pub(crate) struct Panel {
    pub open: bool,
    pub remaining: Option<f32>,
    pub selected: Setting,
    pub draft: Video,
    saved: Video,
    launch_override: bool,
    pub(crate) root: Option<PathBuf>,
    notice: &'static str,
    message: &'static str,
}

impl Panel {
    pub(crate) fn launch(root: Option<PathBuf>, low: bool) -> Self {
        let mut saved = Graphics::for_launch(low).active;
        let mut message = "";
        let mut launch_override = false;
        if let Some(path) = root.as_deref() {
            match video::load(path) {
                Ok(file) => {
                    if low && saved != file.value {
                        launch_override = true;
                        message = "Using Low for this launch. Apply and keep to save it.";
                    } else {
                        saved = file.value;
                    }
                    if file.backup > 0 {
                        message = "Settings backup found. Recover it before saving.";
                    }
                }
                Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                Err(e) if e.kind() == io::ErrorKind::Unsupported => {
                    saved = Video::preset(Preset::Low);
                    message = "Incompatible settings version. Using Low.";
                }
                Err(_) => {
                    saved = Video::preset(Preset::Low);
                    message = "Unreadable settings. Using Low. Check settings.sav.";
                }
            }
        }
        Self {
            root,
            launch_override,
            saved,
            draft: saved,
            notice: message,
            message,
            ..default()
        }
    }

    fn revert(&mut self, active: &mut Graphics, message: &'static str) {
        active.active = self.saved;
        self.remaining = None;
        self.draft = self.saved;
        self.message = message;
    }

    pub(crate) fn open_menu(&mut self) {
        self.open = true;
        self.message = self.notice;
        self.selected = Setting::Preset;
        self.draft = self.saved;
    }

    fn act(&mut self, action: Action, graphics: &mut Graphics, adapter: Option<&RenderAdapter>) {
        if matches!(action, Action::Edit(..) | Action::Reset | Action::Defaults) {
            self.message = "";
        }
        match action {
            Action::Open => self.open_menu(),
            Action::Cancel => {
                self.draft = self.saved;
                self.open = false;
            }
            Action::Focus(row) => self.selected = row,
            Action::Edit(row, step) => {
                self.selected = row;
                row.edit(&mut self.draft, step);
            }
            Action::Reset => self.selected.edit(&mut self.draft, 0),
            Action::Defaults => self.draft = Video::default(),
            Action::Apply => {
                let effective = render::supported(self.draft, adapter);
                if !self.launch_override && effective == self.saved {
                    self.message = if self.draft == self.saved {
                        "No changes to apply."
                    } else {
                        fallback(self.draft, effective)
                    };
                    return;
                }
                self.message = fallback(self.draft, effective);
                self.remaining = Some(15.);
                graphics.active = effective;
            }
            Action::Revert => self.revert(graphics, "Previous settings restored."),
            Action::Keep => {
                if let Some(root) = &self.root
                    && let Err(e) = video::save(root, graphics.active)
                {
                    let message = match e.kind() {
                        io::ErrorKind::InvalidData | io::ErrorKind::UnexpectedEof => {
                            "Save failed. Repair settings.sav. Changes reverted."
                        }
                        io::ErrorKind::Unsupported => {
                            "Incompatible settings version. Changes reverted."
                        }
                        _ => "Save failed. Check disk access. Changes reverted.",
                    };
                    self.revert(graphics, message);
                    return;
                }
                self.launch_override = false;
                self.notice = "";
                self.saved = graphics.active;
                self.draft = self.saved;
                self.remaining = None;
                self.open = false;
                self.message = "";
            }
        }
    }
}

fn fallback(request: Video, actual: Video) -> &'static str {
    if request.aa != actual.aa {
        "4× MSAA unavailable. Using FXAA."
    } else if request.hdr != actual.hdr {
        "HDR processing unavailable. Using standard color."
    } else if request.shadow_size != actual.shadow_size {
        "Shadow map reduced to the device limit."
    } else {
        ""
    }
}

pub(crate) fn initialize(
    mut panel: ResMut<Panel>,
    mut graphics: ResMut<Graphics>,
    adapter: Option<Res<RenderAdapter>>,
) {
    let active = render::supported(panel.saved, adapter.as_deref());
    if active != panel.saved {
        panel.notice = fallback(panel.saved, active);
        panel.message = panel.notice;
        panel.saved = active;
        panel.draft = active;
    }
    graphics.active = active;
}

#[derive(bevy::ecs::system::SystemParam)]
pub(crate) struct Input<'w, 's> {
    keys: Res<'w, ButtonInput<KeyCode>>,
    buttons: Query<'w, 's, (&'static Interaction, &'static Action), Changed<Interaction>>,
    window: Single<'w, &'static Window>,
    focus: EventReader<'w, 's, WindowFocused>,
    time: Res<'w, Time<Real>>,
}

pub(crate) fn interact(
    session: Res<Session>,
    mut panel: ResMut<Panel>,
    mut graphics: ResMut<Graphics>,
    adapter: Option<Res<RenderAdapter>>,
    mut input: Input,
) {
    use KeyCode::*;
    let lost = input.focus.read().any(|event| !event.focused);
    if !session.paused
        || session.save_menu
        || session.controls_menu
        || session.audio_menu.is_some()
        || (session.title && !panel.open)
    {
        return;
    }
    if session.background || (input.window.visible && (!input.window.focused || lost)) {
        if panel.remaining.is_some() {
            panel.revert(&mut graphics, "Preview cancelled on focus loss.");
        }
        return;
    }
    if let Some(seconds) = panel.remaining {
        let left = seconds - input.time.delta_secs();
        if left <= 0. {
            panel.revert(
                &mut graphics,
                "Preview timed out. Previous settings restored.",
            );
            return;
        }
        panel.remaining = Some(left);
    }
    let key = |code| input.keys.just_pressed(code);
    let pressed = input
        .buttons
        .iter()
        .find_map(|(state, action)| (*state == Interaction::Pressed).then_some(*action));
    let action = if !panel.open {
        (key(KeyG) || pressed == Some(Action::Open)).then_some(Action::Open)
    } else if panel.remaining.is_some() {
        if key(Escape) {
            Some(Action::Revert)
        } else if key(Enter) {
            Some(Action::Keep)
        } else {
            pressed.filter(|a| matches!(a, Action::Keep | Action::Revert))
        }
    } else {
        let row = panel.selected;
        [
            (Escape, Action::Cancel),
            (Enter, Action::Apply),
            (ArrowUp, Action::Focus(cycle(row, &Setting::ROWS, -1))),
            (ArrowDown, Action::Focus(cycle(row, &Setting::ROWS, 1))),
            (ArrowLeft, Action::Edit(row, -1)),
            (ArrowRight, Action::Edit(row, 1)),
            (KeyR, Action::Reset),
            (Backspace, Action::Defaults),
        ]
        .into_iter()
        .find_map(|(k, a)| key(k).then_some(a))
        .or_else(|| pressed.filter(|a| !matches!(a, Action::Open | Action::Keep | Action::Revert)))
    };
    if let Some(action) = action {
        panel.act(action, &mut graphics, adapter.as_deref());
    }
}
