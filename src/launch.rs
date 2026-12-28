//! An ordinary launch waits for an explicit choice. Test tools, tours and
//! commands that select a world keep their direct path into the valley.
pub(crate) mod audio;
mod controls;
mod pause;
mod view;

use crate::{
    Session, graphics,
    shift::{
        Gameplay,
        saves::launch::{Gateway, Phase, Request, SlotInfo},
    },
};
use bevy::prelude::*;

#[derive(SystemSet, Debug, Clone, Copy, Hash, Eq, PartialEq)]
pub(crate) struct Input;

#[derive(Resource, Default, PartialEq)]
#[cfg_attr(feature = "dev-mcp", derive(serde::Serialize))]
pub(crate) struct Presentation {
    pub(crate) visible: bool,
    heading: String,
    detail: String,
    #[cfg_attr(feature = "dev-mcp", serde(rename = "rows"))]
    choices: Vec<Row>,
    selected: usize,
    note: String,
}

#[derive(PartialEq)]
#[cfg_attr(feature = "dev-mcp", derive(serde::Serialize))]
struct Row {
    name: String,
    detail: String,
    enabled: bool,
}

impl Row {
    fn new(name: &str, detail: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            detail: detail.into(),
            enabled: true,
        }
    }

    fn available(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }
}

#[derive(Default, Clone, Copy, PartialEq, Eq, Debug)]
enum Page {
    #[default]
    Home,
    Load,
    Valley,
    Manual(u8),
    Confirm {
        slot: u8,
        layout: u8,
    },
    Backup(u8),
    Settings,
    Graphics,
    Audio,
    Quit,
}

#[derive(Resource, Default)]
struct Navigation {
    page: Page,
    selected: usize,
    pointer: Option<Vec2>,
}

const TOUR: usize = 3;
const SETTINGS: usize = if cfg!(feature = "machine-tour") { 4 } else { 3 };
const QUIT: usize = SETTINGS + 1;

const MANUAL: [u8; 3] = [1, 2, 3];
const SLOTS: [u8; 4] = [1, 2, 3, 0];

pub(super) fn requested(test: bool, tour: bool, remote: bool, layout: Option<u8>) -> bool {
    if remote {
        return std::env::args_os().any(|v| v == "--mcp-title");
    }
    !test && !tour && layout.is_none()
}

pub(super) fn install(app: &mut App, title: bool) {
    app.init_resource::<Presentation>()
        .add_systems(PostStartup, (view::setup, audio::setup))
        .add_systems(
            Update,
            (
                pause::navigate.run_if(|s: Res<Session>| s.save_menu),
                controls::navigate.run_if(|s: Res<Session>| s.controls_menu),
                audio::interact.run_if(|s: Res<Session>| s.audio_menu.is_some()),
            )
                .in_set(Input)
                .after(graphics::interact)
                .before(crate::camera),
        )
        .add_systems(Update, (view::paint, audio::paint).after(Input));
    if !title {
        return;
    }
    {
        let mut session = app.world_mut().resource_mut::<Session>();
        session.title = true;
        session.paused = true;
    }
    app.init_resource::<Gateway>()
        .init_resource::<Navigation>()
        .configure_sets(Update, Gameplay.run_if(not(resource_exists::<Gateway>)))
        .add_systems(
            Update,
            navigate
                .in_set(Input)
                .after(graphics::interact)
                .after(audio::interact)
                .before(crate::camera)
                .run_if(resource_exists::<Gateway>),
        )
        .add_systems(Last, enter.run_if(resource_exists::<Gateway>));
}

pub(super) fn vista() -> Transform {
    Transform::from_xyz(-4., 5.2, 6.).looking_at(Vec3::new(4., 1., -14.), Vec3::Y)
}

fn label(slot: u8) -> &'static str {
    match slot {
        1 => "Slot 1",
        2 => "Slot 2",
        3 => "Slot 3",
        _ => "Autosave",
    }
}

fn saved(info: &SlotInfo) -> String {
    let age = info
        .modified
        .and_then(|t| t.elapsed().ok())
        .map(|age| age.as_secs() / 60);
    let time = match age {
        Some(0) => "Just now".into(),
        Some(m @ 1..=59) => format!("{m} min ago"),
        Some(m @ 60..=1439) => format!("{} h ago", m / 60),
        Some(m) => format!("{} d ago", m / 1440),
        None => "Date unknown".into(),
    };
    if info.backup != 0 {
        format!("Backup  ·  {time}")
    } else {
        time
    }
}

