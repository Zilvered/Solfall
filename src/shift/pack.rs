//! A movable view of the factory inventory. No gesture owns or spends cargo.
mod catalog;
pub(super) use catalog::recipe_source;
mod chest;
#[cfg(test)]
mod gesture_tests;
mod gestures;
pub(super) mod layout;
mod machine;
pub(super) mod tooltip;
mod view;

use super::{Field, Session};
use bevy::input::keyboard::KeyboardInput;
use bevy::{prelude::*, ui::RelativeCursorPosition};
use catalog::Category;
use layout::{Layout, PAGE_SIZE};
use machine::{Op, Snapshot};
use solfall::console_view::{ConsoleView, StationInput, Tab as StationTab};
use solfall_console::inventory::{Port, Quantity};
use solfall_sim::{Factory, Id, Item, Recipe};

pub(super) use view::{refresh, setup};

pub(super) fn supports(kind: solfall_sim::StationKind) -> bool {
    Snapshot::supports(kind)
}

#[derive(Default)]
pub(super) struct Pack {
    pub(super) layout: Layout,
    cursor: usize,
    catalog: catalog::Catalog,
    filter: Category,
    search: String,
    typing: bool,
    uses: bool,
    grab: Option<Grab>,
    stroke: Option<gestures::Stroke>,
    last_click: Option<(usize, Item, bool, u64)>,
    source: Option<Source>,
    destination: Option<usize>,
    recipe_start: Option<usize>,
    hover: Option<Action>,
    parked: Option<(Action, Vec2)>,
    book: bool,
    starred: bool,
    history: Vec<Item>,
    variant: usize,
    pub(super) previous: Option<Recipe>,
    make: Option<Recipe>,
    machine: Option<Snapshot>,
    stock_page: usize,
    pub(super) request: Option<StationInput>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Source {
    Pack(usize),
    Output(Port, Option<usize>),
}

#[derive(Clone, Copy)]
struct Grab {
    source: Source,
    item: Item,
    pointer: bool,
    amount: u32,
}

#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Action {
    Slot(usize),
    Shortcut(usize),
    Filter(Category),
    Book,
    Starred,
    Restock,
    Ingredient(usize),
    Make,
    Search,
    Clear,
    Lock,
    Sort,
    Auto,
    Pin,
    Uses,
    Load,
    Supply(usize),
    Return,
    Batch,
    Output,
    Pause,
    NextRecipe,
    RecipeMenu,
    ChooseRecipe(usize),
    ScrollRecipes(isize),
    Details,
    Inventory,
    Routes,
    Research,
    Order,
    Close,
}

pub(super) fn number(keys: &ButtonInput<KeyCode>) -> Option<usize> {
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
        p.stroke = None;
        if p.recipe_start.take().is_some() {
            return true;
        }
        if p.typing {
            p.typing = false;
            p.search.clear();
            p.book = false;
            p.select_first();
        } else if p.grab.take().is_none() {
            return false;
        }
        true
    }

    pub fn inventory_key(&self) -> bool {
        !self.pack.typing && !self.building()
    }
}

impl Pack {
    pub(super) fn remember(&mut self, recipe: Recipe) {
        self.previous = Some(recipe);
    }

    pub(super) fn inspect_production(&mut self, factory: &Factory, item: Item) {
        self.catalog.sync(factory);
        self.typing = false;
        self.history.clear();
        self.browse(item, false);
    }

    pub(super) fn focus_input(&mut self, factory: &solfall_sim::Factory, id: solfall_sim::Id) {
        if factory.stations.get(&id).is_some_and(|s| s.kind.storage()) {
            self.layout.chests.retain(|id, chest| {
                !chest.is_empty() && factory.stations.get(id).is_some_and(|s| s.kind.storage())
            });
        }
        self.stock_page = 0;
        self.recipe_start = None;
        self.grab = None;
        self.stroke = None;
        self.last_click = None;
        // Enter the machine with real stack targets even if the player last
        // closed the pack while browsing an unowned catalog item.
        self.book = false;
        self.select_first();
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
        let Some(slot) = self.layout.find(item).filter(|&i| i < layout::BAR) else {
            return false;
        };
        self.book = false;
        self.filter = Category::All;
        self.search.clear();
        self.cursor = slot;
        self.uses = false;
        true
    }

