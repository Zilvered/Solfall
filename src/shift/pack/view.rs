//! Inventory, shortcut management and the searchable recipe reference.
mod crusher_icon;
mod machine;
mod machine_icon;
use super::*;
use crate::hud::Fonts;
use crate::shift::interface::{Group, HudIcons};
use bevy::{
    ecs::hierarchy::ChildSpawnerCommands,
    ui::{
        FocusPolicy,
        Val::{Percent, Px},
    },
};
use machine::{Readout, Section};

const fn rgb(c: u32) -> Color {
    Color::srgb_u8((c >> 16) as u8, (c >> 8) as u8, c as u8)
}
const INK: Color = rgb(0x101d26);
const BAY: Color = rgb(0x162931);
const FRAME: Color = rgb(0x46616e);
const HOVER: Color = rgb(0x274651);
const SELECTED: Color = rgb(0x49391e);
const GOLD: Color = rgb(0xffc45d);
const CREAM: Color = rgb(0xfff2da);
const MUTED: Color = rgb(0xb6cbd0);
const TEAL: Color = rgb(0x6ed9c7);
const BAD: Color = rgb(0xff9a77);

#[derive(Component, Clone, Copy)]
pub(super) enum Place {
    Slot(usize),
    Shortcut(usize),
    Selected,
    Drag,
    Input,
    Machine(solfall_sim::StationKind),
    Supply(usize),
    Choice(usize),
    Output,
    Ingredient(usize),
}

#[derive(Component, Clone, Copy)]
enum Label {
    Count(Place),
    Machine(Readout),
    Batch,
    Search,
    Auto,
    Restock,
    Make,
    Heading,
    Hint,
    Notice,
    Name,
    Source,
    Detail,
    Requirement(usize),
    Pin,
    Uses,
    Lock,
}

#[derive(Component)]
struct Padlock(Place);

#[derive(Component)]
struct DragPreview;

fn row(gap: f32) -> Node {
    Node {
        align_items: AlignItems::Center,
        column_gap: Px(gap),
        ..default()
    }
}
fn col(gap: f32) -> Node {
    Node {
        flex_direction: FlexDirection::Column,
        row_gap: Px(gap),
        ..default()
    }
}
fn center() -> Node {
    Node {
        align_items: AlignItems::Center,
        justify_content: JustifyContent::Center,
        ..default()
    }
}

fn control(
    p: &mut ChildSpawnerCommands,
    fonts: &Fonts,
    action: Action,
    text: &str,
    width: f32,
    label: Option<Label>,
) {
    let tab = matches!(action, Action::Filter(_));
    p.spawn((
        action,
        Button,
        RelativeCursorPosition::default(),
        Node {
            width: Px(width),
            max_width: Percent(100.),
            height: Px(40.),
            border: if tab {
                UiRect::bottom(Px(4.))
            } else {
                UiRect::all(Px(1.5))
            },
            overflow: Overflow::clip(),
            ..center()
        },
        BorderColor(FRAME),
        BackgroundColor(BAY),
    ))
    .with_children(|p| {
        let mut t = p.spawn(fonts.label(text, if tab { 23. } else { 20. }, true, CREAM));
        if let Some(l) = label {
            t.insert(l);
        }
    });
}

fn icon(p: &mut ChildSpawnerCommands, place: Place, side: Val) {
    p.spawn((
        place,
        Node {
            width: side,
            height: side,
            aspect_ratio: Some(1.),
            ..default()
        },
        FocusPolicy::Pass,
        ImageNode::default(),
    ));
}

