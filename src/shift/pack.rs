//! A movable view of the factory inventory. No gesture owns or spends cargo.
mod catalog;
mod crusher;
pub(super) mod layout;
mod view;

use super::{Field, Session};
use bevy::input::keyboard::KeyboardInput;
use bevy::{prelude::*, ui::RelativeCursorPosition};
use catalog::Category;
use crusher::{Op, Snapshot};
use layout::{Layout, PAGE_SIZE};
use solfall::console_view::{ConsoleView, StationInput, Tab as StationTab};
use solfall_console::inventory::Quantity;
use solfall_sim::{Item, Recipe};

pub(super) use view::{refresh, setup};

#[derive(Default)]
pub(super) struct Pack {
    pub(super) layout: Layout,
    cursor: usize,
    filter: Category,
    search: String,
    typing: bool,
    uses: bool,
    grab: Option<Grab>,
    machine: Option<Snapshot>,
    pub(super) request: Option<StationInput>,
}

#[derive(Clone, Copy)]
struct Grab {
    slot: usize,
    item: Item,
    pointer: bool,
}

#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Action {
    Slot(usize),
    Shortcut(usize),
    Filter(Category),
    Search,
    Clear,
    Lock,
    Sort,
    Auto,
    Pin,
    Uses,
    Load,
    Collect,
    Pause,
    NextRecipe,
    Inventory,
    Routes,
    Close,
}

fn number(keys: &ButtonInput<KeyCode>) -> Option<usize> {
    use KeyCode::*;
    [
        Digit1, Digit2, Digit3, Digit4, Digit5, Digit6, Digit7, Digit8, Digit9, Digit0,
    ]
    .iter()
    .position(|k| keys.just_pressed(*k))
}

impl Field {
    pub fn cancel_pack_gesture(&mut self) -> bool {
        let p = &mut self.pack;
        if p.typing {
            p.typing = false;
            p.search.clear();
        } else if p.grab.take().is_none() {
            return false;
        }
        true
    }

    pub fn open_shortcut(&mut self, keys: &ButtonInput<KeyCode>) -> bool {
        if self.building() || keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]) {
            return false;
        }
        let Some(index) = number(keys) else {
            return false;
        };
        let Some(item) = self.pack.layout.shortcuts[index] else {
            return false;
        };
        self.pack.layout.reconcile(&self.works.factory.inventory);
        if self.pack.focus(item) {
            self.last_shortcut = Some((index, item));
            return true;
        }
        self.tell(Err(format!("{}   ·   None in pack", item.name())));
        false
    }
}

impl Pack {
    pub(super) fn focus_input(&mut self, factory: &solfall_sim::Factory, id: solfall_sim::Id) {
        if self.filter == Category::All
            && self.search.is_empty()
            && let Some(recipe) = factory.stations.get(&id).and_then(|s| s.recipe)
            && let Some(&(item, _)) = recipe.inputs().first()
        {
            self.layout.reconcile(&factory.inventory);
            self.focus(item);
        }
    }

    fn focus(&mut self, item: Item) -> bool {
        let Some(slot) =
            (0..self.layout.pages() * PAGE_SIZE).find(|&i| self.layout.item(i) == Some(item))
        else {
            return false;
        };
        self.filter = Category::All;
        self.search.clear();
        self.cursor = slot;
        self.uses = false;
        true
    }

    fn visible(&self, slot: usize) -> Option<Item> {
        self.layout
            .item(slot)
            .filter(|&i| self.filter.matches(i, &self.search))
    }

    fn select_first(&mut self) {
        if self.visible(self.cursor).is_none() {
            self.cursor = (0..self.layout.pages() * PAGE_SIZE)
                .find(|&s| self.visible(s).is_some())
                .unwrap_or(0);
        }
    }

    fn assign(&mut self, key: usize, item: Option<Item>) {
        if let Some(item) = item {
            for slot in &mut self.layout.shortcuts {
                if *slot == Some(item) {
                    *slot = None;
                }
            }
        }
        self.layout.shortcuts[key] = item;
    }