    fn catalog(&self) -> impl Iterator<Item = Item> + '_ {
        self.catalog.items().iter().copied().filter(|&i| {
            self.filter.matches(i, &self.search)
                && (!self.starred || self.layout.favorites.contains(&i))
        })
    }

    fn pages(&self) -> usize {
        if self.book {
            self.catalog().count().div_ceil(PAGE_SIZE).max(1)
        } else {
            self.layout.pages()
        }
    }

    fn page(&mut self, delta: isize) {
        self.cursor = (self.cursor as isize + delta * PAGE_SIZE as isize)
            .rem_euclid((self.pages() * PAGE_SIZE) as isize) as usize;
    }

    fn visible(&self, slot: usize) -> Option<Item> {
        if self.book {
            return self.catalog().nth(slot);
        }
        self.layout
            .item(slot)
            .filter(|&i| self.filter.matches(i, &self.search))
    }

    fn select_first(&mut self) {
        self.variant = 0;
        self.uses = false;
        if self.book {
            self.cursor = 0;
        } else if self.visible(self.cursor).is_none() {
            self.cursor = (0..self.pages() * PAGE_SIZE)
                .find(|&s| self.visible(s).is_some())
                .unwrap_or(0);
        }
    }

    fn browse(&mut self, item: Item, uses: bool) {
        let Some(index) = self.catalog.items().iter().position(|&i| i == item) else {
            return;
        };
        self.book = true;
        self.filter = Category::All;
        self.starred = false;
        self.search.clear();
        self.cursor = index;
        self.uses = uses;
        self.variant = 0;
        self.grab = None;
    }

    fn recipe(&self) -> Option<Recipe> {
        let item = self.visible(self.cursor)?;
        self.catalog
            .recipes(item)
            .nth(self.variant)
            .or_else(|| self.catalog.recipes(item).next())
    }

    fn usage(&self, item: Item, index: usize) -> Option<Recipe> {
        self.catalog.uses(item).nth(if self.uses {
            self.variant * 4 + index
        } else {
            index
        })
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
        self.pickup(self.cursor, false, pointer);
    }

    fn transfer(&mut self, op: Op) {
        let Some(machine) = &self.machine else { return };
        let label = match op {
            Op::Load(..) if machine.kind.storage() => "Moved into storage",
            Op::TakeOutput(..) if machine.kind.storage() => "Moved to pack",
            Op::Load(..) => "Input loaded",
            Op::Pause if machine.paused => "Machine resumed",
            Op::Pause => "Machine paused",
            Op::TakeOutput(_, 1) => "Collected one",
            Op::TakeOutput(..) => "Output moved to pack",
            Op::TakeInput(_) => "One returned to pack",
            Op::Select(_) => "Recipe changed",
            Op::Return => "Unspent inputs returned",
        };
        self.request = Some(StationInput::Execute(machine.command(op), label));
    }

    fn choose(&mut self, action: Action, right: bool) {
        self.typing = false;
        self.grab = None;
        let selected = self.visible(self.cursor);
        match action {
            Action::Slot(n) if self.book => {
                if self.visible(n).is_some() {
                    self.cursor = n;
                    self.variant = 0;
                    self.uses = right;
                }
            }
            Action::Slot(_) | Action::Shortcut(_) => {}
            Action::Book | Action::Starred => {
                let fav = action == Action::Starred;
                self.book = !self.book || self.starred != fav;
                self.starred = self.book && fav;
                self.history.clear();
                self.cursor = 0;
                self.select_first();
            }
            Action::Ingredient(i) => {
                if let Some(next) = self.shown(view::Place::Ingredient(i)) {
                    if let Some(item) = selected
                        && self.history.len() < 64
                    {
                        self.history.push(item);
                    }
                    self.browse(next, false);
                }
            }
            Action::Restock => self.layout.manual_refill = !self.layout.manual_refill,
            Action::Make if self.storage() => self.choose(Action::Clear, false),
            Action::Make => {
                if self.machine.is_some() {
                    self.click_input(Action::Load, false, true);
                } else {
                    self.make = Some(
                        self.recipe()
                            .filter(|r| r.craftable())
                            .unwrap_or(Recipe::Pick),
                    );
                }
            }
            Action::Filter(category) => {
                self.filter = category;
                self.select_first();
            }
            Action::Search => {
                self.filter = Category::All;
                self.typing = true;
                self.book = true;
                self.starred = false;
                self.cursor = 0;
            }
            Action::Inventory => self.request = Some(StationInput::Tab(StationTab::Inventory)),
            Action::Routes => self.request = Some(StationInput::Tab(StationTab::Routes)),
            Action::Research => self.request = Some(StationInput::Tab(StationTab::Research)),
            Action::Order => self.request = Some(StationInput::Tab(StationTab::Order)),
            Action::Details => self.request = Some(StationInput::Details),
            Action::Close => self.request = Some(StationInput::Close),
            Action::Output => self.pick_output(right, false),
            Action::RecipeMenu => {
                // The list owns the release, so a drag cannot continue behind it.
                self.stroke = None;
                self.last_click = None;
                self.toggle_recipes();
            }
            Action::ChooseRecipe(index) => self.choose_recipe(index),
            Action::ScrollRecipes(rows) => self.scroll_recipes(rows),
            Action::NextRecipe => {
                if let Some(r) = self.machine.as_ref().and_then(|m| m.next_recipe) {
                    self.transfer(Op::Select(r));
                }
            }
            Action::Pause => self.transfer(Op::Pause),
            Action::Load | Action::Supply(_) => self.click_input(action, right, false),
            Action::Return => self.transfer(Op::Return),
            Action::Batch => {
                if let Some(m) = &self.machine {
                    self.request = Some(StationInput::WorkshopBatch(m.port()));
                }
            }
            Action::Clear => {
                self.search.clear();
                self.history.clear();
                self.book = false;
                self.starred = false;
                self.filter = Category::All;
                self.select_first();
            }
            Action::Lock if !self.book && selected.is_some() => {
                self.layout.toggle_lock(self.cursor)
            }
            Action::Auto | Action::Sort => {
                if action == Action::Auto {
                    self.layout.auto_sort = !self.layout.auto_sort;
                }
                if action == Action::Sort || self.layout.auto_sort {
                    self.layout.sort();
                    if let Some(item) = selected
                        && !self.book
                    {
                        self.cursor = (0..self.layout.pages() * PAGE_SIZE)
                            .find(|&i| self.layout.item(i) == Some(item))
                            .unwrap_or(0);
                    }
                }
            }
            Action::Pin => {
                if let Some(recipe) = self.recipe() {
                    self.layout.pinned = (self.layout.pinned != Some(recipe)).then_some(recipe);
                } else {
                    self.layout.pinned = None;
                }
            }
            Action::Uses if selected.is_some() => {
                self.uses = !self.uses;
                self.variant = 0;
            }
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
        if keys.any_pressed([ControlLeft, ControlRight]) && keys.just_pressed(KeyF) {
            self.choose(Action::Search, false);
            return None;
        }
        if self.machine.is_some() && !self.storage() {
            if shift && keys.just_pressed(KeyG) {
                self.grab = None;
                self.click_input(Action::Load, false, true);
                return None;
            }
            for (key, action) in [
                (KeyG, Action::Load),
                (Space, Action::Pause),
                (KeyR, Action::NextRecipe),
                (KeyH, Action::Details),
            ] {
                if keys.just_pressed(key) && !(self.book && key == KeyR) {
                    self.choose(action, false);
                    return None;
                }
            }
        }
        if let Some(n) = number(keys) {
            if shift {
                if !self.book && self.visible(self.cursor).is_some() {
                    self.layout.assign(self.cursor, layout::BAR + n);
                    self.grab = None;
                }
            } else if self.machine.is_some() && !self.storage() && n < 5 {
                match n {
                    1 => self.choose(Action::Inventory, false),
                    2 => self.choose(Action::Routes, false),
                    3 => self.choose(Action::Research, false),
                    4 if self.machine.as_ref().is_some_and(|m| m.has_order) => {
                        self.choose(Action::Order, false)
                    }
                    _ => {}
                }
            }
            return None;
        }
        let len = self.pages() * PAGE_SIZE;
        if let Some(delta) = cursor_delta(keys) {
            self.cursor = (self.cursor as isize + delta).rem_euclid(len as isize) as usize;
            self.uses = false;
            self.variant = 0;
            return None;
        }
        if keys.just_pressed(Enter) {
            if self.book {
                self.choose(Action::Make, false);
            } else if self.grab.is_some() {
                self.drop_at(Some(Action::Slot(self.cursor)));
            } else {
                self.begin(false);
            }
        } else if keys.just_pressed(Backspace)
            && let Some(item) = self.history.pop()
        {
            self.browse(item, false);
        } else if keys.any_just_pressed([KeyA, KeyR, KeyU]) {
            if let Some(item) = self.visible(self.cursor) {
                self.inspect(keys, item);
            }
        } else {
            for (key, action) in [
                (KeyL, Action::Lock),
                (KeyS, Action::Sort),
                (KeyO, Action::Auto),
                (KeyB, Action::Book),
                (KeyN, Action::Restock),
                (KeyP, Action::Pin),
                (KeyM, Action::Make),
                (Backspace, Action::Clear),
            ] {
                if keys.just_pressed(key) {
                    self.choose(action, false);
                    break;
                }
            }
        }
        self.make.take()
    }

    fn inspect(&mut self, keys: &ButtonInput<KeyCode>, item: Item) {
        if keys.just_pressed(KeyCode::KeyA) {
            if !self.layout.favorites.insert(item) {
                self.layout.favorites.remove(&item);
            }
            return;
        }
        let uses = keys.just_pressed(KeyCode::KeyU);
        if self.book && self.visible(self.cursor) == Some(item) && self.uses == uses {
            let count = if uses {
                self.catalog.uses(item).count().div_ceil(4)
            } else {
                self.catalog.recipes(item).count()
            };
            self.variant = (self.variant + 1) % count.max(1);
        } else {
            self.browse(item, uses);
        }
    }

    // World C can choose another recipe when the current one has no stock.
    // The panel's Fill command stays on the explicitly selected recipe.
    pub(in crate::shift) fn feed_machine(&mut self, f: &mut Factory, id: Id) -> Result<(), String> {
        self.layout.reconcile(&f.inventory);
        self.bulk_transfer(f, |f, p| f.auto_feed_available(id, |i| p.unlocked_count(i)))
            .map_err(|reason| {
                if let Some(station) = f.stations.get(&id)
                    && let Some((item, _)) = f.inventory.iter().find(|&(i, n)| {
                        station.accepts(i)
                            && station.space(i) > 0
                            && self.layout.locked_count(i) >= n
                    })
                {
                    return Field::unlock_hint(item);
                }
                reason
            })
    }

    pub(in crate::shift) fn inventory_action(
        &mut self,
        f: &mut Factory,
        command: solfall_console::inventory::Command,
    ) -> Result<(), String> {
        use solfall_console::inventory::{Command, apply_available};
        // Classic inventory and recipe pages can add goods without visiting
        // the slot grid. Reconcile before checking what is really unlocked.
        if self.machine.is_none() {
            self.source = None;
            self.layout.reconcile(&f.inventory);
        }
        if let Command::TakeOutput { port, item, count } = command {
            let to = self.destination.take();
            let (source, claimed) = if to.is_some() {
                let Some(g) = self.grab.filter(|g| {
                    g.item == item
                        && g.amount >= count
                        && matches!(g.source, Source::Output(origin, _) if origin == port)
                }) else {
                    return Err("Pick up that output again".into());
                };
                (Some(g.source), g.amount)
            } else {
                (self.source.take(), count)
            };
            let from = if let Some(Source::Output(origin, Some(slot))) = source {
                if origin != port
                    || !self.sync_chest(f, port).is_ok_and(|chest| {
                        chest
                            .slot(slot)
                            .is_some_and(|s| s.item == item && s.count >= claimed)
                    })
                {
                    self.grab = None;
                    return Err(chest::CHANGED.into());
                }
                Some(slot)
            } else {
                None
            };
            let plan = self.layout.delivery(item, count, to)?;
            if let Err(reason) = apply_available(f, command, |_| 0) {
                self.grab = None;
                return Err(reason);
            }
            if let Some(slot) = from
                && let Some(chest) = self.layout.chests.get_mut(&port.id)
            {
                chest.remove(slot, count);
            }
            self.layout.receive(item, &plan, to.is_some());
            if let Some(slot) = to {
                if slot < layout::BAR {
                    self.cursor = slot;
                }
                if let Some(g) = self.grab.as_mut() {
                    g.amount -= count;
                    if g.amount == 0 {
                        self.grab = None;
                    }
                }
            }
            return Ok(());
        }
        // A direct click or drag can only spend one item type.
        if let Command::Insert {
            port,
            item,
            quantity,
        } = command
        {
            if let Some(Source::Pack(slot)) = self.source {
                if self.layout.locked(slot) {
                    return Err("Stack locked   ·   L to unlock".into());
                }
                if self.layout.stock(slot) != Some(item)
                    || matches!(quantity,Quantity::Stack(n) if n>self.layout.count(slot))
                {
                    return Err("Stack changed   ·   Pick it up again".into());
                }
            }
            let target = self.destination.take();
            if let Some(slot) = target {
                let room = self.sync_chest(f, port)?.room(slot, item);
                if !matches!(quantity, Quantity::Stack(n) if n>0 && n<=room) {
                    return Err(chest::CHANGED.into());
                }
            }
            let old = f.inventory.get(item);
            apply_available(f, command, |i| self.unlocked_count(i))?;
            let moved = old - f.inventory.get(item);
            if let Some(slot) = target
                && let Some(chest) = self.layout.chests.get_mut(&port.id)
            {
                chest.add(slot, item, moved);
            }
            self.spent(item, moved);
            return Ok(());
        }
        if matches!(command, Command::AutoFeed(_) | Command::DepositMatching(_)) {
            return self.bulk_transfer(f, |f, p| {
                apply_available(f, command, |i| p.unlocked_count(i))
            });
        }
        apply_available(f, command, |item| self.unlocked_count(item))
    }

    fn bulk_transfer(
        &mut self,
        f: &mut Factory,
        apply: impl FnOnce(&mut Factory, &Self) -> Result<(), String>,
    ) -> Result<(), String> {
        let before = f.inventory.iter().collect::<Vec<_>>();
        apply(f, self)?;
        for (item, old) in before {
            let n = old.saturating_sub(f.inventory.get(item));
            if n > 0 {
                self.spent_unlocked(item, n);
            }
        }
        Ok(())
    }

    // Keep locked stacks intact on a bulk load, even when the other
    // stack is equipped. The ledger has already accepted the transfer.
    pub(in crate::shift) fn spent_unlocked(&mut self, item: Item, mut left: u32) {
        for slot in (0..self.layout.pages() * PAGE_SIZE).chain(layout::BAR..=layout::OFF) {
            if !self.layout.locked(slot) && self.layout.stock(slot) == Some(item) {
                let n = self.layout.count(slot).min(left);
                self.layout.remove(slot, n);
                left -= n;
                if left == 0 {
                    break;
                }
            }
        }
    }

    fn spent(&mut self, item: Item, amount: u32) {
        let Some(Source::Pack(from)) = self.source.take() else {
            self.spent_unlocked(item, amount);
            return;
        };
        if self.layout.stock(from) != Some(item) {
            return;
        }
        self.layout.remove(from, amount);
        if let Some(g) = self.grab.as_mut()
            && g.source == Source::Pack(from)
        {
            g.amount = g.amount.saturating_sub(amount);
            if g.amount == 0 {
                self.grab = None;
            }
        }
        if (layout::BAR..=layout::OFF).contains(&from) {
            self.layout.replace(from, item);
        }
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
            "pinned":self.layout.pinned.map(Recipe::name), "book":self.book,"recipe":self.recipe().map(Recipe::name),
            "favorites":self.layout.favorites,"uses":self.uses,"variant":self.variant,"refill":!self.layout.manual_refill,
            "counts":(0..self.layout.pages()*PAGE_SIZE).map(|n|self.layout.count(n)).collect::<Vec<_>>(),
            "carried":self.grab.map(|g|g.amount),"offhand":self.layout.stock(layout::OFF).map(Item::name),
            "outputHeld":self.grab.filter(|g| matches!(g.source, Source::Output(..))).map(|g|g.item.name()),
            "storage":self.chest().map(chest::Chest::report),
            "recipeStart":self.recipe_start,
            "equipped":self.layout.selected,"held":self.layout.held().map(Item::name)})
    }
}

