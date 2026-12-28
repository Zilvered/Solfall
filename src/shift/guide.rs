//! Optional guidance through the first shift. All values come from the live valley.
mod compass;
mod industry;
mod navigation;
mod order;
mod panel;
pub(super) mod receipt;
mod steps;
mod tour;
pub(super) use steps::batch_target;
#[cfg(test)]
mod tests;

use super::{Field, Gameplay, Player, Session, Target, Valley};
use bevy::prelude::*;
use solfall_sim::{Id, Item, StationKind};

pub(super) fn trial_underway(field: &Field) -> bool {
    steps::trial_in_shop(&field.works.factory) || receipt::pile(field).is_some()
}

pub(super) fn steam_objective(field: &Field) -> String {
    steps::steam_objective(field)
}

pub(super) fn trial_objective(field: &Field) -> String {
    let action = steps::trial_action(field);
    if field.works.factory.progress.paired_ingots() == 1 {
        format!("1/2 collected · {action}")
    } else {
        action
    }
}

pub(super) fn industry_objective(field: &Field) -> String {
    industry::objective(field)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Destination {
    Resource(Item),
    DroppedCopper,
    Station(StationKind),
    Unit(Id),
}

#[derive(Debug, Clone, PartialEq)]
struct Fix {
    name: String,
    position: Vec3,
    meters: f32,
    turn: f32,
    bearing: &'static str,
    pitch: f32,
    target: Target,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Cost {
    item: Item,
    have: u32,
    need: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Entry {
    title: &'static str,
    action: String,
    detail: String,
    costs: Vec<Cost>,
    targets: Vec<Destination>,
    done: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Chapter {
    #[default]
    Workshop,
    Industry,
}

#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Choice {
    Chapter(Chapter),
    Select(usize),
    Prev,
    Next,
    Goal,
    Follow,
    Track,
    Clear,
    Close,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Instruction {
    pub(super) heading: String,
    pub(super) action: String,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct WorkshopRecord {
    pressed: u64,
    stations: usize,
    connections: usize,
}

#[derive(Resource, Default)]
pub(crate) struct Guide {
    record: Option<WorkshopRecord>,
    tour: bool,
    live: Option<tour::Card>,
    pub(crate) open: bool,
    chapter: Chapter,
    industry_unlocked: bool,
    entries: Vec<Entry>,
    selected: usize,
    goal: usize,
    focus: usize,
    preview: Option<Fix>,
    pin: Option<Destination>,
    // Only a deliberate Track action sets a compass destination.
    following: Option<std::sync::Arc<Instruction>>,
    route: Option<Fix>,
    tutorial_off: bool,
    show_steps: bool,
    pub(super) show_compass: bool,
    aimed: bool,
    click: Option<Choice>,
    opening: bool,
    closing: bool,
}

pub(super) fn install(app: &mut App) {
    app.init_resource::<Guide>();
    panel::install(app);
    compass::install(app);
}

impl Guide {
    pub(super) fn owns_input(&self) -> bool {
        self.open || self.closing
    }

    fn destination(&self) -> Option<Destination> {
        self.entries
            .get(self.selected)?
            .targets
            .get(self.focus)
            .copied()
    }

    fn select(&mut self, index: usize) {
        if index < self.entries.len() {
            self.selected = index;
            self.focus = 0;
        }
    }

    fn close(&mut self) {
        self.open = false;
        self.opening = false;
        self.closing = true;
        self.click = None;
        self.preview = None;
    }

    fn current_chapter(&self) -> Chapter {
        if self.industry_unlocked {
            Chapter::Industry
        } else {
            Chapter::Workshop
        }
    }

    fn open_chapter(&mut self, chapter: Chapter) {
        if chapter == Chapter::Industry && !self.industry_unlocked {
            return;
        }
        if self.tour {
            self.selected = 0;
            self.focus = 0;
        }
        self.chapter = chapter;
        self.opening = true;
        self.preview = None;
    }

    fn choose(&mut self, choice: Choice) {
        match choice {
            Choice::Select(index) => self.select(index),
            Choice::Chapter(chapter) => self.open_chapter(chapter),
            Choice::Goal if self.tour => self.open_chapter(Chapter::Workshop),
            Choice::Goal => self.open_chapter(self.current_chapter()),
            Choice::Prev | Choice::Next => {
                let Some(entry) = self.entries.get(self.selected) else {
                    return;
                };
                let n = entry.targets.len().max(1);
                let step = if choice == Choice::Next { 1 } else { n - 1 };
                self.focus = (self.focus + step) % n;
            }
            Choice::Follow if self.tour => {
                if self.selected + 1 < self.entries.len() {
                    self.select(self.selected + 1);
                } else {
                    self.open_chapter(match self.chapter {
                        Chapter::Workshop => Chapter::Industry,
                        Chapter::Industry => Chapter::Workshop,
                    });
                }
            }
            Choice::Follow => {
                if !self.industry_unlocked && !self.tutorial_off {
                    self.route = None;
                    self.pin = None;
                    self.following = Some(default());
                    self.close();
                }
            }
            Choice::Clear => {
                self.following = None;
                self.pin = None;
                self.route = None;
            }
            Choice::Track => {
                if self.preview.is_some()
                    && let Some(pin) = self.destination()
                {
                    self.following = None;
                    self.pin = Some(pin);
                    self.route = self.preview.take();
                    self.close();
                }
            }
            Choice::Close => self.close(),
        }
    }

    fn keyboard(&self, keys: &ButtonInput<KeyCode>) -> Option<Choice> {
        use KeyCode::*;
        let count = self.entries.len().max(1);
        if keys.any_just_pressed([KeyJ, Escape]) {
            Some(Choice::Close)
        } else if keys.just_pressed(PageUp) {
            Some(Choice::Chapter(Chapter::Workshop))
        } else if keys.just_pressed(PageDown) {
            Some(Choice::Chapter(Chapter::Industry))
        } else if keys.just_pressed(Home) {
            Some(Choice::Goal)
        } else if keys.just_pressed(ArrowDown) {
            Some(Choice::Select((self.selected + 1) % count))
        } else if keys.just_pressed(ArrowUp) {
            Some(Choice::Select((self.selected + count - 1) % count))
        } else if keys.just_pressed(ArrowLeft) {
            Some(Choice::Prev)
        } else if keys.just_pressed(ArrowRight) {
            Some(Choice::Next)
        } else if keys.just_pressed(KeyT) {
            Some(Choice::Follow)
        } else if keys.just_pressed(Backspace) {
            Some(Choice::Clear)
        } else if keys.any_just_pressed([Enter, NumpadEnter]) {
            Some(Choice::Track)
        } else {
            None
        }
    }

    pub(super) fn instruction(&self) -> Option<std::sync::Arc<Instruction>> {
        if self.show_steps {
            self.following.clone()
        } else {
            None
        }
    }

    fn rebuild(&mut self, field: &Field) {
        let old_target = self.destination();
        let f = &field.works.factory;
        self.record =
            (self.chapter == Chapter::Industry && f.is_demo() && f.progress.electric_plates > 0)
                .then_some(WorkshopRecord {
                    pressed: f.progress.electric_plates,
                    stations: f.stations.len(),
                    connections: f.links.len(),
                });
        if self.tour {
            self.entries = tour::entries(field, self.chapter);
            self.goal = 0;
        } else {
            self.entries = match self.chapter {
                Chapter::Workshop => steps::entries(field),
                Chapter::Industry => industry::entries(field),
            };
            self.goal = match self.chapter {
                Chapter::Workshop => steps::goal(field, &self.entries),
                Chapter::Industry => self
                    .entries
                    .iter()
                    .position(|step| !step.done)
                    .unwrap_or(self.entries.len() - 1),
            };
        }
        let reset = self.opening && !self.tour;
        self.opening = false;
        if reset || self.selected >= self.entries.len() {
            self.select(self.goal);
        } else if let Some(entry) = self.entries.get(self.selected) {
            self.focus = entry
                .targets
                .iter()
                .position(|d| Some(*d) == old_target)
                .unwrap_or(0);
        }
    }
}

/// Runs inside the regular control pass so that mouse capture, movement, and
/// menu keys all see the same owner. Consume the closing frame as well.
pub(crate) fn input(
    guide: &mut ResMut<Guide>,
    keys: &ButtonInput<KeyCode>,
    field: Option<&Field>,
    allowed: bool,
) -> bool {
    use KeyCode::*;
    if guide.closing {
        guide.closing = false;
    }
    let checkpoint = keys.any_just_pressed([F6, F7, F9, F10]);
    if guide.open {
        if !allowed || checkpoint {
            guide.close();
        } else if let Some(choice) = guide.keyboard(keys).or(guide.click) {
            guide.click = None;
            guide.choose(choice);
        }
        return true;
    }
    if !allowed || checkpoint || !keys.just_pressed(KeyJ) {
        return false;
    }
    let Some(field) = field else { return false };
    if field.build.active() || field.workshop.objective().is_some() {
        return false;
    }
    guide.open = true;
    guide.tour = cfg!(feature = "machine-tour") && field.machine_tour;
    guide.industry_unlocked = guide.tour || field.works.factory.progress.copper_trial;
    if guide.tour {
        // Keep the last machine and example while the player walks over.
        guide.opening = true;
    } else {
        let chapter = guide.current_chapter();
        guide.open_chapter(chapter);
    }
    guide.click = None;
    true
}

#[derive(Default)]
pub(super) struct Refresh {
    restores: u64,
    book_tick: u64,
    route_tick: u64,
    route_feet: Vec3,
    last_pin: Option<Destination>,
    preview: Option<Destination>,
    revision: u64,
}

/// Run after saves and player actions. A loaded valley may reuse station and
/// resource IDs from the old world. Neither pins nor clicks cross that boundary.
pub(super) fn update(
    mut guide: ResMut<Guide>,
    mut last: Local<Refresh>,
    session: Res<Session>,
    player: Res<Player>,
    (field, valley): (Res<Field>, Res<Valley>),
    console: Res<solfall::console_view::ConsoleView>,
    saves: Option<Res<super::saves::Report>>,
) {
    let recovered = saves.as_ref().is_some_and(|s| s.recovery != 0);
    let restores = saves.as_ref().map_or(0, |s| s.restores);
    if restores != last.restores {
        *last = Refresh {
            restores,
            ..default()
        };
        *guide = Guide::default();
        return;
    }
    let blocked = session.pack || session.paused || console.is_open() || recovered;
    let tutorial_off = !session.tutorial;
    if guide.tutorial_off != tutorial_off {
        guide.tutorial_off = tutorial_off;
        if tutorial_off {
            guide.following = None;
        }
    }
    if blocked && guide.open {
        guide.close();
    }
    let exploring = !session.debug
        && !blocked
        && !guide.open
        && !field.build.active()
        && field.workshop.objective().is_none();
    let steps = session.tutorial && exploring;
    if guide.show_steps != steps {
        guide.show_steps = steps;
    }
    let tick = field.works.factory.ticks;
    let changed = last.revision != field.revision;
    if steps
        && guide.following.is_some()
        && (guide.closing || changed || tick.saturating_sub(last.book_tick) >= 10)
    {
        guide.following = steps::instruction(&field).map(Into::into);
        last.book_tick = tick;
        last.revision = field.revision;
    }
    let removed = guide.tour
        && matches!(guide.pin, Some(Destination::Unit(id)) if !field.works.factory.stations.contains_key(&id));
    if removed || (guide.pin == Some(Destination::DroppedCopper) && receipt::pile(&field).is_none())
    {
        guide.choose(Choice::Clear);
    }
    if guide.pin.is_none() {
        last.last_pin = None;
    }
    let show = guide.pin.is_some() && exploring;
    if show != guide.show_compass {
        guide.show_compass = show;
    }
    if !guide.open && !show {
        return;
    }
    last.revision = field.revision;
    if guide.open {
        let rebuild = guide.opening || changed || tick.saturating_sub(last.book_tick) >= 10;
        if rebuild {
            guide.rebuild(&field);
            last.book_tick = tick;
        }
        let next = guide.destination();
        if rebuild || next != last.preview {
            guide.preview = next.and_then(|d| navigation::locate(d, &field, &valley, &player));
            guide.live = guide.tour.then(|| tour::card(&field, next));
            last.preview = next;
        }
    }
    if let Some(pin) = guide.pin
        && show
    {
        let moved = player.motion.feet.distance_squared(last.route_feet) > 0.01;
        if last.last_pin != Some(pin)
            || guide.closing
            || changed
            || tick.saturating_sub(last.route_tick) >= if moved { 5 } else { 20 }
        {
            guide.route = navigation::locate(pin, &field, &valley, &player);
            last.last_pin = Some(pin);
            last.route_tick = tick;
            last.route_feet = player.motion.feet;
        }
        if let Some(fix) = guide.route.as_mut() {
            navigation::orient(fix, &player);
        }
        guide.aimed = guide.route.as_ref().is_some_and(|fix| {
            if pin == Destination::DroppedCopper {
                !matches!(field.target, Target::Station(_))
                    && super::hands::can_recover(player.motion.feet, fix.position)
            } else {
                fix.target == field.target
            }
        });
    }
}

#[cfg(feature = "dev-mcp")]
impl Guide {
    pub(crate) fn report(&self) -> serde_json::Value {
        use serde_json::json;
        let mark = |f: &Fix| {
            json!({
                "name":f.name, "position":f.position.to_array(), "meters":f.meters,
                "turn":f.turn, "pitch":f.pitch, "bearing":f.bearing
            })
        };
        let entry = self.entries.get(self.selected);
        let costs = entry
            .into_iter()
            .flat_map(|e| &e.costs)
            .map(|c| json!({"item":c.item.name(), "have":c.have, "need":c.need}))
            .collect::<Vec<_>>();
        json!({
            "tour": self.tour, "live": self.live.as_ref().map(|c|json!({"title":c.title,"status":c.status,"flow":c.flow})),
            "open": self.open, "selected": self.selected, "goal": self.goal,
            "chapter": match self.chapter { Chapter::Workshop => "Workshop", Chapter::Industry => "Industry" },
            "focus": self.focus, "title": entry.map(|e| e.title),
            "action": entry.map(|e| &e.action), "costs": costs,
            "detail": entry.map(|e| &e.detail), "done": entry.is_some_and(|e| e.done),
            "preview": self.preview.as_ref().map(mark), "route": self.route.as_ref().map(mark),
            "following": self.following.as_ref().map(|s| &s.action), "stepHeading": self.following.as_ref().map(|s| &s.heading), "tracked": self.pin.is_some(), "aimed": self.show_compass && self.aimed,
            "visible": self.show_compass
        })
    }
}