fn newest(gate: &Gateway) -> Option<u8> {
    SLOTS
        .into_iter()
        .rev()
        .filter_map(|slot| {
            gate.slots[slot as usize]
                .as_ref()
                .ok()?
                .as_ref()
                .map(|s| (slot, s))
        })
        .max_by_key(|(_, info)| info.modified)
        .map(|(slot, _)| slot)
}

fn empty_manual(gate: &Gateway) -> Option<u8> {
    MANUAL
        .into_iter()
        .find(|&slot| matches!(gate.slots[slot as usize], Ok(None)))
}

fn slot_row(gate: &Gateway, slot: u8, creating: bool) -> Row {
    let title = label(slot);
    match &gate.slots[slot as usize] {
        Ok(Some(info)) => Row::new(title, saved(info)),
        Ok(None) => Row::new(title, "Empty").available(creating),
        Err(_) => Row::new(title, "Cannot read this slot").available(false),
    }
}

fn back() -> Row {
    Row::new("Back", "Return without changing anything")
}

impl Navigation {
    fn go(&mut self, page: Page, selected: usize) {
        self.page = page;
        self.selected = selected;
    }

    fn home(&mut self, gate: &Gateway) {
        self.go(Page::Home, usize::from(newest(gate).is_none()));
    }

    fn choose_slot(&mut self, gate: &mut Gateway, layout: u8) {
        if let Some(slot) = empty_manual(gate) {
            self.choose_world(gate, slot, layout);
        } else {
            self.go(Page::Manual(layout), 3);
        }
    }

    fn choose_world(&mut self, gate: &mut Gateway, slot: u8, layout: u8) {
        if matches!(gate.slots[slot as usize], Ok(None)) && matches!(gate.slots[0], Ok(None)) {
            gate.request = Some(Request::New(slot, layout));
        } else {
            self.go(Page::Confirm { slot, layout }, 1);
        }
    }

    fn back(&mut self, gate: &mut Gateway) {
        match self.page {
            Page::Home if gate.tour => {
                gate.request = Some(Request::TourProfile(false));
                self.go(Page::Home, TOUR);
            }
            Page::Home => return,
            Page::Backup(_) => {
                gate.request = Some(Request::Cancel);
                self.go(Page::Load, 4);
            }
            Page::Manual(_) if gate.tour => self.go(Page::Home, 1),
            Page::Manual(layout) => self.go(Page::Valley, layout as usize),
            Page::Confirm { slot, layout } if empty_manual(gate).is_none() => {
                self.go(Page::Manual(layout), usize::from(slot - 1));
            }
            Page::Confirm { .. } if gate.tour => self.go(Page::Home, 1),
            Page::Confirm { layout, .. } => self.go(Page::Valley, layout as usize),
            Page::Load => self.go(Page::Home, 2),
            Page::Valley => self.go(Page::Home, 1),
            Page::Settings => self.go(Page::Home, SETTINGS),
            Page::Graphics => self.go(Page::Settings, 0),
            Page::Audio => self.go(Page::Settings, 1),
            Page::Quit => self.go(Page::Home, QUIT),
        }
        gate.error.clear();
    }

    fn activate(&mut self, gate: &mut Gateway) -> bool {
        let index = self.selected;
        gate.error.clear();
        match (self.page, index) {
            (Page::Home, 0) => gate.request = newest(gate).map(Request::Load),
            (Page::Home, 1) if gate.tour => self.choose_slot(gate, 0),
            (Page::Home, 1) => self.go(Page::Valley, 0),
            (Page::Home, 2) => {
                gate.phase = Phase::Scanning;
                let selected = newest(gate)
                    .and_then(|id| SLOTS.iter().position(|&s| s == id))
                    .unwrap_or(SLOTS.len());
                self.go(Page::Load, selected);
            }
            (Page::Home, _) if gate.tour => self.back(gate),
            (Page::Home, TOUR) if cfg!(feature = "machine-tour") => {
                gate.request = Some(Request::TourProfile(true));
                // After the scan, disabled Continue falls through to Start fresh.
                self.go(Page::Home, 0);
            }
            (Page::Home, SETTINGS) => self.go(Page::Settings, 0),
            (Page::Home, QUIT) => self.go(Page::Quit, 1),
            (Page::Settings, 0) => self.go(Page::Graphics, 0),
            (Page::Settings, 1) => self.go(Page::Audio, 0),
            (Page::Valley, 0..=2) => self.choose_slot(gate, index as u8),
            (Page::Manual(layout), 0..=2) => self.choose_world(gate, MANUAL[index], layout),
            (Page::Load, 0..=3) => gate.request = Some(Request::Load(SLOTS[index])),
            (Page::Backup(_), 0) => gate.request = Some(Request::Recover),
            (Page::Confirm { slot, layout }, 0) => gate.request = Some(Request::New(slot, layout)),
            (Page::Quit, 0) => return true,
            _ => self.back(gate),
        }
        false
    }
}