fn slot(p: &mut ChildSpawnerCommands, fonts: &Fonts, place: Place) {
    let (action, slot_size) = match place {
        Place::Slot(n) => (Action::Slot(n), Val::Auto),
        Place::Supply(i) => (Action::Supply(i), Val::Auto),
        Place::Shortcut(n) => (Action::Shortcut(n), Px(83.)),
        _ => unreachable!(),
    };
    p.spawn((
        action,
        Button,
        RelativeCursorPosition::default(),
        Node {
            width: slot_size,
            height: slot_size,
            min_height: Px(0.),
            min_width: Px(0.),
            border: UiRect::all(Px(2.)),
            overflow: Overflow::clip(),
            ..center()
        },
        BorderColor(FRAME),
        BackgroundColor(BAY),
    ))
    .with_children(|p| {
        p.spawn((
            place,
            Node {
                height: Percent(89.),
                max_width: Percent(92.),
                aspect_ratio: Some(1.),
                ..default()
            },
            ImageNode::default(),
            FocusPolicy::Pass,
        ));
        if let Place::Shortcut(n) = place {
            p.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    top: Px(0.),
                    left: Px(5.),
                    ..default()
                },
                fonts.label(
                    if n == 10 {
                        "F"
                    } else {
                        ["1", "2", "3", "4", "5", "6", "7", "8", "9", "0"][n]
                    },
                    19.,
                    true,
                    GOLD,
                ),
            ));
        }
        if matches!(place, Place::Slot(_) | Place::Shortcut(_)) {
            p.spawn((
                Padlock(place),
                Node {
                    position_type: PositionType::Absolute,
                    right: Px(5.),
                    top: Px(10.),
                    width: Px(15.),
                    height: Px(13.),
                    ..center()
                },
                BackgroundColor(GOLD),
            ))
            .with_children(|lock| {
                lock.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        bottom: Px(10.),
                        width: Px(11.),
                        height: Px(10.),
                        border: UiRect::all(Px(3.)),
                        ..default()
                    },
                    BorderRadius::all(Px(5.)),
                    BorderColor(GOLD),
                ));
                lock.spawn((
                    Node {
                        width: Px(3.),
                        height: Px(6.),
                        ..default()
                    },
                    BackgroundColor(INK),
                ));
            });
        }
        p.spawn((
            Label::Count(place),
            Node {
                position_type: PositionType::Absolute,
                bottom: Px(1.),
                right: Px(3.),
                padding: UiRect::horizontal(Px(3.)),
                ..default()
            },
            BackgroundColor(Color::srgba_u8(9, 19, 24, 211)),
            fonts.label("", 21., true, CREAM),
        ));
        p.spawn((
            Section::Wear(place),
            Node {
                position_type: PositionType::Absolute,
                bottom: Px(0.),
                left: Px(0.),
                height: Px(4.),
                ..default()
            },
            BackgroundColor(TEAL),
        ));
    });
}

fn detail(p: &mut ChildSpawnerCommands, fonts: &Fonts) {
    p.spawn((
        Section::ItemDetail,
        Node {
            width: Px(338.),
            padding: UiRect::all(Px(16.)),
            border: UiRect::all(Px(2.)),
            justify_content: JustifyContent::SpaceBetween,
            ..col(4.)
        },
        BackgroundColor(BAY),
        BorderColor(FRAME),
    ))
    .with_children(|p| {
        p.spawn((
            Section::PackOnly,
            Node {
                flex_grow: 1.,
                min_height: Px(70.),
                ..center()
            },
        ))
        .with_children(|p| {
            icon(p, Place::Selected, Px(126.));
        });
        p.spawn((Label::Name, fonts.label("", 31., true, CREAM)));
        p.spawn((Label::Source, fonts.label("", 19., false, MUTED)));
        p.spawn((
            Node {
                height: Px(2.),
                margin: UiRect::vertical(Px(6.)),
                ..default()
            },
            BackgroundColor(FRAME),
        ));
        p.spawn((Label::Detail, fonts.label("", 21., true, GOLD)));
        for i in 0..4 {
            p.spawn((
                Action::Ingredient(i),
                Button,
                RelativeCursorPosition::default(),
                Node {
                    height: Px(32.),
                    ..row(8.)
                },
            ))
            .with_children(|p| {
                icon(p, Place::Ingredient(i), Px(29.));
                p.spawn((Label::Requirement(i), fonts.label("", 20., true, CREAM)));
            });
        }
        p.spawn(Node {
            justify_content: JustifyContent::SpaceBetween,
            ..row(6.)
        })
        .with_children(|p| {
            control(p, fonts, Action::Pin, "", 166., Some(Label::Pin));
            control(p, fonts, Action::Uses, "", 125., Some(Label::Uses));
        });
        control(p, fonts, Action::Make, "", 302., Some(Label::Make));
    });
}