fn cursor_delta(keys: &ButtonInput<KeyCode>) -> Option<isize> {
    use KeyCode::*;
    [
        (ArrowLeft, -1),
        (ArrowRight, 1),
        (ArrowUp, -10),
        (ArrowDown, 10),
        (BracketLeft, -(PAGE_SIZE as isize)),
        (BracketRight, PAGE_SIZE as isize),
    ]
    .into_iter()
    .find_map(|(key, delta)| keys.just_pressed(key).then_some(delta))
}

pub(super) fn input(
    (mut session, player): (ResMut<Session>, Option<Res<crate::Player>>),
    mut field: ResMut<Field>,
    console: Option<Res<ConsoleView>>,
    keys: Res<ButtonInput<KeyCode>>,
    buttons: Query<(&Action, &RelativeCursorPosition)>,
    (mouse, wheel): (
        Option<Res<ButtonInput<MouseButton>>>,
        Option<Res<bevy::input::mouse::AccumulatedMouseScroll>>,
    ),
    mut events: EventReader<KeyboardInput>,
) {
    let f = &mut *field;
    let station = console.as_deref().and_then(ConsoleView::custom_station_id);
    let p = &mut f.pack;
    p.request = None;
    p.destination = None;
    p.hover = None;
    let active = !session.paused
        && !session.background
        && !f.crafting.open
        && (session.pack || station.is_some());
    if !p.typing || !active {
        events.clear();
    }
    if !active {
        p.parked = None;
        if p.grab.is_some() || p.recipe_start.is_some() {
            f.revision += 1;
        }
        p.grab = None;
        p.stroke = None;
        p.last_click = None;
        p.recipe_start = None;
        p.typing = false;
        return;
    }
    // Never carry an opening input into crafting or machine commands.
    if (session.pack && !f.message_in_pack) || station != p.machine.as_ref().map(|m| m.id) {
        p.parked = None;
        return;
    }
    if keys.get_just_pressed().next().is_some()
        || mouse.as_ref().is_some_and(|m| {
            m.get_just_pressed().next().is_some() || m.get_just_released().next().is_some()
        })
    {
        f.revision += 1;
    }
    use KeyCode::*;
    if station.is_some()
        && (keys.just_pressed(Escape) || (!p.typing && keys.any_just_pressed([KeyE, Tab])))
    {
        if !f.cancel_pack_gesture() {
            f.pack.request = Some(StationInput::Close);
        }
        return;
    }
    let page = p.cursor / PAGE_SIZE;
    let pointer = buttons.iter().find_map(|(&a, pos)| {
        if p.recipe_start.is_some()
            && !matches!(
                a,
                Action::RecipeMenu | Action::ChooseRecipe(_) | Action::ScrollRecipes(_)
            )
        {
            return None;
        }
        pos.mouse_over().then_some((a, pos.normalized?))
    });
    // Use the physical cell and its local coordinates. Flipping pages changes
    // the logical slot under a stationary pointer, but isn't mouse movement.
    if pointer != p.parked {
        p.parked = None;
    }
    let hover = pointer.map(|(a, _)| match a {
        Action::Slot(n) => Action::Slot(n + page * PAGE_SIZE),
        _ => a,
    });
    p.hover = hover;
    let shift = keys.any_pressed([ShiftLeft, ShiftRight]);
    let ctrl = keys.any_pressed([ControlLeft, ControlRight]);
    p.source = None;
    if p.recipe_start.is_some() {
        // The list overlays pack slots. An outside click dismisses it without
        // picking up a stack or triggering the control underneath.
        if mouse
            .as_ref()
            .is_some_and(|m| m.just_pressed(MouseButton::Left))
        {
            if let Some(a) = hover {
                p.choose(a, false);
            } else {
                p.recipe_start = None;
            }
        } else if keys.just_pressed(KeyR)
            || mouse
                .as_ref()
                .is_some_and(|m| m.just_pressed(MouseButton::Right))
        {
            p.recipe_start = None;
        } else if let Some(n) = number(&keys).filter(|&n| n < machine::RECIPES) {
            p.choose_recipe(n);
        } else if keys.any_just_pressed([ArrowUp, ArrowDown, PageUp, PageDown]) {
            let lines = if keys.any_just_pressed([PageUp, PageDown]) {
                machine::RECIPES as isize
            } else {
                1
            };
            p.scroll_recipes(if keys.any_just_pressed([ArrowUp, PageUp]) {
                -lines
            } else {
                lines
            });
            f.revision += 1;
        } else if let Some(w) = wheel
            && w.delta.y != 0.
        {
            p.scroll_recipes(if w.delta.y > 0. { -1 } else { 1 });
            f.revision += 1;
        }
        return;
    }
    if let Some(m) = mouse {
        if hover == Some(Action::Close) && m.just_pressed(MouseButton::Left) && session.pack {
            p.typing = false;
            p.grab = None;
            session.pack = false;
            f.action = None;
            return;
        }
        p.pointer(hover, &m, shift, f.works.factory.ticks);
        if p.request.is_some() {
            return;
        }
    }
    if let Some(w) = wheel
        && w.delta.y != 0.
    {
        p.scroll(hover, w.delta.y);
        f.revision += 1;
        if p.request.is_some() {
            return;
        }
    }
    let machine = p.machine.is_some() && !p.storage();
    let digit = number(&keys);
    // A carried output has an explicit destination regardless of pointer position.
    if !p.typing
        && p.output_held()
        && let Some(n) = digit
    {
        p.stroke = None;
        p.place(layout::BAR + n, u32::MAX, false);
        return;
    }
    // Station numbers stay reserved even when the catalog covers the pack.
    let station_key = machine && !shift && digit.is_some();
    let bind_cursor = shift && p.parked.is_some() && digit.is_some();
    let next_recipe = machine && !p.book && !shift && !ctrl && keys.just_pressed(KeyR);
    let use_keyboard = next_recipe || station_key || bind_cursor;
    if !p.typing
        && !use_keyboard
        && let Some(slot) = hover.and_then(Action::position)
    {
        if p.accessible(slot) {
            if let Some(to) = digit
                .map(|n| layout::BAR + n)
                .or_else(|| (!ctrl && keys.just_pressed(KeyF)).then_some(layout::OFF))
            {
                p.stroke = None;
                if p.output_held() {
                    p.place(to, u32::MAX, false);
                } else {
                    p.grab = None;
                    p.layout.assign(slot, to);
                }
                return;
            }
            if keys.just_pressed(KeyQ)
                && let Some(player) = player
            {
                p.grab = None;
                p.stroke = None;
                f.drop_stack(slot, ctrl, &player);
                return;
            }
            if keys.just_pressed(KeyL) {
                p.layout.toggle_lock(slot);
                return;
            }
        }
        if keys.any_just_pressed([KeyR, KeyU, KeyA])
            && let Some(item) = if slot < layout::BAR {
                p.visible(slot)
            } else {
                p.layout.stock(slot)
            }
        {
            p.inspect(&keys, item);
            return;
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
    if !p.typing && cursor_delta(&keys).is_some() {
        p.parked = pointer;
    }
    if let Some(recipe) = p.keyboard(&keys).or_else(|| p.make.take()) {
        f.set_crafting(true);
        f.crafting.select(recipe);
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
        f.pack.layout.reconcile(bag);
        f.pack.layout.damage(2, 47);
        f
    }

    fn hovered_pack(kind: Option<solfall_sim::StationKind>) -> (App, Entity) {
        hovered_field(field(), kind)
    }

    fn hovered_field(mut f: Field, kind: Option<solfall_sim::StationKind>) -> (App, Entity) {
        let mut console = ConsoleView::default();
        if let Some(kind) = kind {
            let factory = &mut f.works.factory;
            if kind == solfall_sim::StationKind::ResearchBench {
                let bench = solfall_sim::StationKind::Workbench;
                for &(item, count) in bench.cost() {
                    factory.inventory.add(item, count);
                }
                factory
                    .place(bench, solfall_sim::Tile::new(3, 0, 0))
                    .unwrap();
            }
            factory.progress.studies.extend(kind.unlock());
            for &(item, count) in kind.cost() {
                factory.inventory.add(item, count);
            }
            let id = factory.place(kind, solfall_sim::Tile::default()).unwrap();
            console.use_custom_station(supports);
            console.open(factory, id).unwrap();
            f.pack.machine = Snapshot::read(factory, id);
        }
        f.message_in_pack = kind.is_none();
        let mut app = App::new();
        app.insert_resource(f)
            .insert_resource(console)
            .insert_resource(Session {
                pack: kind.is_none(),
                ..default()
            })
            .add_event::<KeyboardInput>()
            .add_systems(Update, input);
        let slot = app
            .world_mut()
            .spawn((
                Action::Slot(0),
                RelativeCursorPosition {
                    normalized_visible_node_rect: Rect::new(0., 0., 1., 1.),
                    normalized: Some(Vec2::splat(0.5)),
                },
            ))
            .id();
        (app, slot)
    }

    fn press<'a>(app: &'a mut App, chord: &[KeyCode]) -> &'a Pack {
        app.insert_resource(keys(chord));
        app.update();
        &app.world().resource::<Field>().pack
    }

    #[test]
    fn releasing_a_shift_drag_inside_the_recipe_list_cannot_load_on_hover() {
        let (mut app, cell) = hovered_pack(Some(solfall_sim::StationKind::Hearth));
        app.world_mut().entity_mut(cell).insert(Action::Slot(9));
        let mut mouse = ButtonInput::default();
        mouse.press(MouseButton::Left);
        app.insert_resource(mouse.clone());
        assert!(press(&mut app, &[ShiftLeft]).stroke.is_some());

        mouse.clear();
        mouse.press(MouseButton::Right);
        app.world_mut().entity_mut(cell).insert(Action::RecipeMenu);
        app.insert_resource(mouse.clone());
        assert!(press(&mut app, &[ShiftLeft]).recipe_start.is_some());

        mouse.clear();
        mouse.release(MouseButton::Left);
        mouse.release(MouseButton::Right);
        app.insert_resource(mouse.clone());
        assert!(press(&mut app, &[]).recipe_start.is_some());
        mouse.clear();
        app.insert_resource(mouse);
        assert!(press(&mut app, &[KeyR]).recipe_start.is_none());

        app.world_mut().entity_mut(cell).insert(Action::Slot(0));
        let p = press(&mut app, &[]);
        assert_eq!(p.layout.item(0), Some(Item::Wood));
        assert!(p.request.is_none() && p.stroke.is_none());
    }

    #[test]
    fn parked_pointer_does_not_swap_stacks_or_open_the_catalog_on_station_keys() {
        let (mut app, slot) = hovered_pack(Some(solfall_sim::StationKind::Wiremill));
        let before = app.world().resource::<Field>().pack.layout.clone();
        for (key, tab) in [
            (Digit1, None),
            (Digit2, Some(StationTab::Inventory)),
            (Digit3, Some(StationTab::Routes)),
            (Digit4, Some(StationTab::Research)),
            (Digit5, None),
            (Digit6, None),
            (Digit0, None),
        ] {
            let p = press(&mut app, &[key]);
            assert_eq!(p.layout, before);
            match &p.request {
                Some(StationInput::Tab(actual)) => assert_eq!(Some(*actual), tab),
                None => assert_eq!(tab, None),
                _ => panic!("Unexpected station command"),
            }
        }
        let p = press(&mut app, &[KeyR]);
        assert!(!p.book);
        assert!(matches!(
            p.request,
            Some(StationInput::Execute(_, "Recipe changed"))
        ));
        assert_eq!(p.layout, before);
        assert_eq!(
            press(&mut app, &[ShiftLeft, Digit2]).layout.shortcuts[1],
            Some(Item::Wood)
        );
        // Even an empty hovered cell used to swap the hotbar stack back out.
        app.world_mut().entity_mut(slot).insert(Action::Slot(9));
        assert_eq!(
            press(&mut app, &[Digit2]).layout.shortcuts[1],
            Some(Item::Wood)
        );
    }

    #[test]
    fn station_five_only_opens_an_available_order_without_moving_the_stack() {
        for demo in [false, true] {
            let mut f = Field::new_shift(demo);
            f.works.factory.inventory.add(Item::Wood, 9);
            f.pack.layout.reconcile(&f.works.factory.inventory);
            let before = f.pack.layout.clone();
            let (mut app, _) = hovered_field(f, Some(solfall_sim::StationKind::ResearchBench));
            let p = press(&mut app, &[Digit5]);
            if demo {
                assert!(p.request.is_none());
            } else {
                assert!(matches!(
                    p.request,
                    Some(StationInput::Tab(StationTab::Order))
                ));
            }
            assert_eq!(p.layout, before);
        }
    }

    #[test]
    fn shift_number_follows_keyboard_navigation_until_motion_inside_the_same_cell() {
        let (mut app, slot) = hovered_pack(Some(solfall_sim::StationKind::Hearth));
        assert_eq!(press(&mut app, &[ArrowRight]).cursor, 1);
        let p = press(&mut app, &[ShiftLeft, Digit3]);
        assert_eq!(p.layout.shortcuts[2], Some(Item::Stone));
        assert_eq!(p.layout.item(0), Some(Item::Wood));
        app.world_mut()
            .get_mut::<RelativeCursorPosition>(slot)
            .unwrap()
            .normalized = Some(Vec2::splat(0.6));
        assert_eq!(
            press(&mut app, &[ShiftRight, Digit4]).layout.shortcuts[3],
            Some(Item::Wood)
        );
    }

    #[test]
    fn changing_pages_keeps_the_keyboard_slot_under_a_stationary_pointer() {
        let (mut app, slot) = hovered_pack(None);
        app.world_mut().entity_mut(slot).insert(Action::Slot(1));
        let mut field = app.world_mut().resource_mut::<Field>();
        assert!(field.pack.layout.move_slot(0, PAGE_SIZE));
        assert!(field.pack.layout.move_slot(1, PAGE_SIZE + 1));
        assert_eq!(press(&mut app, &[BracketRight]).cursor, PAGE_SIZE);
        let p = press(&mut app, &[ShiftLeft, Digit2]);
        assert_eq!(p.layout.shortcuts[1], Some(Item::Wood));
        assert_eq!(p.layout.item(PAGE_SIZE + 1), Some(Item::Stone));
    }

    #[test]
    fn hover_swaps_still_work_in_the_pack_and_storage() {
        for kind in [None, Some(solfall_sim::StationKind::Crate)] {
            let (mut app, _) = hovered_pack(kind);
            assert_eq!(
                press(&mut app, &[Digit2]).layout.shortcuts[1],
                Some(Item::Wood)
            );
        }
    }

    #[test]
    fn station_catalog_keeps_numbers_reserved_over_hotbar_slots() {
        let (mut app, slot) = hovered_pack(Some(solfall_sim::StationKind::Hearth));
        app.world_mut().entity_mut(slot).insert(Action::Shortcut(0));
        let mut field = app.world_mut().resource_mut::<Field>();
        assert!(field.pack.layout.assign(0, layout::BAR));
        let before = field.pack.layout.clone();
        assert!(press(&mut app, &[KeyB]).book);
        let p = press(&mut app, &[Digit2]);
        assert!(matches!(
            p.request,
            Some(StationInput::Tab(StationTab::Inventory))
        ));
        assert_eq!(p.layout, before);
        let p = press(&mut app, &[Digit0]);
        assert!(p.request.is_none());
        assert_eq!(p.layout, before);
    }

    #[test]
    fn carried_output_uses_the_number_even_over_its_own_tray() {
        for chord in [&[Digit2][..], &[ShiftLeft, Digit2]] {
            let (mut app, slot) = hovered_pack(Some(solfall_sim::StationKind::Hearth));
            app.world_mut().entity_mut(slot).insert(Action::Output);
            let mut field = app.world_mut().resource_mut::<Field>();
            field.pack.machine.as_mut().unwrap().output_count = 1;
            field.pack.pick_output(false, false);
            let before = field.pack.layout.clone();
            let p = press(&mut app, chord);
            assert_eq!(p.destination, Some(layout::BAR + 1));
            assert!(matches!(
                p.request,
                Some(StationInput::Execute(_, "Collected one"))
            ));
            assert_eq!(p.layout, before);
        }
    }

    #[test]
    fn dropdown_and_carried_output_keep_number_priority() {
        let (mut app, _) = hovered_pack(Some(solfall_sim::StationKind::Hearth));
        app.world_mut()
            .resource_mut::<Field>()
            .pack
            .toggle_recipes();
        let p = press(&mut app, &[Digit2]);
        assert!(matches!(
            p.request,
            Some(StationInput::Execute(_, "Recipe changed"))
        ));
        assert_eq!(p.recipe_start, None);
        let mut field = app.world_mut().resource_mut::<Field>();
        field.pack.machine.as_mut().unwrap().output_count = 1;
        field.pack.pick_output(false, false);
        let p = press(&mut app, &[Digit2]);
        assert_eq!(p.destination, Some(layout::BAR + 1));
        assert!(matches!(
            p.request,
            Some(StationInput::Execute(_, "Collected one"))
        ));
        assert_eq!(p.layout.item(0), Some(Item::Wood));
    }

    #[test]
    fn recipe_key_and_button_only_request_a_change_when_an_alternative_exists() {
        use solfall_console::{Action::Station, station::Command::Select};
        use solfall_sim::{Factory, StationKind, Tile};

        for kind in [StationKind::Bender, StationKind::Wiremill] {
            let mut f = Factory::default();
            f.progress.studies.extend(kind.unlock());
            for &(item, count) in kind.cost() {
                f.inventory.add(item, count);
            }
            let id = f.place(kind, Tile::default()).unwrap();
            let mut pack = Pack {
                machine: Some(Snapshot::read(&f, id).unwrap()),
                ..default()
            };
            assert_eq!(pack.keyboard(&keys(&[KeyR])), None);
            let keyboard = pack.request.take();
            pack.choose(Action::NextRecipe, false);
            for request in [keyboard, pack.request] {
                if kind == StationKind::Bender {
                    assert!(request.is_none());
                } else {
                    let Some(StationInput::Execute(action, _)) = request else {
                        panic!("Expected a wiremill recipe change");
                    };
                    assert_eq!(
                        action,
                        Station(Select {
                            id,
                            expected: Some(Recipe::CopperWire),
                            recipe: Recipe::TinWire,
                        })
                    );
                }
            }
        }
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
        assert_eq!(
            f.pack.layout.wear(f.pack.layout.find(Item::Pick).unwrap()),
            47
        );
    }

    #[test]
    fn search_consumes_actions_and_escape_cancels_one_gesture() {
        let mut f = field();
        f.pack.keyboard(&keys(&[ControlLeft, KeyF]));
        for key in [KeyP, KeyI, KeyC, KeyK, Digit1, Backspace] {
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
    fn losing_focus_releases_the_drag_and_preserves_the_original_stack() {
        let mut f = field();
        f.message_in_pack = true;
        let before = f.pack.layout.clone();
        let mut mouse = ButtonInput::default();
        mouse.press(MouseButton::Left);
        f.pack.pointer(Some(Action::Slot(2)), &mouse, false, 0);
        assert!(f.pack.grab.is_some() && f.pack.stroke.is_some());
        let mut app = App::new();
        app.insert_resource(f)
            .insert_resource(Session {
                pack: true,
                background: true,
                ..default()
            })
            .insert_resource(keys(&[Digit1]))
            .add_event::<KeyboardInput>()
            .add_systems(Update, input);
        app.update();
        let p = &app.world().resource::<Field>().pack;
        assert!(p.grab.is_none() && p.stroke.is_none());
        assert!(p.request.is_none() && p.last_click.is_none());
        assert_eq!(p.layout, before);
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
        assert_eq!(f.pack.visible(f.pack.cursor), Some(Item::Wood));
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
        assert_eq!(
            f.pack.layout.wear(f.pack.layout.find(Item::Pick).unwrap()),
            47
        );
    }

    #[test]
    fn bulk_transfer_spends_unlocked_bar_units_before_locked_pack_units() {
        let mut p = field().pack;
        assert_eq!(p.layout.pour(0, layout::BAR, 4), 4);
        p.layout.toggle_lock(0);
        assert_eq!(p.unlocked_count(Item::Wood), 4);
        p.spent(Item::Wood, 4);
        assert_eq!(p.layout.count(0), 5);
        assert!(p.layout.locked(0));
        assert_eq!(p.layout.held(), None);
    }

    #[test]
    fn search_all_leaves_the_previous_category_and_navigates_recipes() {
        let mut p = field().pack;
        p.choose(Action::Filter(Category::Tools), false);
        p.keyboard(&keys(&[ControlLeft, KeyF]));
        p.edit_search(KeyC, "Steel plate");
        p.edit_search(Enter, "");
        assert_eq!(p.recipe(), Some(Recipe::SteelPlate));
        p.keyboard(&keys(&[KeyR]));
        assert_eq!(p.recipe(), Some(Recipe::PressPlate));
        p.choose(Action::Ingredient(0), false);
        assert_eq!(p.visible(p.cursor), Some(Item::Steel));
        p.keyboard(&keys(&[Backspace]));
        assert_eq!(p.visible(p.cursor), Some(Item::SteelPlate));
    }
}