impl Presentation {
    fn menu(
        heading: &str,
        detail: impl Into<String>,
        rows: Vec<Row>,
        note: impl Into<String>,
    ) -> Self {
        Self {
            visible: true,
            heading: heading.into(),
            detail: detail.into(),
            choices: rows,
            note: note.into(),
            selected: 0,
        }
    }

    fn describe(nav: &Navigation, gate: &Gateway) -> Self {
        let mut menu = match nav.page {
            Page::Home => {
                let recent = newest(gate);
                let summary = recent
                    .map(|slot| {
                        let row = slot_row(gate, slot, false);
                        format!("{}  ·  {}", row.name, row.detail)
                    })
                    .unwrap_or_else(|| {
                        if gate.slots.iter().any(Result::is_err) {
                            "Some saves cannot be read".into()
                        } else if gate.tour {
                            "No saved tour yet".into()
                        } else {
                            "No saved shift yet".into()
                        }
                    });
                let can_load = recent.is_some() || gate.slots.iter().any(Result::is_err);
                if gate.tour {
                    Self::menu(
                        "Machine tour",
                        "Explore 21 station types in a working factory. Press J to find a machine.",
                        vec![
                            Row::new("Continue tour", summary).available(recent.is_some()),
                            Row::new("Start fresh tour", "Explore a fully stocked workshop"),
                            Row::new("Load tour", "Choose a saved tour").available(can_load),
                            Row::new("Back", "Return to First Plate"),
                        ],
                        "Tour saves are separate. Your First Plate workshop stays untouched.",
                    )
                } else {
                    let mut rows = vec![
                        Row::new("Continue", summary).available(recent.is_some()),
                        Row::new("New shift", "Set up a workshop by the river"),
                        Row::new("Load shift", "Choose a save or recover a backup")
                            .available(can_load),
                        Row::new("Settings", "Graphics and audio"),
                        Row::new("Quit", "Exit to desktop"),
                    ];
                    if cfg!(feature = "machine-tour") {
                        rows.insert(
                            TOUR,
                            Row::new("Machine tour", "Try every machine in a working factory"),
                        );
                    }
                    Self::menu(
                        if cfg!(feature = "first-plate-demo") {
                            "First Plate Demo"
                        } else {
                            "River Valley"
                        },
                        if cfg!(feature = "first-plate-demo") {
                            "Turn steam into electricity and press your first steel plate. Keep building after the trial."
                        } else {
                            "3 manual slots  ·  Autosave every 5 minutes"
                        },
                        rows,
                        if cfg!(feature = "first-plate-demo") {
                            "Demo saves stay here and do not carry over to the full game."
                        } else if recent.is_some() {
                            "Continue opens the most recent save."
                        } else {
                            "Gather stone and wood to build your first steam workshop."
                        },
                    )
                }
            }
            Page::Valley => Self::menu(
                "New shift",
                if cfg!(feature = "first-plate-demo") {
                    "Choose a valley. The demo and full game use separate saves."
                } else {
                    "Choose a starting valley."
                },
                vec![
                    Row::new("Valley 1", "Iron to the east  ·  Coal to the west"),
                    Row::new("Valley 2", "Iron and coal to the west"),
                    Row::new("Valley 3", "Iron to the east  ·  Tin to the west"),
                    back(),
                ],
                empty_manual(gate).map_or_else(
                    || "Choose a save slot next.".to_string(),
                    |s| {
                        format!(
                            "{} is free. Press F6 in the valley to save your shift.",
                            label(s)
                        )
                    },
                ),
            ),
            Page::Load | Page::Manual(_) => {
                let new = matches!(nav.page, Page::Manual(_));
                let order: &[u8] = if new { &MANUAL } else { &SLOTS };
                let rows = order
                    .iter()
                    .map(|&slot| slot_row(gate, slot, new))
                    .chain([back()])
                    .collect();
                if new {
                    Self::menu(
                        if gate.tour {
                            "Choose a tour slot"
                        } else {
                            "Choose a slot"
                        },
                        "No free manual slots.",
                        rows,
                        "You can review the choice before starting.",
                    )
                } else {
                    Self::menu(
                        if gate.tour { "Load tour" } else { "Load shift" },
                        "Choose a saved workshop.",
                        rows,
                        "The game checks the save before opening it.",
                    )
                }
            }
            Page::Confirm { slot, layout } => {
                let manual = !matches!(gate.slots[slot as usize], Ok(None));
                let auto = !matches!(gate.slots[0], Ok(None));
                let warning = match (manual, auto) {
                    (true, true) if gate.tour => format!("F6 replaces tour {}. The next autosave replaces tour Auto.",label(slot)),
                    (true, false) if gate.tour => format!("F6 replaces tour {}. First Plate saves stay separate.",label(slot)),
                    (false, _) if gate.tour => "The next tour autosave replaces tour Auto. First Plate saves stay separate.".into(),
                    (true, true) => format!(
                        "F6 replaces {}. The next autosave replaces the shared autosave.",
                        label(slot)
                    ),
                    (true, false) => format!(
                        "Pressing F6 in the new valley replaces the save in {}.",
                        label(slot)
                    ),
                    (false, _) => "The next automatic save replaces the shared autosave.".into(),
                };
                Self::menu(
                    if gate.tour {
                        "Start a fresh tour?"
                    } else {
                        "Start a new shift?"
                    },
                    format!(
                        "{}  ·  {}",
                        if gate.tour {
                            "Machine tour".into()
                        } else {
                            format!("Valley {}", layout + 1)
                        },
                        label(slot)
                    ),
                    vec![
                        Row::new(
                            "Start anyway",
                            if gate.tour {
                                "Start with the original machines and stock"
                            } else {
                                "Begin with an empty pack"
                            },
                        ),
                        back(),
                    ],
                    warning,
                )
            }
            Page::Backup(n) => Self::menu(
                "Restore backup?",
                "The main save is missing or damaged.",
                vec![Row::new("Use backup", format!("Open backup {n}")), back()],
                "The original files stay in place. Save to another slot to keep a copy.",
            ),
            Page::Settings => Self::menu(
                "Settings",
                "Saved for all valleys on this PC.",
                vec![
                    Row::new("Graphics", "Adjust display and performance"),
                    Row::new("Audio", "Set the master volume and individual effects"),
                    back(),
                ],
                "To change movement keys during a shift, press Esc and choose Controls.",
            ),
            Page::Quit => Self::menu(
                &format!("Quit {}?", crate::brand::NAME),
                "Exit to desktop.",
                vec![Row::new("Quit", "Close the game"), back()],
                "Your saves will stay on this PC.",
            ),
            Page::Graphics | Page::Audio => return Self::default(),
        };
        if !gate.error.is_empty() {
            menu.note = gate.error.chars().take(86).collect();
        }
        menu.selected = nav.selected;
        menu
    }
}