pub(in crate::shift) fn setup(
    commands: &mut Commands,
    fonts: &Fonts,
    mut images: Option<ResMut<Assets<Image>>>,
) {
    tooltip::spawn(commands, fonts);
    commands
        .spawn((
            Group::Pack,
            GlobalZIndex(91),
            Node {
                display: Display::None,
                position_type: PositionType::Absolute,
                width: Percent(100.),
                height: Percent(100.),
                ..center()
            },
            BackgroundColor(Color::srgba_u8(4, 12, 17, 88)),
        ))
        .with_children(|p| {
            p.spawn((
                DragPreview,
                Place::Drag,
                ZIndex(10),
                FocusPolicy::Pass,
                ImageNode::default(),
                Node {
                    position_type: PositionType::Absolute,
                    width: Px(58.),
                    height: Px(58.),
                    ..default()
                },
            ));
            p.spawn((
                Node {
                    width: Percent(92.),
                    max_width: Px(1490.),
                    height: Percent(95.),
                    max_height: Px(860.),
                    padding: UiRect::axes(Px(18.), Px(13.)),
                    border: UiRect::all(Px(3.)),
                    ..col(9.)
                },
                BorderColor(FRAME),
                BackgroundColor(INK),
            ))
            .with_children(|p| {
                machine::storage(p, fonts);
                machine::setup(p, fonts, images.as_deref_mut());
                p.spawn((
                    Node {
                        height: Px(63.),
                        justify_content: JustifyContent::SpaceBetween,
                        border: UiRect::bottom(Px(2.)),
                        ..row(12.)
                    },
                    BorderColor(FRAME),
                ))
                .with_children(|p| {
                    p.spawn(Node {
                        width: Px(293.),
                        ..row(14.)
                    })
                    .with_children(|p| {
                        p.spawn((
                            Node {
                                height: Px(36.),
                                width: Px(6.),
                                ..default()
                            },
                            BackgroundColor(GOLD),
                        ));
                        p.spawn(fonts.label("Field pack", 42., true, CREAM));
                    });
                    p.spawn(row(6.)).with_children(|p| {
                        control(p, fonts, Action::Search, "", 315., Some(Label::Search));
                        control(p, fonts, Action::Clear, "Clear", 68., None);
                    });
                    p.spawn(row(10.)).with_children(|p| {
                        control(p, fonts, Action::Auto, "", 193., Some(Label::Auto));
                        control(p, fonts, Action::Close, "Esc   Close", 119., None);
                    });
                });
                p.spawn(Node {
                    column_gap: Px(18.),
                    flex_grow: 1.,
                    min_height: Px(0.),
                    flex_basis: Px(0.),
                    ..default()
                })
                .with_children(|p| {
                    p.spawn(Node {
                        flex_grow: 1.,
                        flex_basis: Px(0.),
                        min_width: Px(0.),
                        ..col(8.)
                    })
                    .with_children(|p| {
                        p.spawn(Node {
                            height: Px(41.),
                            ..row(6.)
                        })
                        .with_children(|p| {
                            for category in Category::ALL {
                                control(
                                    p,
                                    fonts,
                                    Action::Filter(category),
                                    category.name(),
                                    112.,
                                    None,
                                );
                            }
                            control(p, fonts, Action::Book, "Catalog", 101., None);
                            control(p, fonts, Action::Starred, "Favorites", 109., None);
                            p.spawn(Node {
                                flex_grow: 1.,
                                ..default()
                            });
                            p.spawn((Label::Heading, fonts.label("", 18., true, MUTED)));
                        });
                        p.spawn(Node {
                            display: Display::Grid,
                            flex_grow: 1.,
                            min_height: Px(0.),
                            flex_basis: Px(0.),
                            column_gap: Px(6.),
                            row_gap: Px(6.),
                            grid_template_columns: RepeatedGridTrack::flex(10, 1.),
                            grid_template_rows: RepeatedGridTrack::flex(5, 1.),
                            ..default()
                        })
                        .with_children(|p| {
                            for i in 0..PAGE_SIZE {
                                slot(p, fonts, Place::Slot(i));
                            }
                        });
                        p.spawn(Node {
                            height: Px(41.),
                            ..row(7.)
                        })
                        .with_children(|p| {
                            p.spawn((Label::Hint, fonts.label("", 18., true, MUTED)));
                            p.spawn(Node {
                                flex_grow: 1.,
                                ..default()
                            });
                            control(p, fonts, Action::Lock, "", 128., Some(Label::Lock));
                            control(p, fonts, Action::Sort, "S   Sort now", 138., None);
                        });
                    });
                    detail(p, fonts);
                    machine::supplies(p, fonts);
                });
                p.spawn((
                    Node {
                        height: Px(100.),
                        justify_content: JustifyContent::SpaceBetween,
                        border: UiRect::top(Px(2.)),
                        ..row(9.)
                    },
                    BorderColor(FRAME),
                ))
                .with_children(|p| {
                    p.spawn(fonts.label("HOTBAR", 20., true, GOLD));
                    for i in 0..10 {
                        slot(p, fonts, Place::Shortcut(i));
                    }
                    slot(p, fonts, Place::Shortcut(10));
                    p.spawn(col(4.)).with_children(|p| {
                        p.spawn(fonts.label("OFFHAND", 17., true, MUTED));
                        control(p, fonts, Action::Restock, "", 132., Some(Label::Restock));
                    });
                });
                p.spawn((
                    Label::Notice,
                    Node {
                        height: Px(26.),
                        overflow: Overflow::clip(),
                        ..default()
                    },
                    fonts.label("", 19., true, TEAL),
                ));
            });
        });
}
impl Pack {
    fn position(&self, place: Place) -> Option<usize> {
        match place {
            Place::Slot(i) if !self.book => Some(self.cursor / PAGE_SIZE * PAGE_SIZE + i),
            Place::Shortcut(i) => Some(layout::BAR + i),
            _ => None,
        }
    }

