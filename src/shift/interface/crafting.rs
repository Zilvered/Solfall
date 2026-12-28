//! Standalone tool and workbench recipes. The inventory can point here but
//! only an action inside this screen can spend materials.
mod view;
use super::*;
use solfall_sim::StationKind;

pub(in crate::shift) use view::{refresh, setup};

const HAND: &[Recipe] = &[
    Recipe::Pick,
    Recipe::Hammer,
    Recipe::Axe,
    Recipe::Shovel,
    Recipe::IronPick,
    Recipe::IronAxe,
    Recipe::IronShovel,
];
const PAGE: usize = 10;

#[derive(Default)]
pub(in crate::shift) struct Menu {
    pub(in crate::shift) open: bool,
    bench: bool,
    cursor: usize,
    pub(in crate::shift) maximum: bool,
}

#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::shift) enum Action {
    Hand,
    Bench,
    Next,
    Back,
    Select(usize),
    Craft,
    Max,
    Repeat,
    Pin,
    Pack,
    Close,
}

impl Menu {
    fn recipes(&self) -> &'static [Recipe] {
        if self.bench {
            StationKind::Workbench.recipes()
        } else {
            HAND
        }
    }

    fn page(&self) -> usize {
        self.cursor / PAGE
    }

    fn card(&self, slot: usize) -> Option<Recipe> {
        self.recipes().get(self.page() * PAGE + slot).copied()
    }

    fn selected(&self) -> Recipe {
        self.recipes()[self.cursor]
    }

    pub(in crate::shift) fn select(&mut self, recipe: Recipe) {
        if recipe.craftable() {
            self.bench = !recipe.by_hand();
            self.cursor = self
                .recipes()
                .iter()
                .position(|&r| r == recipe)
                .unwrap_or(0);
        }
    }

    fn page_by(&mut self, forward: bool) {
        let pages = self.recipes().len().div_ceil(PAGE);
        let target = (self.page() + if forward { 1 } else { pages - 1 }) % pages;
        self.cursor = (target * PAGE + self.cursor % PAGE).min(self.recipes().len() - 1);
    }

    fn key(&self, keys: &ButtonInput<KeyCode>) -> Option<Action> {
        use KeyCode::*;
        if let Some(n) = pack::number(keys) {
            return self.card(n).map(|_| Action::Select(n));
        }
        for (key, action) in [
            (KeyH, Action::Hand),
            (KeyW, Action::Bench),
            (BracketLeft, Action::Back),
            (BracketRight, Action::Next),
            (Enter, Action::Craft),
            (NumpadEnter, Action::Craft),
            (Space, Action::Repeat),
            (KeyP, Action::Pin),
        ] {
            if keys.just_pressed(key) {
                return Some(action);
            }
        }
        None
    }

    #[cfg(feature = "dev-mcp")]
    pub(in crate::shift) fn report(&self) -> Option<serde_json::Value> {
        self.open.then(|| serde_json::json!({"bench":self.bench, "recipe":self.selected().name(), "page":self.page()}))
    }
}

impl Field {
    pub(crate) fn crafting_open(&self) -> bool {
        self.crafting.open
    }

    pub(crate) fn set_crafting(&mut self, open: bool) {
        if self.crafting.open != open {
            self.crafting.open = open;
            self.action = None;
            self.message.clear();
            self.revision += 1;
            if open {
                self.cancel_pack_gesture();
                self.cancel_tool();
            }
        }
    }

    pub(in crate::shift) fn near_bench(&self, feet: Vec3) -> bool {
        self.works
            .factory
            .stations
            .iter()
            .any(|(&id, s)| s.kind == StationKind::Workbench && self.works.reachable(feet, id))
    }

    fn craft_input(&mut self, session: &mut Session, action: Action, quick: bool, shift: bool) {
        self.revision += 1;
        let m = &mut self.crafting;
        m.maximum = shift || action == Action::Max;
        match action {
            Action::Close | Action::Pack => {
                session.pack = action == Action::Pack;
                self.set_crafting(false);
            }
            Action::Hand | Action::Bench => {
                m.bench = action == Action::Bench;
                m.cursor = 0;
                self.message.clear();
            }
            Action::Back | Action::Next => {
                m.page_by(action == Action::Next);
                self.message.clear();
            }
            Action::Select(n) => {
                if let Some(recipe) = m.card(n) {
                    m.select(recipe);
                    self.message.clear();
                    if quick {
                        self.action = Some(recipe);
                    }
                }
            }
            Action::Pin => {
                let r = m.selected();
                let pin = &mut self.pack.layout.pinned;
                *pin = (*pin != Some(r)).then_some(r);
            }
            Action::Craft | Action::Max => self.action = Some(m.selected()),
            Action::Repeat => {
                if let Some(previous) = self.pack.previous {
                    m.select(previous);
                    self.action = Some(previous);
                }
            }
        }
    }
}

pub(in crate::shift) fn input(
    mut session: ResMut<Session>,
    mut field: ResMut<Field>,
    keys: Res<ButtonInput<KeyCode>>,
    wheel: Option<Res<bevy::input::mouse::AccumulatedMouseScroll>>,
    buttons: Query<(&Action, &Interaction), Changed<Interaction>>,
) {
    use KeyCode::*;
    let f = &mut *field;
    if session.paused
        || !session.pack
        || !f.crafting.open
        || !f.message_in_pack
        || keys.any_just_pressed([KeyV, Tab, Escape, KeyE])
    {
        return;
    }
    let pressed = buttons
        .iter()
        .find_map(|(&a, &i)| (i == Interaction::Pressed).then_some(a));
    let key = f.crafting.key(&keys);
    if let Some(action) = key.or(pressed) {
        f.craft_input(
            &mut session,
            action,
            key.is_some(),
            keys.any_pressed([ShiftLeft, ShiftRight]),
        );
        return;
    }
    let wheel = wheel.map_or(0., |w| w.delta.y);
    if wheel != 0. {
        f.crafting.page_by(wheel < 0.);
        f.message.clear();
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
            let m = &mut f.crafting;
            m.cursor = (m.cursor as isize + delta).rem_euclid(m.recipes().len() as isize) as usize;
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
    fn every_craftable_recipe_has_a_unique_visible_card_and_key() {
        let mut menu = Menu::default();
        for &r in Recipe::ALL {
            let count = HAND
                .iter()
                .chain(StationKind::Workbench.recipes())
                .filter(|&&listed| listed == r)
                .count();
            assert_eq!(count, usize::from(r.craftable()), "{}", r.name());
            if !r.craftable() {
                continue;
            }
            menu.select(r);
            assert_eq!(menu.selected(), r);
            assert_eq!(menu.card(menu.cursor % PAGE), Some(r));
            assert_eq!(menu.bench, !r.by_hand());
            assert!(
                r.inputs().len() <= 4,
                "Every ingredient must fit on the bill"
            );
        }
    }

    #[test]
    fn short_last_page_cannot_select_a_hidden_recipe() {
        let mut m = Menu {
            bench: true,
            cursor: PAGE - 1,
            ..default()
        };
        let n = m.recipes().len();
        m.page_by(false);
        assert_eq!(m.cursor, n - 1);
        assert_eq!(m.card(n % PAGE), None);
        m.page_by(true);
        assert_eq!(m.page(), 0);
        assert!(m.card(0).is_some());
    }
}
