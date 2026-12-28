//! One pointer-transparent hint shared by inventory, crafting and building.
use super::{Action, Factory, Pack, layout, view::Place};
use bevy::{prelude::*, ui::FocusPolicy};

#[derive(Default, Resource)]
pub(in crate::shift) struct Tip(Option<(String, String)>);

impl Tip {
    pub(in crate::shift) fn set(&mut self, title: impl Into<String>, detail: impl Into<String>) {
        self.0 = Some((title.into(), detail.into()));
    }
}

#[derive(Component)]
pub(in crate::shift) struct Panel;

#[derive(Component)]
pub(in crate::shift) enum Line {
    Title,
    Detail,
}

const SIZE: Vec2 = Vec2::new(355., 88.);

pub(super) fn spawn(commands: &mut Commands, fonts: &crate::hud::Fonts) {
    commands
        .spawn((
            Panel,
            GlobalZIndex(110),
            FocusPolicy::Pass,
            Node {
                display: Display::None,
                position_type: PositionType::Absolute,
                width: Val::Px(SIZE.x),
                max_width: Val::Percent(100.),
                height: Val::Px(SIZE.y),
                padding: UiRect::axes(Val::Px(13.), Val::Px(8.)),
                border: UiRect::all(Val::Px(2.)),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(3.),
                overflow: Overflow::clip(),
                ..default()
            },
            BackgroundColor(Color::srgb_u8(12, 25, 33)),
            BorderColor(Color::srgb_u8(83, 130, 140)),
        ))
        .with_children(|p| {
            p.spawn((
                Line::Title,
                FocusPolicy::Pass,
                fonts.label("", 21., true, Color::srgb_u8(255, 196, 93)),
            ));
            p.spawn((
                Line::Detail,
                FocusPolicy::Pass,
                fonts.label("", 17., false, Color::srgb_u8(230, 241, 245)),
            ));
        });
}

fn anchor(pointer: Vec2, screen: Vec2) -> Vec2 {
    let edge = (screen - SIZE).max(Vec2::ZERO);
    // Keep the number in the corner of a hovered stack visible.
    let offset = Vec2::new(18., 44.);
    let mut pos = pointer + offset;
    if pos.x > edge.x {
        pos.x = pointer.x - SIZE.x - offset.x;
    }
    if pos.y > edge.y {
        pos.y = pointer.y - SIZE.y - offset.y;
    }
    pos.clamp(Vec2::ZERO, edge)
}

pub(in crate::shift) fn show(
    mut tip: ResMut<Tip>,
    mut panel: Query<&mut Node, With<Panel>>,
    mut lines: Query<(&Line, &mut Text)>,
    windows: Query<&Window>,
    scale: Option<Res<UiScale>>,
) {
    let pending = tip.0.take();
    let Ok(mut node) = panel.single_mut() else {
        return;
    };
    let cursor = windows
        .single()
        .ok()
        .and_then(|w| w.cursor_position().map(|p| (p, w)));
    let (Some((title, detail)), Some((point, window))) = (pending, cursor) else {
        if node.display != Display::None {
            node.display = Display::None;
        }
        return;
    };
    let scale = scale.map_or(1., |s| s.0);
    let pos = anchor(
        point / scale,
        Vec2::new(window.width(), window.height()) / scale,
    );
    if node.display == Display::None || node.left != Val::Px(pos.x) || node.top != Val::Px(pos.y) {
        node.display = Display::Flex;
        node.left = Val::Px(pos.x);
        node.top = Val::Px(pos.y);
    }
    for (line, mut label) in &mut lines {
        let text = match line {
            Line::Title => &title,
            Line::Detail => &detail,
        };
        if label.0 != *text {
            label.0.clone_from(text);
        }
    }
}