    fn active(&self) -> Option<Item> {
        self.visible(self.cursor)
    }
    pub(super) fn shown(&self, place: Place) -> Option<Item> {
        match place {
            Place::Slot(i) => self.visible(self.cursor / PAGE_SIZE * PAGE_SIZE + i),
            Place::Shortcut(i) => self.layout.item(layout::BAR + i),
            Place::Selected => self.active(),
            Place::Input => self.input_item(Action::Load),
            Place::Machine(_) => None,
            Place::Supply(i) => self.input_item(Action::Supply(i)),
            Place::Choice(i) => Some(self.listed_recipe(i)?.output().0),
            Place::Output => self.machine.as_ref()?.output,
            Place::Drag => self.grab.filter(|g| g.pointer).map(|g| g.item),
            Place::Ingredient(i) => {
                let item = self.active()?;
                if self.uses {
                    self.usage(item, i).map(|r| r.output().0)
                } else if let Some(r) = self.recipe() {
                    r.inputs().get(i).map(|&(k, _)| k)
                } else {
                    self.usage(item, i).map(|r| r.output().0)
                }
            }
        }
    }

    fn highlight(&self, action: Action) -> bool {
        match action {
            Action::Slot(n) => n == self.cursor % PAGE_SIZE,
            Action::Book => self.book && !self.starred,
            Action::Starred => self.book && self.starred,
            Action::Restock => !self.layout.manual_refill,
            Action::Auto => self.layout.auto_sort,
            Action::Load | Action::Supply(_) => self.input_item(action).is_some_and(|item| {
                Some(item) == self.grab.map(|g| g.item).or_else(|| self.active())
            }),
            Action::Output => self.machine.as_ref().is_some_and(|m| m.output_count > 0),
            Action::RecipeMenu => self.recipe_start.is_some(),
            Action::ChooseRecipe(i) => self
                .listed_recipe(i)
                .is_some_and(|r| self.machine.as_ref().is_some_and(|m| m.recipe == Some(r))),
            Action::Filter(category) => category == self.filter,
            Action::Search => self.typing,
            Action::Lock => !self.book && self.layout.locked(self.cursor),
            Action::Pin => self.recipe().is_some_and(|r| self.layout.pinned == Some(r)),
            Action::Uses => self.uses,
            Action::Shortcut(i) => self.layout.selected == i,
            _ => false,
        }
    }
}