#[derive(bevy::ecs::system::SystemParam)]
struct MenuInput<'w, 's> {
    clock: Res<'w, Time<Real>>,
    keys: Res<'w, ButtonInput<KeyCode>>,
    buttons: Res<'w, ButtonInput<MouseButton>>,
    window: Single<'w, &'static Window>,
    rows: Query<'w, 's, (&'static view::Choice, &'static Interaction)>,
}

enum Intent {
    Back,
    Select(usize),
    Activate(usize),
    None,
}

impl MenuInput<'_, '_> {
    fn intent(&self, menu: &Presentation, last: Option<Vec2>) -> Intent {
        use KeyCode::*;
        if self.keys.just_pressed(Escape) {
            return Intent::Back;
        }
        let enabled = |i: usize| menu.choices.get(i).is_some_and(|r| r.enabled);
        let mut selected = menu.selected;
        let moved = self.window.cursor_position() != last;
        for (row, interaction) in &self.rows {
            if *interaction != Interaction::None && enabled(row.0) {
                if *interaction == Interaction::Pressed
                    && self.buttons.just_pressed(MouseButton::Left)
                {
                    return Intent::Activate(row.0);
                }
                if moved {
                    selected = row.0;
                }
                break;
            }
        }
        if self.keys.just_pressed(ArrowUp) || self.keys.just_pressed(ArrowDown) {
            let len = menu.choices.len();
            for _ in 0..len {
                selected = (selected
                    + if self.keys.just_pressed(ArrowDown) {
                        1
                    } else {
                        len - 1
                    })
                    % len;
                if enabled(selected) {
                    break;
                }
            }
        } else if self.keys.any_just_pressed([Enter, NumpadEnter]) && enabled(selected) {
            return Intent::Activate(selected);
        }
        if selected != menu.selected {
            Intent::Select(selected)
        } else {
            Intent::None
        }
    }
}

