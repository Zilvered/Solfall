//! Standalone tool and workbench recipes. The inventory can point here but
//! only an action inside this screen can spend materials.
mod view;
use super::*;
use solfall_sim::StationKind;

pub(in crate::shift) use view::{refresh, setup};

const BENCHES: [StationKind; 3] = [
    StationKind::Workbench,
    StationKind::MechanicalBench,
    StationKind::EngineeringBench,
];
const VISIBLE: usize = 10;
const COLUMNS: usize = 2;

#[derive(Default)]
pub(in crate::shift) struct Menu {
    pub(in crate::shift) open: bool,
    tab: usize,
    cursor: usize,
    needs_choice: bool,
    first: usize,
    query: String,
    typing: bool,
    ready: bool,
    filtered: Option<Vec<Recipe>>,
    filtered_at: Option<(u64, Vec3)>,
    pub(in crate::shift) maximum: bool,
    pub(in crate::shift) stack: bool,
}

#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::shift) enum Action {
    Tab(usize),
    Search,
    Clear,
    Ready,
    Select(usize),
    Scroll(isize),
    Craft,
    Max,
    Repeat,
    Pin,
    Pack,
    Close,
}

impl Menu {
    fn all(&self) -> &'static [Recipe] {
        BENCHES[self.tab].recipes()
    }
    fn recipes(&self) -> &[Recipe] {
        self.filtered.as_deref().unwrap_or_else(|| self.all())
    }
    fn card(&self, slot: usize) -> Option<Recipe> {
        self.recipes().get(self.first + slot).copied()
    }
    fn selected(&self) -> Option<Recipe> {
        self.recipes()
            .get(self.cursor)
            .copied()
            .filter(|_| !self.needs_choice)
    }
    fn clear(&mut self) {
        self.first = 0;
        self.cursor = 0;
        self.needs_choice = false;
        self.typing = false;
        self.query.clear();
        self.ready = false;
        self.filtered = None;
        self.filtered_at = None;
    }
    fn reveal(&mut self, idx: usize) {
        self.needs_choice = false;
        self.cursor = idx.min(self.recipes().len().saturating_sub(1));
        let start = self.cursor / COLUMNS * COLUMNS;
        self.first = self
            .first
            .min(start)
            .max((start + COLUMNS).saturating_sub(VISIBLE));
        self.first = self.first.min(self.last_start());
    }
    fn last_start(&self) -> usize {
        self.recipes()
            .len()
            .saturating_sub(VISIBLE)
            .div_ceil(COLUMNS)
            * COLUMNS
    }
    fn scroll(&mut self, rows: isize) {
        self.first = self
            .first
            .saturating_add_signed(rows * COLUMNS as isize)
            .min(self.last_start());
        // Never change the selected output just because the grid scrolled.
    }
    pub(in crate::shift) fn select(&mut self, recipe: Recipe) {
        if let Some(tab) = BENCHES.iter().position(|&b| Some(b) == recipe.bench()) {
            self.clear();
            self.tab = tab;
            self.reveal(self.all().iter().position(|&r| r == recipe).unwrap_or(0));
        }
    }
    fn key(&self, keys: &ButtonInput<KeyCode>) -> Option<Action> {
        use KeyCode::*;
        if let Some(n) = pack::number(keys) {
            return self.card(n).map(|_| Action::Select(n));
        }
        if keys.any_pressed([ControlLeft, ControlRight]) && keys.just_pressed(KeyF) {
            return Some(Action::Search);
        }
        [
            (KeyW, Action::Tab(0)),
            (KeyM, Action::Tab(1)),
            (KeyG, Action::Tab(2)),
            (Enter, Action::Craft),
            (NumpadEnter, Action::Craft),
            (Space, Action::Repeat),
            (KeyP, Action::Pin),
        ]
        .into_iter()
        .find_map(|(key, action)| keys.just_pressed(key).then_some(action))
    }
    #[cfg(feature = "dev-mcp")]
    pub(in crate::shift) fn report(&self) -> Option<serde_json::Value> {
        self.open.then(|| serde_json::json!({
            "bench":true, "station":BENCHES[self.tab].name(), "recipe":self.selected().map(Recipe::name),
            "first": self.first, "search": self.query, "craftable":self.ready,
            "visible":self.recipes().iter().skip(self.first).take(VISIBLE).map(|r|r.name()).collect::<Vec<_>>()
        }))
    }
}