fn caption(f: &Field, label: Label) -> (String, Color) {
    let p = &f.pack;
    let bag = &f.works.factory.inventory;
    let item = p.active();
    let recipe = p.recipe();
    let show_uses = recipe.is_none() || p.uses;
    match label {
        Label::Machine(which) => which.text(f),
        Label::Batch => (String::new(), GOLD),
        Label::Count(Place::Supply(i)) => {
            let remaining = p.in_storage(i);
            (
                if remaining == 0 {
                    String::new()
                } else {
                    remaining.to_string()
                },
                CREAM,
            )
        }
        Label::Count(place) => {
            if let Place::Shortcut(i) = place
                && p.layout.blueprint(i).is_some()
            {
                return ("Build".into(), TEAL);
            }
            let Some(k) = p.shown(place) else {
                return (String::new(), MUTED);
            };
            let n = p.position(place).map_or_else(
                || bag.get(k),
                |slot| {
                    p.layout.count(slot).saturating_sub(
                        p.grab
                            .filter(|g| g.source == Source::Pack(slot))
                            .map_or(0, |g| g.amount),
                    )
                },
            );
            if n == 0 && (p.book || p.grab.is_some()) {
                return (String::new(), MUTED);
            }
            let text = match n {
                1_000_000.. => format!("{}M", n / 1_000_000),
                10_000.. => format!("{}k", n / 1000),
                _ => n.to_string(),
            };
            (text, if n == 0 { BAD } else { CREAM })
        }
        Label::Search if p.typing => (format!("{}|", p.search), GOLD),
        Label::Search if !p.search.is_empty() => (p.search.clone(), CREAM),
        Label::Search => ("Ctrl + F     Search all".into(), MUTED),
        Label::Auto if p.layout.auto_sort => ("O   Auto-sort   ON".into(), TEAL),
        Label::Auto => ("O   Auto-sort   OFF".into(), CREAM),
        Label::Restock => (
            if p.layout.manual_refill {
                "Refill off"
            } else {
                "Refill on"
            }
            .into(),
            TEAL,
        ),
        Label::Make => {
            let action = match (p.machine.as_ref(), recipe) {
                (Some(m), _) if m.kind.storage() => "M   Back to pack",
                (Some(_), _) => "M   Fill machine",
                (None, Some(r)) if r.craftable() => "M    Open in Crafting",
                _ => "V    Crafting",
            };
            (action.into(), TEAL)
        }
        Label::Heading => {
            let pages = p.pages();
            if pages > 1 {
                (
                    format!("[ ]   Page {} / {}", p.cursor / PAGE_SIZE + 1, pages),
                    MUTED,
                )
            } else {
                let count = if p.book {
                    p.catalog().count()
                } else {
                    bag.iter()
                        .filter(|&(k, _)| p.filter.matches(k, &p.search))
                        .count()
                };
                let suffix = if count == 1 { "" } else { "s" };
                (format!("{count} item type{suffix}"), MUTED)
            }
        }
        Label::Hint if p.typing => ("Enter   Finish search     /     Esc   Clear".into(), TEAL),
        Label::Hint if p.recipe_start.is_some() => (
            "Click a recipe or press its number   /   Esc   Cancel".into(),
            GOLD,
        ),
        Label::Hint if p.grab.is_some() => (
            format!(
                "{} × {}   /   Esc   Cancel",
                p.grab.unwrap().amount,
                p.grab.unwrap().item.name()
            ),
            GOLD,
        ),
        Label::Hint if p.book => (
            "R  Recipes    U  Uses    A  Favorite    Backspace  Back".into(),
            TEAL,
        ),
        Label::Hint if p.storage() => (
            "Shift-click to move   /   Right-click to split".into(),
            TEAL,
        ),
        Label::Hint if p.machine.is_some() => {
            let m = p.machine.as_ref().unwrap();
            let help = match (p.supply(0), m.next_recipe) {
                (Some(_), Some(_)) => {
                    "G   Load one   /   Shift-click   Load stack   /   R   Next recipe"
                }
                (Some(_), None) => {
                    "G   Load one   /   Shift-click   Load stack   /   2   Inventory"
                }
                (None, Some(_)) => "R   Next recipe   /   2   Inventory",
                (None, None) => "2   Inventory   /   H   Details",
            };
            (help.into(), TEAL)
        }
        Label::Hint if p.layout.builds.iter().any(Option::is_some) => (
            "Right-click a build to clear   /   Drop a stack to replace".into(),
            TEAL,
        ),
        Label::Hint => (
            "Click   Move   /   Right   Split   /   Shift   Quick move".into(),
            MUTED,
        ),
        Label::Lock => (
            if !p.book && p.layout.locked(p.cursor) {
                "L   Unlock"
            } else {
                "L   Lock"
            }
            .into(),
            CREAM,
        ),
        Label::Notice if !f.message.is_empty() && p.machine.is_none() => (f.message.clone(), GOLD),
        Label::Notice if p.book && !p.uses && recipe.is_some() => {
            (catalog::process(recipe.unwrap()), TEAL)
        }
        Label::Notice if p.book => (
            "Click an ingredient to explore   /   R or U again for more".into(),
            TEAL,
        ),
        Label::Notice if p.machine.is_some() => (
            machine::instructions(p.machine.as_ref().unwrap()).into(),
            MUTED,
        ),
        Label::Notice if p.layout.pinned.is_some() => {
            let recipe = p.layout.pinned.unwrap();
            let help = "Arrows   Select     /     Enter   Move or place";
            (
                format!("Pinned   /   {}       ·       {help}", recipe.name()),
                TEAL,
            )
        }
        Label::Notice => {
            let movement = "Hover   1–0   Hotbar   /   F   Offhand   /   Q   Drop   /   R   Recipe   /   U   Uses";
            (format!("{movement}     /     V   Crafting"), MUTED)
        }
        Label::Name => (
            item.map_or_else(
                || {
                    if bag.is_empty() {
                        "Empty pack"
                    } else {
                        "Select an item"
                    }
                },
                Item::name,
            )
            .into(),
            CREAM,
        ),
        Label::Source => (
            match item {
                Some(k)
                    if !p.book
                        && layout::durability(k) > 0
                        && p.layout.stock(p.cursor).is_some() =>
                {
                    format!(
                        "{} in pack   /   {} uses left",
                        bag.get(k),
                        layout::durability(k) - p.layout.wear(p.cursor)
                    )
                }
                Some(k) if p.book && recipe.is_some() => {
                    let r = recipe.unwrap();
                    let machine = catalog::producer(r).map_or("By hand", |s| s.name());
                    let time = if r.seconds() > 0 {
                        format!(" · {} s", r.seconds())
                    } else {
                        String::new()
                    };
                    format!("{machine}{time}  ·  {} owned", bag.get(k))
                }
                Some(k) => format!("{} in pack   /   {}", bag.get(k), catalog::source(k)),
                None if bag.is_empty() => "Gather loose wood, stone and fiber.".into(),
                None => "Select a stack to see its details.".into(),
            },
            MUTED,
        ),
        Label::Detail => (
            match (item, recipe) {
                (Some(k), Some(r)) if !p.uses => {
                    let star = if p.layout.favorites.contains(&k) {
                        " +"
                    } else {
                        ""
                    };
                    format!(
                        "Recipe {}/{}   ·   Makes {}{star}",
                        p.variant + 1,
                        p.catalog.recipes(k).count(),
                        r.output().1
                    )
                }
                (Some(k), _) => {
                    let count = p.catalog.uses(k).count();
                    if count > 4 {
                        format!(
                            "Uses {}/{}   ·   U   Next",
                            p.variant + 1,
                            count.div_ceil(4)
                        )
                    } else {
                        "Used in".into()
                    }
                }
                _ if p.storage() => "Storage".into(),
                _ if p.machine.is_some() => "Machine controls".into(),
                _ => "Field notes".into(),
            },
            GOLD,
        ),
        Label::Requirement(i) => {
            if show_uses {
                let label = if let Some(k) = item {
                    p.usage(k, i).map_or_else(
                        || {
                            if i == 0 {
                                "No direct recipes".to_owned()
                            } else {
                                String::new()
                            }
                        },
                        |r| r.name().into(),
                    )
                } else if p.storage() {
                    [
                        "Drag to rearrange",
                        "Right-click to split",
                        "Shift-click to move",
                        "Scroll for more slots",
                    ][i]
                        .into()
                } else if let Some(m) = &p.machine {
                    let control = if m.next_recipe.is_some() {
                        "R   Change recipe"
                    } else {
                        "H   Details"
                    };
                    [
                        "G   Load one",
                        "Shift + G   Load stack",
                        control,
                        "2   Inventory",
                    ][i]
                        .into()
                } else {
                    [
                        "Use a pick on ore seams.",
                        "Shovel for clay and sand.",
                        "Equip tools on the hotbar.",
                        "V opens Crafting.",
                    ][i]
                        .into()
                };
                (label, MUTED)
            } else if let Some(&(k, n)) = recipe.and_then(|r| r.inputs().get(i)) {
                let have = f.spendable(k);
                (
                    format!("{}     {have} / {n}", k.name()),
                    if have >= n { TEAL } else { BAD },
                )
            } else {
                (String::new(), MUTED)
            }
        }
        Label::Pin => {
            let title = match (recipe, p.layout.pinned) {
                (Some(r), Some(pin)) if pin == r => "P   Unpin",
                (Some(_), _) => "P   Pin recipe",
                (None, Some(_)) => "P   Unpin",
                _ => "Pin recipe",
            };
            (
                title.into(),
                if recipe.is_some() || p.layout.pinned.is_some() {
                    GOLD
                } else {
                    FRAME
                },
            )
        }
        Label::Uses if recipe.is_none() => ("Uses".into(), FRAME),
        Label::Uses if p.uses => ("R   Recipe".into(), CREAM),
        Label::Uses => ("U   Uses".into(), CREAM),
    }
}