fn navigate(
    mut nav: ResMut<Navigation>,
    mut gate: ResMut<Gateway>,
    mut menu: ResMut<Presentation>,
    mut panel: ResMut<graphics::Panel>,
    mut session: ResMut<Session>,
    input: MenuInput,
    mut exit: EventWriter<AppExit>,
) {
    if matches!(
        gate.phase,
        Phase::Loading | Phase::Entering | Phase::Scanning
    ) || gate.request.is_some()
    {
        let message = match gate.phase {
            Phase::Loading => "Checking your save…",
            Phase::Entering => "Entering the valley…",
            _ => "Checking save slots…",
        };
        if menu.note != message {
            menu.note = message.into();
        }
        return;
    }
    // Entering a new screen never activates the button below a held pointer.
    let changed_page = match gate.phase {
        Phase::Recovery(n) if nav.page != Page::Backup(n) => {
            nav.go(Page::Backup(n), 1);
            true
        }
        Phase::Ready if matches!(nav.page, Page::Graphics | Page::Audio) => {
            if panel.open || session.audio_menu.is_some() {
                return;
            }
            nav.back(&mut gate);
            true
        }
        Phase::Ready if matches!(nav.page, Page::Backup(_)) => {
            nav.go(Page::Load, 4);
            true
        }
        _ if !menu.visible => {
            nav.home(&gate);
            true
        }
        _ => false,
    };
    if changed_page || gate.is_changed() {
        if !gate.error.is_empty() && matches!(nav.page, Page::Confirm { .. }) {
            nav.selected = 1;
        }
        let mut page = Presentation::describe(&nav, &gate);
        if !page.choices.get(page.selected).is_some_and(|r| r.enabled)
            && let Some(i) = page.choices.iter().position(|r| r.enabled)
        {
            nav.selected = i;
            page.selected = i;
        }
        menu.set_if_neq(page);
    }
    let intent = if session.background || changed_page {
        Intent::None
    } else {
        input.intent(&menu, nav.pointer)
    };
    if nav.pointer != input.window.cursor_position() {
        nav.pointer = input.window.cursor_position();
    }
    match intent {
        Intent::Back => nav.back(&mut gate),
        Intent::Select(i) => nav.selected = i,
        Intent::Activate(i) => {
            nav.selected = i;
            if nav.activate(&mut gate) {
                exit.write(AppExit::Success);
            }
            match nav.page {
                Page::Graphics => panel.open_menu(),
                Page::Audio => session.open_audio(),
                _ => {}
            }
        }
        Intent::None => {}
    }
    if nav.is_changed() || gate.is_changed() {
        menu.set_if_neq(Presentation::describe(&nav, &gate));
    }
}