pub(super) fn describe(p: &Pack, action: Action, f: &Factory, tip: &mut Tip) {
    if let Some(slot) = action.position() {
        if let Action::Shortcut(i) = action
            && let Some(build) = p.layout.blueprint(i)
        {
            tip.set(
                build.name(),
                "Right-click to clear   ·   Drop a stack to replace",
            );
            return;
        }
        let item = if slot < layout::BAR {
            p.visible(slot)
        } else {
            p.layout.item(slot)
        };
        let Some(item) = item else { return };
        if p.book && slot < layout::BAR {
            tip.set(
                item.name(),
                format!(
                    "{} owned   ·   {}",
                    f.inventory.get(item),
                    super::catalog::source(item)
                ),
            );
            return;
        }
        let count = p.layout.count(slot);
        let wear = layout::durability(item);
        let hint = if p.layout.locked(slot) {
            "Locked   ·   L to unlock".to_owned()
        } else if wear > 0 {
            format!(
                "{} / {wear} uses left",
                wear.saturating_sub(p.layout.wear(slot))
            )
        } else if let Some(station) = p.machine.as_ref().and_then(|m| f.stations.get(&m.id)) {
            match solfall_console::inventory::input_room(station, item) {
                Err(why) => why,
                Ok(_) if station.kind.storage() => {
                    "Shift-click to store   ·   Right-click to split".into()
                }
                Ok(_) => "Shift-click to load   ·   Shift + number for hotbar".into(),
            }
        } else {
            "Right-click to split   ·   1–0 for hotbar".into()
        };
        tip.set(format!("{}  × {count}", item.name()), hint);
        return;
    }
    if let Action::Ingredient(i) = action
        && let Some(item) = p.shown(Place::Ingredient(i))
    {
        tip.set(
            item.name(),
            format!("{} owned   ·   Click to inspect", f.inventory.get(item)),
        );
        return;
    }
    let Some(m) = &p.machine else { return };
    match action {
        Action::Load | Action::Supply(_) => {
            let Some(item) = p.input_item(action) else {
                return;
            };
            let Some(s) = f.stations.get(&m.id) else {
                return;
            };
            if m.kind.storage() {
                let amount = s.output.get(item);
                let left = s.space(item);
                let count = if let Action::Supply(i) = action {
                    p.in_storage(i)
                } else {
                    amount
                };
                tip.set(format!("{}  × {count}", item.name()),
                    format!("{amount} stored, {left} free   ·   Right-click to split   ·   Shift-click to take"));
                return;
            }
            let stock = f.inventory.get(item);
            let free = stock.saturating_sub(p.layout.locked_count(item));
            let action = if free == 0 && stock > 0 {
                "Locked   ·   Hover over the stack in your pack and press L"
            } else if s.space(item) == 0 {
                "This input is full"
            } else if free == 0 {
                "Bring this material in your pack to load it"
            } else {
                "Click to add one   ·   Shift-click to fill"
            };
            tip.set(format!("{}   ·   {free} available", item.name()), action);
        }
        Action::Output => {
            if let Some(item) = m.output {
                tip.set(
                    format!("{}   ·   {} ready", item.name(), m.output_count),
                    if m.output_count == 0 {
                        "Finished items appear here"
                    } else {
                        "Drag to a slot   ·   Shift-click for a stack   ·   Right-click for one"
                    },
                );
            }
        }
        Action::ChooseRecipe(i) => {
            if let Some(r) = p.listed_recipe(i) {
                let (item, count) = r.output();
                if let Some(study) = r.unlock()
                    && !f.progress.researched(study)
                {
                    tip.set(
                        format!("{}  × {count}", item.name()),
                        format!("Requires {}", study.name()),
                    );
                    return;
                }
                let costs = r
                    .inputs()
                    .iter()
                    .map(|(i, n)| format!("{n} {}", i.name()))
                    .collect::<Vec<_>>()
                    .join(" + ");
                tip.set(format!("{}  × {count}", item.name()), costs);
            }
        }
        _ => {}
    }
}

#[test]
fn tooltip_avoids_the_pointer_and_stays_on_screen_near_each_edge() {
    let screen = Vec2::new(800., 450.);
    for corner in [Vec2::ZERO, screen, Vec2::X * screen.x, Vec2::Y * screen.y] {
        let pos = anchor(corner, screen);
        assert!(pos.cmpge(Vec2::ZERO).all() && (pos + SIZE).cmple(screen).all());
        assert!(!Rect::from_corners(pos, pos + SIZE).contains(corner));
    }
}

#[test]
fn station_tooltips_only_offer_transfers_that_fit() {
    use crate::shift::Field;
    use solfall_sim::{BUFFER, Item, StationKind, Tile};
    let mut field = Field::default();
    let f = &mut field.works.factory;
    let kind = StationKind::Hearth;
    for &(item, count) in kind.cost() {
        f.inventory.add(item, count);
    }
    let id = f.place(kind, Tile::default()).unwrap();
    f.inventory.add(Item::Fiber, 1);
    f.inventory.add(Item::RawCopper, BUFFER + 1);
    let pack = &mut field.pack;
    pack.refresh_machine(f, Some(id));
    pack.layout.reconcile(&f.inventory);
    let hint = |item, f: &Factory| {
        let index = (0..layout::BAR)
            .find(|&i| pack.layout.item(i) == Some(item))
            .unwrap();
        let mut tip = Tip::default();
        describe(pack, Action::Slot(index), f, &mut tip);
        tip.0.unwrap().1
    };
    assert!(hint(Item::Fiber, f).contains("doesn't use"));
    assert!(hint(Item::RawCopper, f).contains("Shift-click to load"));
    f.insert(id, Item::RawCopper, BUFFER).unwrap();
    assert!(hint(Item::RawCopper, f).contains("full"));
}