    fn edit_search(&mut self, key: KeyCode, text: &str) {
        match key {
            KeyCode::Enter | KeyCode::NumpadEnter => self.typing = false,
            KeyCode::Backspace => {
                self.search.pop();
            }
            _ => {
                let available = 24usize.saturating_sub(self.search.len());
                self.search.extend(
                    text.chars()
                        .filter(|c| c.is_ascii_alphanumeric() || *c == ' ')
                        .take(available)
                        .map(|c| c.to_ascii_lowercase()),
                );
            }
        }
        self.select_first();
    }

    fn begin(&mut self, pointer: bool) {
        if let Some(item) = self.visible(self.cursor) {
            self.grab = Some(Grab {
                slot: self.cursor,
                item,
                pointer,
            });
        }
    }

    fn transfer(&mut self, op: Op) {
        let Some(machine) = &self.machine else { return };
        let label = match op {
            Op::Load(..) => "Input loaded",
            Op::Pause if machine.paused => "Crusher resumed",
            Op::Pause => "Crusher paused",
            Op::Collect => "All output collected",
            Op::NextRecipe => "Recipe changed",
        };
        self.request = Some(StationInput::Execute(machine.command(op), label));
    }

    fn drop_at(&mut self, target: Option<Action>) {
        let Some(grab) = self.grab.take() else {
            return;
        };
        if self.layout.item(grab.slot) != Some(grab.item) {
            return;
        }
        match target {
            Some(Action::Slot(to))
                if self.layout.item(to).is_none() || self.visible(to).is_some() =>
            {
                if self.layout.move_slot(grab.slot, to) {
                    self.cursor = to;
                }
            }
            Some(Action::Shortcut(n)) => self.assign(n, Some(grab.item)),
            Some(Action::Load) => self.transfer(Op::Load(grab.item, Quantity::One)),
            _ => {}
        }
    }

    fn choose(&mut self, action: Action, right: bool) {
        if right && !matches!(action, Action::Slot(_) | Action::Shortcut(_)) {
            return;
        }
        self.typing = false;
        self.grab = None;
        let selected = self.visible(self.cursor);
        match action {
            Action::Slot(n) => {
                self.cursor = n;
                self.uses = false;
                if right && self.visible(n).is_some() {
                    self.layout.toggle_lock(n);
                } else if !right {
                    self.begin(true);
                }
            }
            Action::Shortcut(n) => {
                if right {
                    self.assign(n, None);
                } else if let Some(item) = self.layout.shortcuts[n] {
                    self.focus(item);
                } else if selected.is_some() {
                    self.assign(n, selected);
                }
            }
            Action::Filter(category) => {
                self.filter = category;
                self.select_first();
            }
            Action::Search => self.typing = true,
            Action::Inventory => self.request = Some(StationInput::Tab(StationTab::Inventory)),
            Action::Routes => self.request = Some(StationInput::Tab(StationTab::Routes)),
            Action::Close => self.request = Some(StationInput::Close),
            Action::Collect => self.transfer(Op::Collect),
            Action::NextRecipe => self.transfer(Op::NextRecipe),
            Action::Pause => self.transfer(Op::Pause),
            Action::Load => {
                if let Some(m) = &self.machine {
                    self.transfer(Op::Load(m.input, Quantity::One));
                }
            }
            Action::Clear => {
                self.search.clear();
                self.filter = Category::All;
                self.select_first();
            }
            Action::Lock if selected.is_some() => self.layout.toggle_lock(self.cursor),
            Action::Auto | Action::Sort => {
                if action == Action::Auto {
                    self.layout.auto_sort = !self.layout.auto_sort;
                }
                if action == Action::Sort || self.layout.auto_sort {
                    self.layout.sort();
                    if let Some(item) = selected {
                        self.cursor = (0..self.layout.pages() * PAGE_SIZE)
                            .find(|&i| self.layout.item(i) == Some(item))
                            .unwrap_or(0);
                    }
                }
            }
            Action::Pin => {
                if let Some(recipe) = selected.and_then(catalog::recipe) {
                    self.layout.pinned = (self.layout.pinned != Some(recipe)).then_some(recipe);
                } else {
                    self.layout.pinned = None;
                }
            }
            Action::Uses if selected.and_then(catalog::recipe).is_some() => self.uses = !self.uses,
            _ => {}
        }
    }