// Last keeps Update's input and simulation gates in place for the whole
// frame. An activating click must be released before entering the valley.
fn enter(
    gate: Res<Gateway>,
    mut session: ResMut<Session>,
    keys: Res<ButtonInput<KeyCode>>,
    buttons: Res<ButtonInput<MouseButton>>,
    mut menu: ResMut<Presentation>,
    mut commands: Commands,
) {
    if gate.phase != Phase::Entering
        || session.background
        || keys.any_pressed([KeyCode::Enter, KeyCode::NumpadEnter])
        || buttons.get_pressed().next().is_some()
    {
        return;
    }
    menu.visible = false;
    session.title = false;
    session.paused = false;
    commands.remove_resource::<Gateway>();
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, SystemTime};

    fn file(time: u64) -> Result<Option<SlotInfo>, String> {
        Ok(Some(SlotInfo {
            modified: Some(SystemTime::UNIX_EPOCH + Duration::from_secs(time)),
            bytes: 123,
            backup: 0,
        }))
    }

    #[test]
    fn unreadable_profiles_offer_inspection_without_claiming_they_are_empty() {
        let mut gate = Gateway::default();
        gate.slots[1] = Err("Cannot read".into());
        let mut nav = Navigation::default();
        nav.home(&gate);
        let home = Presentation::describe(&nav, &gate);
        assert_eq!(home.selected, 1);
        assert!(!home.choices[0].enabled);
        assert!(home.choices[0].detail.contains("cannot be read"));
        assert!(home.choices[2].enabled);
    }

    #[test]
    fn newest_is_stable_and_never_loads_an_unreadable_slot() {
        let mut gate = Gateway {
            slots: [file(11), file(10), Err("Access denied".into()), file(10)],
            ..default()
        };
        let mut nav = Navigation::default();
        assert_eq!(newest(&gate), Some(0));
        assert_eq!(empty_manual(&gate), None);
        nav.selected = 2;
        nav.activate(&mut gate);
        assert_eq!(nav.page, Page::Load);
        assert_eq!(nav.selected, 3);
        assert!(!Presentation::describe(&nav, &gate).choices[1].enabled);
        gate.slots[1] = file(11);
        assert_eq!(newest(&gate), Some(1));
        nav.home(&gate);
        nav.activate(&mut gate);
        assert!(matches!(gate.request, Some(Request::Load(1))));
    }

    #[test]
    fn fresh_shift_needs_explicit_consent_if_auto_is_at_risk() {
        let mut gate = Gateway {
            slots: [file(14), file(13), Ok(None), Ok(None)],
            ..default()
        };
        let mut nav = Navigation::default();
        nav.go(Page::Valley, 2);
        nav.activate(&mut gate);
        assert_eq!(nav.page, Page::Confirm { slot: 2, layout: 2 });
        assert_eq!(nav.selected, 1);
        assert!(gate.request.is_none());
        assert!(
            Presentation::describe(&nav, &gate)
                .note
                .contains("autosave")
        );
        nav.activate(&mut gate);
        assert_eq!(nav.page, Page::Valley);
        assert!(gate.request.is_none());
        nav.activate(&mut gate);
        nav.selected = 0;
        nav.activate(&mut gate);
        assert!(matches!(gate.request, Some(Request::New(2, 2))));
    }

    #[test]
    fn unreadable_files_and_backups_never_count_as_empty() {
        let mut gate = Gateway {
            slots: [Ok(None), Err("Unreadable".into()), file(14), Ok(None)],
            ..default()
        };
        gate.slots[2].as_mut().unwrap().as_mut().unwrap().backup = 2;
        let mut nav = Navigation::default();
        nav.home(&gate);
        assert!(
            Presentation::describe(&nav, &gate).choices[0]
                .detail
                .contains("Backup")
        );
        nav.go(Page::Valley, 1);
        nav.activate(&mut gate);
        assert!(matches!(gate.request, Some(Request::New(3, 1))));
    }

    #[test]
    fn only_the_friends_build_offers_the_tour() {
        let mut gate = Gateway::default();
        let mut nav = Navigation::default();
        nav.home(&gate);
        let home = Presentation::describe(&nav, &gate);
        assert_eq!(home.choices.len(), QUIT + 1);
        nav.selected = TOUR;
        nav.activate(&mut gate);
        if cfg!(feature = "machine-tour") {
            assert!(matches!(gate.request, Some(Request::TourProfile(true))));
        } else {
            assert_eq!(nav.page, Page::Settings);
            assert!(gate.request.is_none());
        }
    }

    #[test]
    fn fresh_tour_checks_its_own_autosave_and_defaults_to_cancel() {
        let mut gate = Gateway {
            tour: true,
            slots: [file(14), file(13), Ok(None), Ok(None)],
            ..default()
        };
        let mut nav = Navigation::default();
        nav.go(Page::Home, 1);
        nav.activate(&mut gate);
        assert_eq!(nav.page, Page::Confirm { slot: 2, layout: 0 });
        assert_eq!(nav.selected, 1);
        assert!(gate.request.is_none());
        nav.activate(&mut gate);
        assert_eq!(nav.page, Page::Home);
        assert!(gate.request.is_none());
        nav.back(&mut gate);
        assert!(matches!(gate.request, Some(Request::TourProfile(false))));
        assert_eq!(nav.selected, TOUR);
    }

    #[test]
    fn direct_modes_skip_the_menu() {
        assert!(!requested(true, false, false, None));
        assert!(!requested(false, true, false, None));
        assert!(!requested(false, false, false, Some(0)));
        assert!(requested(false, false, false, None));
    }
}