fn available(f: &Field, r: Recipe, bench: Option<StationKind>) -> Result<u32, String> {
    if !f.works.factory.allows_recipe(r) {
        return Err(solfall_sim::DEMO_LIMIT.into());
    }
    if let Some(gate) = r.unlock()
        && !f.works.factory.progress.researched(gate)
    {
        return Err(format!("Study {} first", gate.name()));
    }
    if let Some(tier) = r.bench()
        && !bench.is_some_and(|b| b.supports_bench(tier))
    {
        let exists = f.works.factory.stations.values().any(|s| s.kind == tier);
        return Err(if exists {
            format!("Move closer to {}", tier.name())
        } else if let Some(study) = tier.unlock()
            && !f.works.factory.progress.researched(study)
        {
            format!("Study {} first", study.name())
        } else if tier == StationKind::Workbench {
            "B   Build Workbench with 4 wood".into()
        } else {
            format!("B   Build {}", tier.name())
        });
    }
    f.craft_limit(r)
}

impl Field {
    pub(crate) fn crafting_open(&self) -> bool {
        self.crafting.open
    }
    pub(crate) fn editing_recipe_search(&self) -> bool {
        self.crafting.open && self.crafting.typing
    }
    pub(crate) fn set_crafting(&mut self, open: bool) {
        if self.crafting.open != open {
            self.crafting.open = open;
            self.crafting.typing = false;
            self.action = None;
            self.message.clear();
            self.revision += 1;
            if open {
                self.cancel_pack_gesture();
                self.cancel_tool();
            }
        }
    }
    pub(in crate::shift) fn open_workbench(&mut self, kind: StationKind) {
        self.set_crafting(true);
        self.crafting.select(kind.recipes()[0]);
        self.cue = Some(solfall::sound::Cue::Button);
        self.revision += 1;
    }
    fn nearby_bench(&self, feet: Vec3, kind: StationKind) -> Option<StationKind> {
        self.works
            .factory
            .stations
            .iter()
            .any(|(&id, s)| s.kind == kind && self.works.reachable(feet, id))
            .then_some(kind)
    }
    fn filter_recipes(&mut self, feet: Vec3) {
        let m = &self.crafting;
        if m.filtered_at == Some((self.revision, feet)) {
            return;
        }
        let filtered = if m.query.is_empty() && !m.ready && !self.works.factory.is_demo() {
            None
        } else {
            let access = if m.ready {
                self.nearby_bench(feet, BENCHES[m.tab])
            } else {
                None
            };
            let search = m.query.to_lowercase();
            Some(
                m.all()
                    .iter()
                    .copied()
                    .filter(|r| {
                        self.works.factory.allows_recipe(*r)
                            && (!m.ready || available(self, *r, access).is_ok())
                            && (search.is_empty()
                                || r.name().to_lowercase().contains(&search)
                                || r.output().0.name().to_lowercase().contains(&search))
                    })
                    .collect(),
            )
        };
        let m = &mut self.crafting;
        m.filtered_at = Some((self.revision, feet));
        if filtered == m.filtered {
            return;
        }
        let selected = m.selected();
        m.filtered = filtered;
        let index = m
            .recipes()
            .iter()
            .position(|&r| Some(r) == selected)
            .unwrap_or(0);
        m.reveal(index);
    }
    fn craft_input(&mut self, session: &mut Session, action: Action, quick: bool, shift: bool) {
        self.revision += 1;
        self.message.clear();
        let m = &mut self.crafting;
        m.maximum = action == Action::Max;
        m.stack = shift && !m.maximum;
        m.typing = action == Action::Search;
        match action {
            Action::Close | Action::Pack => {
                session.pack = action == Action::Pack;
                self.set_crafting(false);
            }
            Action::Tab(tab) => {
                m.tab = tab;
                m.clear();
            }
            Action::Clear => m.clear(),
            Action::Search => {}
            Action::Ready => m.ready = !m.ready,
            Action::Scroll(rows) => m.scroll(rows),
            Action::Select(n) => {
                if let Some(r) = m.card(n) {
                    m.cursor = m.first + n;
                    m.needs_choice = false;
                    if quick {
                        self.action = Some(r);
                    }
                }
            }
            Action::Pin => {
                if let Some(r) = m.selected() {
                    let pin = &mut self.pack.layout.pinned;
                    *pin = (*pin != Some(r)).then_some(r);
                }
            }
            Action::Craft | Action::Max => self.action = m.selected(),
            Action::Repeat => {
                if let Some(previous) = self.pack.previous
                    && self.works.factory.allows_recipe(previous)
                {
                    m.select(previous);
                    self.action = Some(previous);
                }
            }
        }
    }
    pub(in crate::shift) fn craft_here(
        &mut self,
        recipe: Recipe,
        feet: Vec3,
    ) -> Result<String, String> {
        let count = available(
            self,
            recipe,
            recipe
                .bench()
                .and_then(|kind| self.nearby_bench(feet, kind)),
        )?;
        let made = if self.crafting.stack {
            let (out, units) = recipe.output();
            let batches = count.min(pack::layout::limit(out) / units);
            if batches == 0 {
                return Err("No complete batch fits in a stack".into());
            }
            self.craft_batches(recipe, batches)
        } else {
            self.craft(recipe, self.crafting.maximum)
        }?;
        if self.crafting.ready {
            // Spending the last affordable batch can remove the selected card.
            // Rebuild now, before rendering, and never redirect a second click.
            self.crafting.filtered_at = None;
            self.filter_recipes(feet);
            self.crafting.needs_choice = self.crafting.selected() != Some(recipe);
        }
        Ok(made)
    }
}