    fn keyboard(&mut self, keys: &ButtonInput<KeyCode>) -> Option<Recipe> {
        use KeyCode::*;
        if self.typing {
            // MCP and input-only tests send virtual key edges without OS text.
            for &key in keys.get_just_pressed() {
                let text = match (key, solfall::preferences::key_label(key)) {
                    (Space, _) => " ",
                    (_, s) if s.len() == 1 => s,
                    _ => "",
                };
                self.edit_search(key, text);
            }
            return None;
        }
        let shift = keys.any_pressed([ShiftLeft, ShiftRight]);
        if let Some(m) = &self.machine {
            if shift && keys.just_pressed(KeyG) {
                self.grab = None;
                self.transfer(Op::Load(m.input, Quantity::Max));
                return None;
            }
            for (key, action) in [
                (KeyG, Action::Load),
                (KeyZ, Action::Collect),
                (Space, Action::Pause),
                (KeyR, Action::NextRecipe),
            ] {
                if keys.just_pressed(key) {
                    self.choose(action, false);
                    return None;
                }
            }
        }
        if let Some(n) = number(keys) {
            if shift {
                if let Some(item) = self.visible(self.cursor) {
                    self.assign(n, Some(item));
                }
            } else if self.machine.is_some() && n < 3 {
                match n {
                    1 => self.choose(Action::Inventory, false),
                    2 => self.choose(Action::Routes, false),
                    _ => {}
                }
            } else if n < 2 {
                self.grab = None;
                return Some([Recipe::Pick, Recipe::Hammer][n]);
            } else if let Some(item) = self.layout.shortcuts[n] {
                self.focus(item);
            }
            return None;
        }
        let len = self.layout.pages() * PAGE_SIZE;
        for (key, delta) in [
            (ArrowLeft, -1),
            (ArrowRight, 1),
            (ArrowUp, -10),
            (ArrowDown, 10),
            (BracketLeft, -60),
            (BracketRight, 60),
        ] {
            if keys.just_pressed(key) {
                self.cursor = (self.cursor as isize + delta).rem_euclid(len as isize) as usize;
                self.uses = false;
                return None;
            }
        }
        if keys.just_pressed(Enter) {
            if self.grab.is_some() {
                self.drop_at(Some(Action::Slot(self.cursor)));
            } else {
                self.begin(false);
            }
        } else if keys.any_just_pressed([KeyQ, KeyE]) {
            let count = Category::ALL.len();
            let delta = if keys.just_pressed(KeyQ) {
                count - 1
            } else {
                1
            };
            self.choose(
                Action::Filter(Category::ALL[(self.filter as usize + delta) % count]),
                false,
            );
        } else {
            for (key, action) in [
                (KeyL, Action::Lock),
                (KeyS, Action::Sort),
                (KeyA, Action::Auto),
                (KeyP, Action::Pin),
                (KeyF, Action::Search),
                (KeyU, Action::Uses),
                (Backspace, Action::Clear),
            ] {
                if keys.just_pressed(key) {
                    self.choose(action, false);
                    break;
                }
            }
        }
        None
    }

    #[cfg(feature = "dev-mcp")]
    pub(super) fn report(&self) -> serde_json::Value {
        let slots = (0..self.layout.pages() * PAGE_SIZE)
            .filter_map(|i| {
                self.layout
                    .item(i)
                    .map(|item| (i, item.name(), self.layout.locked(i)))
            })
            .collect::<Vec<_>>();
        serde_json::json!({"slots": slots, "cursor":self.cursor, "selected":self.visible(self.cursor).map(Item::name),
            "category":self.filter.name(), "search":self.search, "typing":self.typing, "moving":self.grab.is_some(),
            "auto":self.layout.auto_sort, "shortcuts":self.layout.shortcuts.map(|x| x.map(Item::name)),
            "pinned":self.layout.pinned.map(Recipe::name)})
    }
}