#[derive(bevy::ecs::system::SystemParam)]
pub(in crate::shift) struct Controls<'w, 's> {
    buttons: Query<
        'w,
        's,
        (
            &'static Action,
            &'static Interaction,
            &'static mut BorderColor,
            &'static mut BackgroundColor,
        ),
    >,
    art: Query<'w, 's, (&'static Place, &'static mut ImageNode)>,
    labels: Query<'w, 's, (&'static Label, &'static mut Text, &'static mut TextColor)>,
    preview: Query<'w, 's, &'static mut Node, (With<DragPreview>, Without<Section>)>,
    sections: Query<'w, 's, (&'static Section, &'static mut Node)>,
    window: Query<'w, 's, &'static Window>,
    scale: Option<Res<'w, UiScale>>,
    locks: Query<'w, 's, (&'static Padlock, &'static mut Visibility)>,
    tip: Option<ResMut<'w, tooltip::Tip>>,
}

pub(in crate::shift) fn refresh(
    session: Res<Session>,
    console: Res<ConsoleView>,
    mut field: ResMut<Field>,
    mut images: Option<ResMut<Assets<Image>>>,
    mut cache: ResMut<HudIcons>,
    mut ui: Controls,
    mut previous: Local<Option<u64>>,
) {
    let id = console.custom_station_id();
    if (!session.pack && id.is_none()) || field.crafting.open || session.paused {
        if previous.take().is_some() {
            let p = &mut field.pack;
            p.machine = None;
            p.grab = None;
            p.recipe_start = None;
            p.destination = None;
            p.typing = false;
            p.request = None;
        }
        return;
    }
    let f = &mut *field;
    let p = &mut f.pack;
    p.catalog.sync(&f.works.factory);
    if p.grab.is_none() && *previous != Some(f.revision) {
        let selected = p.active();
        p.layout.reconcile(&f.works.factory.inventory);
        if let Some(item) = selected
            && !p.book
            && p.layout.auto_sort
        {
            p.cursor = (0..p.layout.pages() * PAGE_SIZE)
                .find(|&i| p.layout.item(i) == Some(item))
                .unwrap_or(p.cursor);
        }
        if p.cursor >= p.pages() * PAGE_SIZE {
            p.cursor = 0;
        }
    }
    if *previous != Some(f.revision) {
        p.refresh_machine(&f.works.factory, id);
    }
    if let Some(action) = p.hover
        && p.grab.is_none()
        && let Some(tip) = ui.tip.as_deref_mut()
    {
        tooltip::describe(p, action, &f.works.factory, tip);
    }
    for (&action, &hover, mut line, mut fill) in &mut ui.buttons {
        let (border, color) = if p.highlight(action) {
            (GOLD, SELECTED)
        } else if hover != Interaction::None {
            (TEAL, HOVER)
        } else if matches!(action,Action::Slot(i) if p.visible(p.cursor/PAGE_SIZE*PAGE_SIZE+i).is_none())
        {
            (rgb(0x2b424f), rgb(0x101b23))
        } else {
            (FRAME, BAY)
        };
        if line.0 != border {
            line.0 = border;
        }
        if fill.0 != color {
            fill.0 = color;
        }
    }
    if p.grab.is_some_and(|g| g.pointer)
        && let Ok(window) = ui.window.single()
        && let Some(pos) = window.cursor_position()
        && let Ok(mut preview) = ui.preview.single_mut()
    {
        let pos = pos / ui.scale.as_ref().map_or(1., |v| v.0);
        let (left, top) = (Px(pos.x + 9.), Px(pos.y + 8.));
        if preview.left != left || preview.top != top {
            preview.left = left;
            preview.top = top;
        }
    }
    if *previous == Some(f.revision) {
        return;
    }
    *previous = Some(f.revision);
    let p = &f.pack;
    let mut batch = p
        .machine
        .as_ref()
        .and_then(|m| f.works.factory.stations.get(&m.id))
        .and_then(|s| f.batch_button(s));
    for (section, mut node) in &mut ui.sections {
        let show = match section {
            Section::Station => p.machine.is_some() && !p.storage(),
            Section::Icon(kind) => p.machine.as_ref().is_some_and(|m| m.kind == *kind),
            Section::RecipeChoice(selectable) => p
                .machine
                .as_ref()
                .is_some_and(|m| m.recipe.is_some() == *selectable),
            Section::RecipeList => p.recipe_start.is_some(),
            Section::Choice(i) => p.listed_recipe(*i).is_some(),
            Section::MoreRecipes => {
                p.recipe_start.is_some() && p.recipe_count() > super::machine::RECIPES
            }
            Section::Output(output) => p
                .machine
                .as_ref()
                .is_some_and(|m| m.has_output() == *output),
            Section::ItemDetail => p.machine.is_none() || p.book,
            Section::Supplies => p.machine.is_some() && !p.storage() && !p.book,
            Section::Row(i) => p.supply(*i).is_some(),
            Section::Batch => batch.is_some(),
            Section::Research(yes) => p
                .machine
                .as_ref()
                .is_some_and(|m| (m.kind == solfall_sim::StationKind::ResearchBench) == *yes),
            Section::Order => p.machine.as_ref().is_some_and(|m| m.has_order),
            Section::Storage => p.storage(),
            Section::Routes => p.machine.as_ref().is_some_and(|m| m.kind.has_ports()),
            Section::PackOnly => p.machine.is_none(),
            Section::Wear(place) => {
                let width = Percent(
                    p.position(*place)
                        .and_then(|slot| {
                            let max = layout::durability(p.layout.stock(slot)?);
                            (max > 0)
                                .then(|| (max - p.layout.wear(slot)) as f32 * 100. / max as f32)
                        })
                        .unwrap_or_default(),
                );
                if node.width != width {
                    node.width = width;
                }
                continue;
            }
            Section::Progress => {
                let width = Percent(p.machine.as_ref().map_or(0., |m| m.progress * 100.));
                if node.width != width {
                    node.width = width;
                }
                continue;
            }
        };
        let value = if show { Display::Flex } else { Display::None };
        if node.display != value {
            node.display = value;
        }
    }
    for (&place, mut image) in &mut ui.art {
        if let Place::Machine(kind) = place {
            if p.machine.as_ref().is_some_and(|m| m.kind == kind)
                && image.image == Handle::default()
                && let Some(assets) = images.as_deref_mut()
            {
                image.image = cache
                    .load_build(assets, crate::shift::build_menu::Blueprint::Station(kind))
                    .clone();
            }
            continue;
        }
        let color = if let Place::Shortcut(i) = place
            && let Some(b) = p.layout.blueprint(i)
            && let Some(assets) = images.as_deref_mut()
        {
            let handle = cache.load_build(assets, b);
            if image.image != *handle {
                image.image = handle.clone();
            }
            Color::WHITE
        } else if let Some(k) = p.shown(place)
            && let Some(assets) = images.as_deref_mut()
        {
            let handle = cache.load(assets, k);
            if image.image != *handle {
                image.image = handle.clone();
            }
            let carried = p.position(place).is_some_and(|slot| {
                p.grab.is_some_and(|g| {
                    g.source == Source::Pack(slot) && g.amount == p.layout.count(slot)
                })
            }) || matches!(place, Place::Supply(i) if p.storage() && p.in_storage(i)==0)
                || matches!(place, Place::Output if p.output_held() && p.available_output()==0);
            let alpha = if carried {
                0.15
            } else if !p.book
                && f.works.factory.inventory.get(k) == 0
                && !matches!(
                    place,
                    Place::Ingredient(_)
                        | Place::Input
                        | Place::Supply(_)
                        | Place::Output
                        | Place::Drag
                        | Place::Choice(_)
                )
            {
                0.34
            } else {
                1.
            };
            Color::WHITE.with_alpha(alpha)
        } else {
            Color::NONE
        };
        if image.color != color {
            image.color = color;
        }
    }
    for (lock, mut v) in &mut ui.locks {
        v.set_if_neq(
            if p.position(lock.0).is_some_and(|i| p.layout.locked(i)) && p.shown(lock.0).is_some() {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            },
        );
    }
    for (&label, mut text, mut tint) in &mut ui.labels {
        let (value, color) = if matches!(label, Label::Batch) {
            (batch.take().unwrap_or_default(), GOLD)
        } else if matches!(label, Label::Notice) && id.is_some() && !console.notice().is_empty() {
            (console.notice().into(), GOLD)
        } else {
            caption(f, label)
        };
        if text.0 != value {
            text.0 = value;
        }
        if tint.0 != color {
            tint.0 = color;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bound_builds_leave_station_and_chest_hints_visible() {
        use crate::shift::{build_menu::Blueprint, pack::machine::Snapshot};
        use solfall_sim::{StationKind, Tile};
        for kind in [
            StationKind::Hearth,
            StationKind::Crate,
            StationKind::IndustrialCrate,
        ] {
            let mut f = Field::default();
            f.pack
                .layout
                .bind(3, Some(Blueprint::Station(StationKind::Hearth)))
                .unwrap();
            assert!(caption(&f, Label::Hint).0.contains("Right-click a build"));
            let factory = &mut f.works.factory;
            factory.progress.studies.extend(solfall_sim::Study::ALL);
            for &(item, count) in kind.cost() {
                factory.inventory.add(item, count);
            }
            let id = factory.place(kind, Tile::default()).unwrap();
            f.pack.machine = Snapshot::read(factory, id);
            let hint = caption(&f, Label::Hint).0;
            if kind.storage() {
                assert!(hint.contains("Right-click to split"), "{hint}");
            } else {
                assert!(
                    hint.contains("Load one") && hint.contains("Next recipe"),
                    "{hint}"
                );
            }
        }
    }

    #[test]
    fn catalog_heading_counts_unowned_results_and_respects_favorites() {
        let mut f = Field::default();
        f.pack.search = "iron pick".into();
        assert_eq!(caption(&f, Label::Heading).0, "0 item types");
        f.pack.book = true;
        assert_eq!(caption(&f, Label::Heading).0, "1 item type");
        f.pack.starred = true;
        assert_eq!(caption(&f, Label::Heading).0, "0 item types");
    }
}
