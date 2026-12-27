//! The grid, tool recipes and shortcuts share one set of inventory images.
mod crusher_icon;
mod machine;
use super::*;
use crate::hud::Fonts;
use crate::shift::{
    PICK_USES,
    interface::{Craft, Group},
};
use bevy::{
    ecs::hierarchy::ChildSpawnerCommands,
    ui::{
        FocusPolicy,
        Val::{Percent, Px},
    },
};
use machine::{Readout, Section};
use std::collections::HashMap;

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
enum Place {
    Slot(usize),
    Shortcut(usize),
    Selected,
    Drag,
    Input,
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
    Craft(Recipe),
}

#[derive(Component)]
struct Padlock(usize);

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
                fonts.label(&((n + 1) % 10).to_string(), 19., true, GOLD),
            ));
        }
        if let Place::Slot(n) = place {
            p.spawn((
                Padlock(n),
                Node {
                    position_type: PositionType::Absolute,
                    left: Px(5.),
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

fn detail(p: &mut ChildSpawnerCommands, fonts: &Fonts, mut images: Option<&mut Assets<Image>>) {
    p.spawn((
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
            p.spawn(Node {
                height: Px(32.),
                ..row(8.)
            })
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
        for (recipe, button) in [
            (Recipe::Pick, "1    Make stone pick"),
            (Recipe::Hammer, "2    Make wooden hammer"),
        ] {
            p.spawn((
                Craft(recipe),
                Section::PackOnly,
                Button,
                Node {
                    height: Px(65.),
                    padding: UiRect::horizontal(Px(8.)),
                    ..row(9.)
                },
                BackgroundColor(INK),
            ))
            .with_children(|p| {
                if let Some(images) = images.as_deref_mut() {
                    let h = images.add(solfall::pictograms::icon(recipe.output().0));
                    p.spawn((
                        Node {
                            width: Px(39.),
                            height: Px(39.),
                            ..default()
                        },
                        ImageNode::new(h),
                        FocusPolicy::Pass,
                    ));
                }
                p.spawn(col(0.)).with_children(|p| {
                    p.spawn(fonts.label(button, 20., true, CREAM));
                    p.spawn((Label::Craft(recipe), fonts.label("", 17., false, MUTED)));
                });
            });
        }
    });
}

pub(in crate::shift) fn setup(
    commands: &mut Commands,
    fonts: &Fonts,
    mut images: Option<ResMut<Assets<Image>>>,
) {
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
                            grid_template_rows: RepeatedGridTrack::flex(6, 1.),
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
                    detail(p, fonts, images.as_deref_mut());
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
                    p.spawn((
                        Node {
                            width: Px(187.),
                            ..default()
                        },
                        fonts.label(
                            "Shift + 1–0   Assign\nRight click   Clear\nDrag here to bind",
                            18.,
                            true,
                            MUTED,
                        ),
                    ));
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
    fn active(&self) -> Option<Item> {
        self.visible(self.cursor)
    }
    fn shown(&self, place: Place) -> Option<Item> {
        match place {
            Place::Slot(i) => self.visible(self.cursor / PAGE_SIZE * PAGE_SIZE + i),
            Place::Shortcut(i) => self.layout.shortcuts[i],
            Place::Selected => self.active(),
            Place::Input => Some(self.machine.as_ref()?.input),
            Place::Output => Some(self.machine.as_ref()?.output),
            Place::Drag => self.grab.filter(|g| g.pointer).map(|g| g.item),
            Place::Ingredient(i) => {
                let item = self.active()?;
                if self.uses {
                    catalog::uses(item).nth(i).map(|r| r.output().0)
                } else if let Some(r) = catalog::recipe(item) {
                    r.inputs().get(i).map(|&(k, _)| k)
                } else {
                    catalog::uses(item).nth(i).map(|r| r.output().0)
                }
            }
        }
    }

    fn highlight(&self, action: Action) -> bool {
        match action {
            Action::Slot(n) => n == self.cursor % PAGE_SIZE,
            Action::Auto => self.layout.auto_sort,
            Action::Load => self.machine.as_ref().is_some_and(|m| {
                Some(m.input) == self.grab.map(|g| g.item).or_else(|| self.active())
            }),
            Action::Collect => self.machine.as_ref().is_some_and(|m| m.output_total > 0),
            Action::Filter(category) => category == self.filter,
            Action::Search => self.typing,
            Action::Lock => self.layout.locked(self.cursor),
            Action::Pin => self
                .active()
                .and_then(catalog::recipe)
                .is_some_and(|r| self.layout.pinned == Some(r)),
            Action::Uses => self.uses,
            Action::Shortcut(i) => {
                self.active().is_some() && self.layout.shortcuts[i] == self.active()
            }
            _ => false,
        }
    }
}

pub(in crate::shift) fn pinned(field: &Field) -> String {
    let Some(r) = field.pack.layout.pinned else {
        return String::new();
    };
    let bag = &field.works.factory.inventory;
    let costs = r
        .inputs()
        .iter()
        .map(|&(k, n)| format!("{}  {}/{}", k.name(), bag.get(k), n))
        .collect::<Vec<_>>()
        .join("    ");
    format!("Pinned   /   {}\n{costs}", r.name())
}

fn caption(f: &Field, label: Label) -> (String, Color) {
    let p = &f.pack;
    let bag = &f.works.factory.inventory;
    let item = p.active();
    let recipe = item.and_then(catalog::recipe);
    let show_uses = recipe.is_none() || p.uses;
    match label {
        Label::Machine(which) => p.machine.as_ref().map_or_else(|| (String::new(),MUTED),|m| which.text(m)),
        Label::Batch => p.machine.as_ref().map_or_else(|| (String::new(),MUTED),|m| (
            format!("{} {}  →  {} {}",m.recipe.inputs()[0].1,m.input.name(),m.recipe.output().1,m.output.name()), CREAM)),
        Label::Count(place) => {
            let Some(k) = p.shown(place) else {
                return (String::new(), MUTED);
            };
            let n = bag.get(k);
            let text = match n {
                1_000_000.. => format!("{}M", n / 1_000_000),
                10_000.. => format!("{}k", n / 1000),
                _ => n.to_string(),
            };
            (text, if n == 0 { BAD } else { CREAM })
        }
        Label::Search if p.typing => (format!("{}|", p.search), GOLD),
        Label::Search if !p.search.is_empty() => (p.search.clone(), CREAM),
        Label::Search => ("F     Search items".into(), MUTED),
        Label::Auto if p.layout.auto_sort => ("A   Auto-sort   ON".into(), TEAL),
        Label::Auto => ("A   Auto-sort   OFF".into(), CREAM),
        Label::Heading => {
            let pages = p.layout.pages();
            let count = bag
                .iter()
                .filter(|&(k, _)| p.filter.matches(k, &p.search))
                .count();
            if pages > 1 {
                (
                    format!("[ ]   Page {} / {}", p.cursor / PAGE_SIZE + 1, pages),
                    MUTED,
                )
            } else {
                (format!("{count} item types"), MUTED)
            }
        }
        Label::Hint if p.typing => ("Enter   Finish search     /     Esc   Clear".into(), TEAL),
        Label::Hint if p.grab.is_some() => (
            format!(
                "Moving {}    /    Esc   Cancel",
                p.grab.unwrap().item.name()
            ),
            GOLD,
        ),
        Label::Hint if p.machine.is_some() => (
            "Drag to input   /   Shift + click   Load stack".into(), TEAL,
        ),
        Label::Hint => (
            "Drag to move   /   Right click to lock   /   Q E   Filter".into(),
            MUTED,
        ),
        Label::Lock => (
            if p.layout.locked(p.cursor) {
                "L   Unlock"
            } else {
                "L   Lock"
            }
            .into(),
            CREAM,
        ),
        Label::Notice if p.machine.is_some() => (
            "Shift + G   Load stack     /     2   Exact transfers     /     3   Manage pipes and belts".into(), MUTED,
        ),
        Label::Notice if !f.message.is_empty() => (f.message.clone(), GOLD),
        Label::Notice if p.layout.pinned.is_some() => {
            let recipe = p.layout.pinned.unwrap();
            let help = "Arrows   Select     /     Enter   Move or place";
            (
                format!("Pinned   /   {}       ·       {help}", recipe.name()),
                TEAL,
            )
        }
        Label::Notice => {
            let movement = "Arrows   Select     /     Enter   Move or place";
            let save = "F6   Save     /     F7   Slot     /     F9   Load";
            (format!("{movement}     /     {save}"), MUTED)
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
                Some(Item::Pick) if bag.get(Item::Pick) > 0 => format!(
                    "{} in pack   /   {} uses left",
                    bag.get(Item::Pick),
                    PICK_USES - f.wear
                ),
                Some(k) => format!("{} in pack   /   {}", bag.get(k), catalog::source(k)),
                None if bag.is_empty() => "Gather loose wood, stone and fiber.".into(),
                None => "Select a stack to see its details.".into(),
            },
            MUTED,
        ),
        Label::Detail => (
            match (item, recipe) {
                (Some(_), Some(r)) if !p.uses => format!("Recipe   /   Makes {}", r.output().1),
                (Some(k), _) => {
                    let count = catalog::uses(k).count();
                    if count > 4 {
                        format!("Used in   /   4 of {count}")
                    } else {
                        "Used in".into()
                    }
                }
                _ if p.machine.is_some() => "Crusher controls".into(),
                _ => "Handcrafting".into(),
            },
            GOLD,
        ),
        Label::Requirement(i) => {
            if show_uses {
                let label = if let Some(k) = item {
                    catalog::uses(k).nth(i).map_or_else(
                        || {
                            if i == 0 {
                                "No direct recipes".to_owned()
                            } else {
                                String::new()
                            }
                        },
                        |r| r.name().into(),
                    )
                } else if p.machine.is_some() {
                    ["G   Load one", "Shift + G   Load stack", "R   Change recipe", "2   Inventory"][i].into()
                } else {
                    [
                        "Use a pick for ore and rock.",
                        "The hammer unlocks building.",
                        "",
                        "",
                    ][i]
                        .into()
                };
                (label, MUTED)
            } else if let Some(&(k, n)) = recipe.and_then(|r| r.inputs().get(i)) {
                let have = bag.get(k);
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
        Label::Uses if p.uses => ("U   Recipe".into(), CREAM),
        Label::Uses => ("U   Uses".into(), CREAM),
        Label::Craft(r) => {
            let text = r
                .inputs()
                .iter()
                .map(|&(k, n)| format!("{n} {}", k.name()))
                .collect::<Vec<_>>()
                .join("   ");
            (text, if bag.has(r.inputs(), 1) { TEAL } else { MUTED })
        }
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
}

pub(in crate::shift) fn refresh(
    session: Res<Session>,
    console: Res<ConsoleView>,
    mut field: ResMut<Field>,
    mut images: Option<ResMut<Assets<Image>>>,
    mut cache: Local<HashMap<Item, Handle<Image>>>,
    mut ui: Controls,
    mut previous: Local<Option<u64>>,
) {
    let id = console.custom_station_id();
    if (!session.pack && id.is_none()) || session.paused {
        if previous.take().is_some() {
            let p = &mut field.pack;
            p.machine = None;
            p.grab = None;
            p.typing = false;
            p.request = None;
        }
        return;
    }
    let f = &mut *field;
    let p = &mut f.pack;
    if p.grab.is_none() && *previous != Some(f.revision) {
        let selected = p.active();
        p.layout.reconcile(&f.works.factory.inventory);
        if let Some(item) = selected
            && p.layout.auto_sort
        {
            p.cursor = (0..p.layout.pages() * PAGE_SIZE)
                .find(|&i| p.layout.item(i) == Some(item))
                .unwrap_or(p.cursor);
        }
        if p.cursor >= p.layout.pages() * PAGE_SIZE {
            p.cursor = 0;
        }
    }
    if *previous != Some(f.revision) {
        p.machine = id.and_then(|id| Snapshot::read(&f.works.factory, id));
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
    for (section, mut node) in &mut ui.sections {
        let show = match section {
            Section::Station => p.machine.is_some(),
            Section::PackOnly => p.machine.is_none(),
            Section::Wear(place) => {
                let width = Percent(
                    if p.shown(*place) == Some(Item::Pick)
                        && f.works.factory.inventory.get(Item::Pick) > 0
                    {
                        (PICK_USES - f.wear) as f32 * 100. / PICK_USES as f32
                    } else {
                        0.
                    },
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
        let color = if let Some(k) = p.shown(place)
            && let Some(assets) = images.as_deref_mut()
        {
            let handle = cache
                .entry(k)
                .or_insert_with(|| assets.add(solfall::pictograms::icon(k)));
            if image.image != *handle {
                image.image = handle.clone();
            }
            let alpha = if f.works.factory.inventory.get(k) == 0
                && !matches!(place, Place::Ingredient(_) | Place::Input | Place::Output)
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
        let i = p.cursor / PAGE_SIZE * PAGE_SIZE + lock.0;
        v.set_if_neq(if p.visible(i).is_some() && p.layout.locked(i) {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
    for (&label, mut text, mut tint) in &mut ui.labels {
        let (value, color) =
            if matches!(label, Label::Notice) && id.is_some() && !console.notice().is_empty() {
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