pub(super) fn input(
    mut session: ResMut<Session>,
    mut field: ResMut<Field>,
    console: Option<Res<ConsoleView>>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Option<Res<ButtonInput<MouseButton>>>,
    buttons: Query<(&Action, &RelativeCursorPosition)>,
    mut events: EventReader<KeyboardInput>,
) {
    let f = &mut *field;
    let station = console.as_deref().and_then(ConsoleView::custom_station_id);
    let p = &mut f.pack;
    p.request = None;
    let active = !session.paused && (session.pack || station.is_some());
    if !p.typing || !active {
        events.clear();
    }
    if !active {
        p.grab = None;
        p.typing = false;
        return;
    }
    // A world shortcut can open this screen. Never turn that same key into a craft.
    if (session.pack && !f.message_in_pack) || station != p.machine.as_ref().map(|m| m.id) {
        return;
    }
    if keys.get_just_pressed().next().is_some()
        || mouse.as_ref().is_some_and(|m| {
            m.get_just_pressed().next().is_some() || m.get_just_released().next().is_some()
        })
    {
        f.revision += 1;
    }
    if station.is_some() && keys.just_pressed(KeyCode::Escape) {
        if !f.cancel_pack_gesture() {
            f.pack.request = Some(StationInput::Close);
        }
        return;
    }
    let page = p.cursor / PAGE_SIZE;
    if let Some(m) = mouse {
        let hover = || {
            buttons.iter().find_map(|(&a, pos)| {
                pos.mouse_over().then_some(match a {
                    Action::Slot(n) => Action::Slot(n + page * PAGE_SIZE),
                    _ => a,
                })
            })
        };
        let right = m.just_pressed(MouseButton::Right);
        if m.just_pressed(MouseButton::Left) || right {
            if let Some(action) = hover() {
                if action == Action::Close && !right && session.pack {
                    p.typing = false;
                    p.grab = None;
                    session.pack = false;
                    f.action = None;
                    return;
                }
                p.choose(action, right);
                if station.is_some()
                    && !right
                    && keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight])
                    && let Some(grab) = p.grab.take()
                {
                    p.transfer(Op::Load(grab.item, Quantity::Max));
                }
                if p.request.is_some() {
                    return;
                }
            } else {
                p.typing = false;
                p.grab = None;
            }
        }
        if m.just_released(MouseButton::Left) && p.grab.is_some_and(|g| g.pointer) {
            p.drop_at(hover());
        }
    }
    // Physical text is ordered, respects keyboard layout and may include repeats.
    if p.typing && !events.is_empty() {
        for event in events.read() {
            if event.state.is_pressed() && p.typing {
                p.edit_search(event.key_code, event.text.as_deref().unwrap_or_default());
                f.revision += 1;
            }
        }
        return;
    }
    if let Some(recipe) = p.keyboard(&keys) {
        f.action = Some(recipe);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use KeyCode::*;

    fn keys(pressed: &[KeyCode]) -> ButtonInput<KeyCode> {
        let mut keys = ButtonInput::default();
        for &key in pressed {
            keys.press(key);
        }
        keys
    }

    fn field() -> Field {
        let mut f = Field::default();
        let bag = &mut f.works.factory.inventory;
        bag.add(Item::Wood, 9);
        bag.add(Item::Stone, 6);
        bag.add(Item::Pick, 1);
        f.wear = 47;
        f.pack.layout.reconcile(bag);
        f
    }

    #[test]
    fn moving_with_the_keyboard_preserves_totals_and_honors_lock_and_filter() {
        let mut f = field();
        let before = f.works.factory.clone();
        let p = &mut f.pack;
        for key in [Enter, ArrowDown, Enter, KeyL, KeyS] {
            p.keyboard(&keys(&[key]));
        }
        assert_eq!(p.layout.item(10), Some(Item::Wood));
        assert!(p.layout.locked(10));
        p.choose(Action::Filter(Category::Tools), false);
        assert_eq!(p.visible(p.cursor), Some(Item::Pick));
        let probe = p.layout.clone();
        p.begin(true);
        p.drop_at(Some(Action::Slot(0))); // Stone is hidden.
        assert_eq!(p.layout, probe);
        p.begin(true);
        p.drop_at(None);
        assert_eq!(p.layout, probe);
        assert_eq!(f.works.factory, before);
        assert_eq!(f.wear, 47);
    }

    #[test]
    fn search_consumes_actions_and_escape_cancels_one_gesture() {
        let mut f = field();
        for key in [KeyF, KeyP, KeyI, KeyC, KeyK, Digit1, Backspace] {
            assert_eq!(f.pack.keyboard(&keys(&[key])), None);
        }
        assert_eq!(f.pack.search, "pick");
        assert_eq!(f.pack.visible(f.pack.cursor), Some(Item::Pick));
        assert!(f.pack.layout.pinned.is_none());
        assert!(f.cancel_pack_gesture());
        assert!(f.pack.search.is_empty());
        let prior = f.pack.layout.clone();
        f.pack.keyboard(&keys(&[Enter]));
        assert!(f.cancel_pack_gesture());
        assert!(!f.cancel_pack_gesture());
        assert_eq!(f.pack.layout, prior);
    }

    #[test]
    fn search_keeps_text_order_and_ignores_non_text_keys() {
        let mut f = field();
        let p = &mut f.pack;
        p.choose(Action::Search, false);
        p.edit_search(KeyP, "Pi");
        p.keyboard(&keys(&[AltLeft, ShiftLeft, Semicolon]));
        p.edit_search(KeyC, "cK");
        assert_eq!(p.search, "pick");
        assert_eq!(p.visible(p.cursor), Some(Item::Pick));
        p.edit_search(KeyA, &"a".repeat(100));
        assert_eq!(p.search.len(), 24);
    }

    #[test]
    fn same_frame_text_and_enter_do_not_leak_into_handcrafting() {
        use bevy::input::{ButtonState, keyboard::Key};
        let mut f = field();
        f.message_in_pack = true;
        f.pack.typing = true;
        let mut app = App::new();
        app.insert_resource(f)
            .insert_resource(Session {
                pack: true,
                ..default()
            })
            .insert_resource(keys(&[KeyI, KeyP, Digit1, Enter]))
            .add_event::<KeyboardInput>()
            .add_systems(Update, input);
        for (key_code, text) in [(KeyP, "P"), (KeyI, "i"), (Enter, ""), (Digit1, "1")] {
            app.world_mut().send_event(KeyboardInput {
                key_code,
                logical_key: Key::Character(text.into()),
                text: Some(text.into()),
                state: ButtonState::Pressed,
                window: Entity::PLACEHOLDER,
                repeat: false,
            });
        }
        app.update();
        let f = app.world().resource::<Field>();
        assert_eq!(f.pack.search, "pi");
        assert!(!f.pack.typing);
        assert_eq!(f.action, None);
    }

    #[test]
    fn shortcut_open_does_not_manufacture_and_locking_is_not_transfer() {
        let mut f = field();
        let before = f.works.factory.clone();
        f.pack.focus(Item::Pick);
        f.pack.keyboard(&keys(&[KeyL]));
        f.pack.keyboard(&keys(&[ShiftLeft, Digit2]));
        f.pack.keyboard(&keys(&[ShiftLeft, Digit1]));
        assert_eq!(f.pack.layout.shortcuts[1], None);
        f.pack.focus(Item::Wood);
        assert!(f.open_shortcut(&keys(&[Digit1])));
        assert_eq!(f.pack.visible(f.pack.cursor), Some(Item::Pick));
        let mut app = App::new();
        app.insert_resource(f)
            .insert_resource(Session {
                pack: true,
                ..default()
            })
            .insert_resource(keys(&[Digit1]))
            .add_event::<KeyboardInput>()
            .add_systems(Update, input);
        app.update();
        let f = app.world().resource::<Field>();
        assert_eq!(f.action, None);
        assert_eq!(f.works.factory, before);
        assert_eq!(f.wear, 47);
    }
}
