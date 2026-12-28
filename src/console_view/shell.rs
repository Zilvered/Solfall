//! Retained Bevy nodes with a small, fixed visible window onto the active tab.
mod desk;

use super::*;
use bevy::ui::FocusPolicy;
use std::fmt::Write;

const fn rgb(hex: u32) -> Color {
    Color::srgb_u8((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}
const GOLD: Color = rgb(0xedb367);
const PALE: Color = rgb(0xb6cecd);
const IVORY: Color = rgb(0xf4f1e8);
const INK: Color = rgb(0x192328);
const TEAL: Color = rgb(0x365b5c);
const FAINT: Color = rgb(0x29393e);
const DARK: Color = rgb(0x111b20);
const WARN: Color = rgb(0xffb094);

pub(super) fn pointer(
    mut view: ResMut<ConsoleView>,
    controls: Query<(&Control, &Interaction)>,
    (mouse, wheel): (
        Res<ButtonInput<MouseButton>>,
        Option<Res<bevy::input::mouse::AccumulatedMouseScroll>>,
    ),
    keys: Res<ButtonInput<KeyCode>>,
    window: Single<&Window>,
    touches: Res<Touches>,
    mut previous: Local<Option<Vec2>>,
) {
    let position = window
        .cursor_position()
        .or_else(|| touches.first_pressed_position());
    let moved = position != *previous;
    *previous = position;
    let Some(s) = view.screen.as_mut() else {
        return;
    };
    s.pointer = None;
    let click = mouse.just_pressed(MouseButton::Left);
    // Crossing other studies on the way to Start must not change the choice.
    if s.tab == Tab::Research && !click {
        return;
    }
    let sweep = s.tab == Tab::Inventory
        && mouse.pressed(MouseButton::Left)
        && keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    if !sweep {
        s.sweep.clear();
    }
    // A completed transaction can reorder rows beneath a stationary mouse.
    let scroll = wheel.map_or(0., |w| w.delta.y);
    let single =
        s.tab == Tab::Inventory && (mouse.just_pressed(MouseButton::Right) || scroll != 0.);
    if !moved && !click && !single {
        return;
    }
    if let Some((&control, _)) = controls.iter().find(|(_, i)| {
        **i == if click {
            Interaction::Pressed
        } else {
            Interaction::Hovered
        }
    }) {
        if single && let Control::Press(r, _) | Control::Focus(r, _) = control {
            use solfall_console::inventory::Command;
            let first = s.rows().get(r).and_then(|row| row.buttons.first());
            if first.is_some_and(|b| match b.action {
                Action::Inventory(Command::Insert { .. }) => scroll <= 0.,
                Action::Inventory(Command::TakeInput { .. } | Command::TakeOutput { .. }) => {
                    scroll >= 0.
                }
                _ => false,
            }) {
                s.pointer = Some(Control::Press(r, 0));
            }
            return;
        }
        s.pointer = match control {
            Control::Press(r, _) | Control::Focus(r, _) if sweep => Some(Control::Sweep(r)),
            _ if click => Some(control),
            Control::Press(r, c) | Control::Focus(r, c) if (r, c) != (s.row, s.column) => {
                Some(Control::Focus(r, c))
            }
            _ => None,
        };
    }
}

#[derive(Default)]
pub(super) struct Canvas {
    root: Option<Entity>,
    panel: Option<Entity>,
    fonts: Option<[Handle<Font>; 2]>,
    slots: Vec<(Entity, Cell)>,
    dial: Option<Entity>,
}

#[derive(PartialEq)]
struct Cell {
    rect: [f32; 4],
    fill: Color,
    text: String,
    size: f32,
    bold: bool,
    color: Color,
    control: Option<Control>,
    layer: i32,
}

fn rect([x, y, w, h]: [f32; 4]) -> Node {
    Node {
        position_type: PositionType::Absolute,
        left: Val::Px(x),
        top: Val::Px(y),
        width: Val::Px(w),
        height: Val::Px(h),
        overflow: Overflow::clip(),
        align_items: AlignItems::Center,
        ..default()
    }
}

impl Cell {
    fn new(rect: [f32; 4], fill: Color) -> Self {
        Self {
            rect,
            fill,
            text: String::new(),
            size: 18.,
            bold: false,
            color: IVORY,
            control: None,
            layer: 2,
        }
    }
    // Replacing a cached cell appends a sibling. Do not rely on insertion
    // order to keep opaque backgrounds below the controls they contain.
    fn layer(mut self, layer: i32) -> Self {
        self.layer = layer;
        self
    }
    fn label(mut self, value: impl Into<String>, size: f32, color: Color, bold: bool) -> Self {
        self.text = value.into();
        self.size = size;
        self.color = color;
        self.bold = bold;
        self
    }
    fn hit(mut self, control: Control) -> Self {
        self.control = Some(control);
        self.layer(if matches!(control, Control::Focus(..)) {
            0
        } else {
            1
        })
    }
    fn spawn(&self, commands: &mut Commands, parent: Entity, fonts: &[Handle<Font>; 2]) -> Entity {
        let centered = self.control.is_some();
        let node = Node {
            justify_content: if centered {
                JustifyContent::Center
            } else {
                JustifyContent::Start
            },
            ..rect(self.rect)
        };
        let mut entity = commands.spawn((
            node,
            ZIndex(self.layer),
            BackgroundColor(self.fill),
            ChildOf(parent),
        ));
        if let Some(control) = self.control {
            // Node already supplied Pass. Button's required component will
            // not replace it, so block clicks from reaching the row underneath.
            entity.insert((Button, control, FocusPolicy::Block));
        } else {
            entity.insert(FocusPolicy::Pass);
        }
        if !self.text.is_empty() {
            entity.with_child((
                Text::new(&self.text),
                TextFont {
                    font: fonts[usize::from(self.bold)].clone(),
                    font_size: self.size,
                    ..default()
                },
                TextColor(self.color),
                FocusPolicy::Pass,
            ));
        }
        entity.id()
    }
}

#[cfg(test)]
#[test]
fn action_blocks_the_row_hit_area_beneath_it() {
    let mut world = World::new();
    let parent = world.spawn_empty().id();
    let cell = button([0., 0., 96., 40.], "Fill", Control::Press(1, 0), false);
    let id = cell.spawn(&mut world.commands(), parent, &default());
    world.flush();
    assert_eq!(world.get::<FocusPolicy>(id), Some(&FocusPolicy::Block));
    assert_eq!(world.get::<ZIndex>(id), Some(&ZIndex(cell.layer)));
}

pub(super) fn render(
    mut commands: Commands,
    mut view: ResMut<ConsoleView>,
    mut fonts: ResMut<Assets<Font>>,
    mut canvas: Local<Canvas>,
    mut nodes: Query<&mut Node>,
) {
    let dirty = std::mem::take(&mut view.dirty);
    let Some(s) = view
        .screen
        .as_ref()
        .filter(|_| view.custom_station_id().is_none())
    else {
        if let Some(root) = canvas.root.take() {
            commands.entity(root).despawn();
            canvas.panel = None;
            canvas.dial = None;
            canvas.slots.clear();
        }
        return;
    };
    let needle = s
        .trace
        .map(|(reading, t)| 793. + 300. * order::needle(reading, t));
    if let Some(x) = needle
        && let Some(dial) = canvas.dial
        && let Ok(mut node) = nodes.get_mut(dial)
    {
        let pos = Val::Px(x);
        if node.left != pos {
            node.left = pos;
        }
    }
    if !dirty {
        return;
    }
    if canvas.fonts.is_none() {
        let load = |data: &[u8]| Font::try_from_bytes(data.to_vec()).expect("embedded Lato font");
        canvas.fonts = Some([
            fonts.add(load(include_bytes!("../../assets/fonts/Lato-Regular.ttf"))),
            fonts.add(load(include_bytes!("../../assets/fonts/Lato-Bold.ttf"))),
        ]);
    }
    if canvas.root.is_none() {
        let root = commands
            .spawn((
                Node {
                    position_type: PositionType::Absolute,
                    width: Val::Percent(100.),
                    height: Val::Percent(100.),
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    ..default()
                },
                GlobalZIndex(90),
                FocusPolicy::Block,
                BackgroundColor(Color::srgba(0.02, 0.05, 0.06, 0.64)),
            ))
            .id();
        canvas.root = Some(root);
        canvas.panel = Some(
            commands
                .spawn((
                    Node {
                        width: Val::Px(1160.),
                        height: Val::Px(730.),
                        ..default()
                    },
                    BackgroundColor(INK),
                    ChildOf(root),
                ))
                .id(),
        );
    }
    let panel = canvas.panel.unwrap();
    let mut slot = 0;
    draw(s, |cell| {
        if canvas.slots.get(slot).is_none_or(|(_, old)| old != &cell) {
            let id = cell.spawn(&mut commands, panel, canvas.fonts.as_ref().unwrap());
            if slot == canvas.slots.len() {
                canvas.slots.push((id, cell));
            } else {
                commands.entity(canvas.slots[slot].0).despawn();
                canvas.slots[slot] = (id, cell);
            }
        }
        slot += 1;
    });
    for (id, _) in canvas.slots.drain(slot..) {
        commands.entity(id).despawn();
    }
    if let Some(x) = needle
        && canvas.dial.is_none()
    {
        canvas.dial = Some(
            commands
                .spawn((
                    rect([x, 600., 4., 28.]),
                    BackgroundColor(GOLD),
                    ZIndex(5),
                    ChildOf(panel),
                ))
                .id(),
        );
    } else if s.trace.is_none()
        && let Some(id) = canvas.dial.take()
    {
        commands.entity(id).despawn();
    }
}

fn text(bounds: [f32; 4], value: impl Into<String>, size: f32, color: Color, bold: bool) -> Cell {
    Cell::new(bounds, Color::NONE).label(value, size, color, bold)
}
fn button(bounds: [f32; 4], label: impl Into<String>, control: Control, active: bool) -> Cell {
    let (bg, fg) = if active { (GOLD, INK) } else { (TEAL, IVORY) };
    Cell::new(bounds, bg)
        .label(label, 18., fg, true)
        .hit(control)
}

fn draw(s: &Screen, mut put: impl FnMut(Cell)) {
    let panel = &s.page.panel;
    put(Cell::new([0., 0., 1160., 4.], GOLD));
    put(text([24., 11., 840., 40.], &panel.title, 31., IVORY, true));
    put(text(
        [24., 51., 940., 26.],
        &panel.subtitle,
        18.,
        PALE,
        false,
    ));
    put(button(
        [1016., 22., 120., 40.],
        "Esc   Close",
        Control::Close,
        false,
    ));
    for (i, &tab) in s.tabs().iter().enumerate() {
        let back = s.details && tab == Tab::Station;
        put(button(
            [24. + i as f32 * 165., 88., 158., 38.],
            if back {
                "1    Back to slots".to_owned()
            } else {
                format!("{}    {tab:?}", i + 1)
            },
            Control::Tab(tab),
            s.tab == tab && !back,
        ));
    }
    if s.tab == Tab::Routes {
        put(button(
            [899., 88., 237., 38.],
            "R    Pick destination",
            Control::Route,
            false,
        ));
    } else if s.workbench() {
        put(button(
            [915., 88., 106., 38.],
            "−  Batch",
            Control::Batches(false),
            false,
        ));
        put(button(
            [1030., 88., 106., 38.],
            "+  Batch",
            Control::Batches(true),
            false,
        ));
    }
    if s.tab == Tab::Research {
        desk::draw(s, &mut put);
        return;
    }
    for (i, stat) in s.page.stats.iter().enumerate() {
        let x = 24. + i as f32 * 374.;
        put(text(
            [x, 137., 358., 20.],
            stat.label.to_uppercase(),
            15.,
            PALE,
            true,
        ));
        put(text([x, 156., 358., 30.], &stat.value, 22., IVORY, true));
    }
    let start = s.row / ROWS * ROWS;
    for (i, row) in s.rows().iter().enumerate().skip(start).take(ROWS) {
        let y = 196. + (i - start) as f32 * 91.;
        let selected = i == s.row;
        let color = if selected { rgb(0x32494b) } else { FAINT };
        put(Cell::new([24., y, 1112., 85.], color).hit(Control::Focus(i, 0)));
        if selected {
            put(Cell::new([24., y, 4., 85.], GOLD));
        }
        let y1 = if row.costs.is_empty() {
            y + 12.
        } else {
            y + 3.
        };
        put(text([40., y1, 739., 26.], &row.label, 20., IVORY, true));
        put(text(
            [40., y1 + 25., 739., 23.],
            &row.detail,
            17.,
            PALE,
            false,
        ));
        if !row.costs.is_empty() {
            let mut costs = String::new();
            let mut enough = true;
            for cost in &row.costs {
                if !costs.is_empty() {
                    costs.push_str(" · ");
                }
                write!(costs, "{} {}/{}", cost.item.name(), cost.have, cost.need).unwrap();
                enough &= cost.have >= cost.need;
            }
            put(text(
                [40., y + 51., 740., 24.],
                costs,
                17.,
                if enough { PALE } else { GOLD },
                true,
            ));
        }
        if let Some(progress) = row.progress {
            put(Cell::new([40., y + 77., 730., 4.], DARK));
            put(Cell::new([40., y + 77., 730. * progress, 4.], GOLD));
        }
        let mut x = 1120.;
        for (c, b) in row.buttons.iter().enumerate().rev() {
            let width = (b.label.chars().count() as f32 * 9. + 34.).max(80.);
            x -= width;
            let focused = selected && c == s.column;
            let mut cell = button(
                [x, y + 22., width, 40.],
                &b.label,
                Control::Press(i, c),
                focused,
            );
            if b.disabled.is_some() {
                cell.fill = DARK;
                cell.color = if focused { GOLD } else { PALE };
            }
            put(cell);
            if focused && b.disabled.is_some() {
                put(Cell::new([x, y + 60., width, 2.], GOLD));
            }
            x -= 8.;
        }
    }
    if panel.rows.is_empty() {
        put(text(
            [24., 240., 1100., 34.],
            "No connections yet. Pick a destination to preview the route.",
            20.,
            PALE,
            false,
        ));
    }
    let current = s.selected();
    let b = current.and_then(|r| r.buttons.get(s.column));
    let (message, color) = match (s.hint, current) {
        (2, Some(r)) => (order::diagram(r).unwrap_or_default(), IVORY),
        (1, Some(r)) => (r.hint.as_deref().unwrap_or_default(), IVORY),
        _ if !s.notice.is_empty() => (s.notice.as_str(), GOLD),
        _ if let Some(reason) = b.and_then(|b| b.disabled.as_deref()) => (reason, WARN),
        _ => ("", PALE),
    };
    put(text([24., 559., 747., 82.], message, 18., color, false));
    if s.trace.is_some() {
        put(text(
            [793., 565., 330., 25.],
            "SOLAR INPUT",
            15.,
            PALE,
            true,
        ));
        put(Cell::new([793., 612., 304., 4.], PALE));
    }
    if current.is_some_and(|r| r.hint.is_some()) {
        let hint = match s.hint {
            0 => "H    Show hint",
            1 if s.tab == Tab::Order && current.and_then(order::diagram).is_some() => {
                "H    Show diagram"
            }
            _ => "H    Hide hint",
        };
        put(button([24., 663., 181., 40.], hint, Control::Hint, false));
    }
    put(text(
        [226., 663., 593., 40.],
        "↑ ↓    Row       ← →    Action       Enter    Confirm",
        18.,
        PALE,
        true,
    ));
    let pages = s.rows().len().div_ceil(ROWS).max(1);
    if pages > 1 {
        let page = s.row / ROWS + 1;
        if page > 1 {
            put(button(
                [830., 663., 93., 40.],
                "Prev",
                Control::Page(false),
                false,
            ));
        }
        put(text(
            [947., 663., 87., 40.],
            format!("{page} / {pages}"),
            18.,
            IVORY,
            true,
        ));
        if page < pages {
            put(button(
                [1036., 663., 100., 40.],
                "Next",
                Control::Page(true),
                false,
            ));
        }
    }
}
