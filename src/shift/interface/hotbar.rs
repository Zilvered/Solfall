//! Show actual equipped stacks and remaining tool durability.
use super::super::pack::layout::{BAR, durability};
use super::*;
use bevy::ecs::system::SystemParam;

#[derive(Component)]
struct Frame(usize);
#[derive(Component)]
struct Icon(usize);
#[derive(Component)]
struct Wear(usize);
#[derive(Component)]
enum Label {
    Key(usize),
    Count(usize),
}

pub(super) fn spawn(parent: &mut ChildSpawnerCommands, fonts: &Fonts) {
    parent
        .spawn(Node {
            position_type: PositionType::Absolute,
            bottom: Px(22.),
            width: Percent(100.),
            height: Px(96.),
            justify_content: JustifyContent::Center,
            ..default()
        })
        .with_children(|dock| {
            dock.spawn((
                Node {
                    width: Px(820.),
                    height: Px(96.),
                    ..default()
                },
                BorderRadius::all(Px(11.)),
                BackgroundColor(rgb(0x091218).with_alpha(0.92)),
            ))
            .with_children(|bar| {
                for i in 0..10 {
                    slot(bar, fonts, i);
                }
            });
        });
}

fn slot(parent: &mut ChildSpawnerCommands, fonts: &Fonts, i: usize) {
    parent
        .spawn((
            Frame(i),
            Node {
                border: UiRect::all(Px(3.)),
                ..at(7. + 81. * i as f32, 5., 77., 86.)
            },
            BorderRadius::all(Px(7.)),
            BorderColor(FRAME),
            BackgroundColor(INK),
        ))
        .with_children(|cell| {
            cell.spawn((
                Icon(i),
                at(4., 7., 63., 63.),
                ImageNode {
                    color: Color::NONE,
                    ..default()
                },
            ));
            let shadow = || TextShadow {
                offset: Vec2::new(1., 2.),
                ..default()
            };
            cell.spawn((
                Label::Key(i),
                at(4., 0., 19., 23.),
                fonts.label(&((i + 1) % 10).to_string(), 20., true, MUTED),
                shadow(),
            ));
            cell.spawn((
                Label::Count(i),
                Node {
                    position_type: PositionType::Absolute,
                    right: Px(4.),
                    bottom: Px(6.),
                    ..default()
                },
                fonts.label("", 21., true, CREAM),
                shadow(),
            ));
            cell.spawn((
                Wear(i),
                at(4., 73., 0., 5.),
                BorderRadius::all(Px(2.)),
                BackgroundColor(TEAL),
            ));
        });
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
struct Stack {
    item: Option<Item>,
    build: Option<Blueprint>,
    count: u32,
    uses: u32,
    active: bool,
}

impl Stack {
    fn read(field: &Field, i: usize) -> Self {
        let layout = &field.pack.layout;
        let slot = BAR + i;
        let item = layout.item(slot);
        let count = layout.count(slot);
        Self {
            item,
            build: layout.blueprint(i),
            count,
            uses: layout
                .stock(slot)
                .map_or(0, |t| durability(t).saturating_sub(layout.wear(slot))),
            active: layout.selected == i,
        }
    }

    // Use the pack's compact notation, including an explicit zero for an
    // exhausted stack. An unassigned shortcut has no quantity at all.
    fn amount(self) -> String {
        if self.build.is_some() {
            return "Build".into();
        }
        match self.count {
            _ if self.item.is_none() => String::new(),
            n @ 1_000_000.. => format!("{}M", n / 1_000_000),
            n @ 10_000.. => format!("{}k", n / 1000),
            n => n.to_string(),
        }
    }
}

#[derive(SystemParam)]
pub(in crate::shift) struct Cells<'w, 's> {
    frames: Query<
        'w,
        's,
        (
            &'static Frame,
            &'static mut BorderColor,
            &'static mut BackgroundColor,
        ),
    >,
    art: Query<'w, 's, (&'static Icon, &'static mut ImageNode)>,
    labels: Query<'w, 's, (&'static Label, &'static mut Text, &'static mut TextColor)>,
    bars: Query<'w, 's, (&'static Wear, &'static mut Node)>,
    previous: Local<'s, [Stack; 10]>,
}

pub(in crate::shift) fn refresh(field: Res<Field>, icons: Res<HudIcons>, mut cells: Cells) {
    let next = std::array::from_fn(|i| Stack::read(&field, i));
    if *cells.previous == next {
        return;
    }
    let changed = |i: usize| (next[i] != cells.previous[i]).then_some(next[i]);
    for (Frame(i), mut edge, mut fill) in &mut cells.frames {
        if let Some(s) = changed(*i) {
            edge.0 = if s.active { GOLD } else { FRAME };
            fill.0 = if s.active {
                rgb(0x49391e)
            } else if s.count > 0 || s.build.is_some() {
                BAY
            } else {
                INK
            };
        }
    }
    for (Icon(i), mut image) in &mut cells.art {
        if let Some(s) = changed(*i) {
            if let Some(b) = s.build {
                image.image = icons.builds.get(&b).cloned().unwrap_or_default();
                image.color = Color::WHITE;
            } else if let Some(item) = s.item {
                image.image = icons.get(item);
                image.color = Color::WHITE.with_alpha(if s.count > 0 { 1. } else { 0.34 });
            } else {
                image.color = Color::NONE;
            }
        }
    }
    for (label, mut text, mut color) in &mut cells.labels {
        match *label {
            Label::Key(i) => {
                if let Some(s) = changed(i) {
                    color.0 = if s.active {
                        GOLD
                    } else if s.item.is_some() || s.build.is_some() {
                        CREAM
                    } else {
                        MUTED
                    };
                }
            }
            Label::Count(i) => {
                if let Some(s) = changed(i) {
                    text.0 = s.amount();
                    color.0 = if s.build.is_some() {
                        TEAL
                    } else if s.count == 0 {
                        BAD
                    } else {
                        CREAM
                    };
                }
            }
        }
    }
    for (Wear(i), mut bar) in &mut cells.bars {
        if let Some(s) = changed(*i) {
            bar.width = Px(63. * s.uses as f32 / s.item.map_or(1, durability).max(1) as f32);
        }
    }
    *cells.previous = next;
}

#[cfg(feature = "dev-mcp")]
pub(in crate::shift) fn report(
    field: &Field,
    layers: &Query<(&Group, &Node)>,
) -> serde_json::Value {
    let shown = |group| {
        layers
            .iter()
            .any(|(kind, node)| *kind == group && node.display != Display::None)
    };
    let slots: [_; 10] = std::array::from_fn(|i| {
        let s = Stack::read(field, i);
        if let Some(b) = s.build {
            return Some(serde_json::json!({"build":b.name(),"active":s.active}));
        }
        s.item.map(|item| {
            serde_json::json!({
                "item": item.name(), "count": s.count, "active": s.active,
                "uses": (s.uses > 0).then_some(s.uses)
            })
        })
    });
    serde_json::json!({
        "visible": shown(Group::Hud), "packVisible": shown(Group::Pack), "slots": slots,
        "objectiveVisible": shown(Group::Hud) && shown(Group::Objective),
        "tipVisible": shown(Group::Hud) && shown(Group::Tip),
        "pinned": field.pack.layout.pinned.map(Recipe::name)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shortcut_identity_and_stock_must_still_match() {
        let mut field = Field::default();
        field.works.factory.inventory.add(Item::Stone, 32);
        field.pack.layout.selected = 9;
        assert_eq!(Stack::read(&field, 9).amount(), "");
        field.pack.layout.shortcuts[9] = Some(Item::Stone);
        field.pack.layout.reconcile(&field.works.factory.inventory);
        let stack = Stack::read(&field, 9);
        assert!(stack.active);
        assert_eq!(stack.amount(), "32");
        field.pack.layout.toggle_lock(BAR + 9);
        field.works.factory.inventory.take(Item::Stone, 32);
        field.pack.layout.reconcile(&field.works.factory.inventory);
        let empty = Stack::read(&field, 9);
        assert_eq!(empty.item, Some(Item::Stone));
        assert_eq!(empty.amount(), "0");
        field.works.factory.inventory.add(Item::Wood, 12);
        assert!(Stack::read(&field, 9).active);
        assert_eq!(field.works.factory.inventory.get(Item::Stone), 0);
    }

    #[test]
    fn wear_is_only_for_the_current_stocked_pick() {
        let mut field = Field::default();
        field.pack.layout.shortcuts[0] = Some(Item::Pick);
        field.pack.layout.shortcuts[1] = Some(Item::Hammer);
        field.works.factory.inventory.add(Item::Pick, 2);
        field.works.factory.inventory.add(Item::Hammer, 1);
        field.pack.layout.reconcile(&field.works.factory.inventory);
        field.pack.layout.damage(BAR, 64);
        assert_eq!(Stack::read(&field, 0).uses, 128);
        assert_eq!(Stack::read(&field, 1).uses, 0);
        assert!(field.works.factory.inventory.take(Item::Pick, 2));
        field.pack.layout.reconcile(&field.works.factory.inventory);
        let empty = Stack::read(&field, 0);
        assert!(empty.active);
        assert_eq!(empty.uses, 0);
    }
}