pub(in crate::shift) fn input(
    mut session: ResMut<Session>,
    mut field: ResMut<Field>,
    player: Res<crate::Player>,
    keys: Res<ButtonInput<KeyCode>>,
    wheel: Option<Res<bevy::input::mouse::AccumulatedMouseScroll>>,
    buttons: Query<(&Action, &Interaction), Changed<Interaction>>,
    mut text: EventReader<bevy::input::keyboard::KeyboardInput>,
) {
    use KeyCode::*;
    let f = &mut *field;
    if session.paused || session.background || !session.pack || !f.crafting.open {
        text.clear();
        return;
    }
    let feet = player.motion.feet;
    f.filter_recipes(feet);
    if !f.message_in_pack {
        text.clear();
        return;
    }
    let pressed = buttons
        .iter()
        .find_map(|(&a, &i)| (i == Interaction::Pressed).then_some(a));
    if f.crafting.typing && pressed.is_none() {
        for event in text.read().filter(|e| e.state.is_pressed()) {
            match event.key_code {
                Enter | NumpadEnter | Escape => f.crafting.typing = false,
                Backspace => {
                    f.crafting.query.pop();
                }
                _ if !keys.any_pressed([ControlLeft, ControlRight, AltLeft, AltRight]) => {
                    let remaining = 22usize.saturating_sub(f.crafting.query.chars().count());
                    f.crafting.query.extend(
                        event
                            .text
                            .as_deref()
                            .unwrap_or("")
                            .chars()
                            .filter(|c| !c.is_control())
                            .take(remaining),
                    );
                }
                _ => {}
            }
            f.revision += 1;
            f.message.clear();
        }
        if keys.any_just_pressed([Enter, NumpadEnter, Escape]) {
            f.crafting.typing = false;
            f.revision += 1;
        }
        f.filter_recipes(feet);
        return;
    }
    text.clear();
    if keys.any_just_pressed([KeyV, Tab, Escape, KeyE]) {
        return;
    }
    let key = f.crafting.key(&keys);
    if let Some(action) = key.or(pressed) {
        f.craft_input(
            &mut session,
            action,
            key.is_some(),
            keys.any_pressed([ShiftLeft, ShiftRight]),
        );
        f.filter_recipes(feet);
        return;
    }
    let scroll = wheel.map_or(0., |w| w.delta.y);
    let m = &mut f.crafting;
    let n = m.recipes().len();
    if n == 0 {
        return;
    }
    if scroll != 0. || keys.any_just_pressed([PageDown, PageUp, BracketLeft, BracketRight]) {
        let rows = if scroll != 0. {
            if scroll < 0. { 1 } else { -1 }
        } else if keys.any_just_pressed([PageDown, BracketRight]) {
            5
        } else {
            -5
        };
        m.scroll(rows);
        f.revision += 1;
        return;
    }
    for (key, delta) in [
        (ArrowLeft, -1),
        (ArrowRight, 1),
        (ArrowUp, -2),
        (ArrowDown, 2),
    ] {
        if keys.just_pressed(key) {
            m.reveal((m.cursor as isize + delta).rem_euclid(n as isize) as usize);
            f.message.clear();
            f.revision += 1;
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn demo_hides_green_samples_even_after_electrical_theory() {
        let mut f = Field::default();
        f.works.factory = solfall_sim::Factory::first_plate_demo();
        f.works
            .factory
            .progress
            .studies
            .insert(solfall_sim::Study::ElectricalTheory);
        f.open_workbench(StationKind::EngineeringBench);
        f.filter_recipes(Vec3::ZERO);
        assert_eq!(f.crafting.selected(), Some(Recipe::Graphite));
        assert!(f.crafting.recipes().contains(&Recipe::Piston));
        assert!(!f.crafting.recipes().contains(&Recipe::GreenSample));
        f.crafting.query = "electrical sample".into();
        f.revision += 1;
        f.filter_recipes(Vec3::ZERO);
        assert!(f.crafting.recipes().is_empty());
        assert_eq!(
            f.craft_here(Recipe::GreenSample, Vec3::ZERO).unwrap_err(),
            solfall_sim::DEMO_LIMIT
        );
    }

    #[test]
    fn spending_the_last_pick_does_not_let_the_next_click_make_a_hammer() {
        let mut field = Field::default();
        let mut session = Session::default();
        for (item, count) in [(Item::Stone, 3), (Item::Wood, 4), (Item::Fiber, 2)] {
            field.works.factory.inventory.add(item, count);
        }
        assert!(
            field
                .craft_here(Recipe::Pick, Vec3::ZERO)
                .unwrap_err()
                .contains("Build Workbench")
        );
        field.works.factory.inventory.add(Item::Wood, 4);
        let id = field
            .works
            .factory
            .place(StationKind::Workbench, solfall_sim::Tile::default())
            .unwrap();
        field.works.turns.insert(id, 0);
        field.works.levels.insert(id, 0.);
        assert!(
            field
                .craft_here(Recipe::Pick, Vec3::X * 50.)
                .unwrap_err()
                .contains("Move closer")
        );
        field.craft_input(&mut session, Action::Ready, false, false);
        field.filter_recipes(Vec3::ZERO);
        assert_eq!(field.crafting.selected(), Some(Recipe::Pick));
        field.craft_here(Recipe::Pick, Vec3::ZERO).unwrap();
        assert_eq!(field.crafting.recipes().first(), Some(&Recipe::Hammer));
        assert_eq!(field.crafting.selected(), None);
        field.craft_input(&mut session, Action::Craft, false, false);
        assert!(field.action.is_none());
        field.craft_input(&mut session, Action::Select(0), false, false);
        assert_eq!(field.crafting.selected(), Some(Recipe::Hammer));
    }

    #[test]
    fn adjacent_benches_keep_their_own_recipes_and_reach() {
        use StationKind::{MechanicalBench, Workbench};
        let mut field = Field::default();
        for (x, kind, first) in [
            (0, Workbench, Recipe::Pick),
            (2, MechanicalBench, Recipe::Pipe),
        ] {
            for &(item, amount) in kind.cost() {
                field.works.factory.inventory.add(item, amount);
            }
            let id = field
                .works
                .factory
                .place(kind, solfall_sim::Tile::new(x, 0, 0))
                .unwrap();
            field.works.turns.insert(id, 0);
            field.works.levels.insert(id, 0.);
            field.open_workbench(kind);
            assert_eq!(field.crafting.selected(), Some(first));
            assert_eq!(field.crafting.recipes(), kind.recipes());
        }
        field.works.factory.inventory.add(Item::Wood, 1);
        field.works.factory.inventory.add(Item::Bronze, 2);
        let between = Vec3::X * 2.;
        assert!(field.craft_here(Recipe::Pipe, -Vec3::X * 5.).is_err());
        field.craft_here(Recipe::Pipe, between).unwrap();
        field.craft_here(Recipe::Plank, between).unwrap();
    }

    #[test]
    fn every_craftable_recipe_has_a_unique_visible_card_and_key() {
        let mut menu = Menu::default();
        for &r in Recipe::ALL {
            let count = BENCHES
                .into_iter()
                .flat_map(StationKind::recipes)
                .filter(|&&listed| listed == r)
                .count();
            assert_eq!(count, usize::from(r.craftable()), "{}", r.name());
            if !r.craftable() {
                continue;
            }
            menu.select(r);
            assert_eq!(menu.selected(), Some(r));
            assert_eq!(menu.card(menu.cursor - menu.first), Some(r));
            assert_eq!(Some(BENCHES[menu.tab]), r.bench());
            assert!(
                r.inputs().len() <= 4,
                "Every ingredient must fit on the bill"
            );
        }
    }

    #[test]
    fn scrolling_keeps_the_inspected_recipe_and_never_exposes_invalid_keys() {
        let mut m = Menu::default();
        let recipe = m.selected();
        m.scroll(1);
        assert_eq!(m.first, COLUMNS);
        m.scroll(1000);
        assert_eq!(m.card(VISIBLE - 1), m.recipes().last().copied());
        assert_eq!(m.selected(), recipe);
        m.scroll(-1000);
        assert_eq!(m.first, 0);
        m.filtered = Some(Vec::new());
        assert!(m.card(0).is_none() && m.selected().is_none());
    }
}
