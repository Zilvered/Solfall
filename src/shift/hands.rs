//! First-person equipment, recoverable drops and physical tool requirements.
use super::{
    Field, Method, Player, ResourceKind, Session,
    pack::layout::{self, OFF},
    valley,
};
use bevy::{pbr::NotShadowCaster, prelude::*};
use serde::{Deserialize, Serialize};
use solfall_sim::{Inventory, Item};
use std::collections::BTreeMap;

#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Drop {
    item: Item,
    pub(super) stock: Inventory,
    pub(super) wear: u32,
    position: [f32; 3],
}

pub(super) fn can_recover(feet: Vec3, pile: Vec3) -> bool {
    feet.distance_squared(pile) < 2.5 * 2.5
}

impl Drop {
    pub(super) fn valid(&self) -> bool {
        let p = Vec3::from_array(self.position);
        !matches!(self.item, Item::Pail | Item::Water)
            && p.is_finite()
            && p.abs().max_element() <= valley::LIMIT + 10.
            && self.stock.valid_drop()
            && (1..=layout::limit(self.item)).contains(&self.stock.get(self.item))
            && self.wear < layout::durability(self.item).max(1)
    }

    pub(super) fn pose(&self) -> (Item, Transform) {
        (
            self.item,
            Transform::from_translation(self.position.into()).with_scale(Vec3::splat(0.52)),
        )
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Tool {
    Pick,
    Axe,
    Shovel,
}

impl Tool {
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Pick => "a pick",
            Self::Axe => "an axe",
            Self::Shovel => "a shovel",
        }
    }

    fn tiers(self) -> [Item; 2] {
        match self {
            Self::Pick => [Item::IronPick, Item::Pick],
            Self::Axe => [Item::IronAxe, Item::Axe],
            Self::Shovel => [Item::IronShovel, Item::Shovel],
        }
    }

    pub(super) fn hotbar(self, field: &Field) -> Option<usize> {
        let l = &field.pack.layout;
        (layout::BAR..OFF).find(|&slot| {
            l.stock(slot)
                .is_some_and(|item| self.tiers().contains(&item))
        })
    }

    pub(super) fn available(self, field: &Field) -> bool {
        self.tiers()
            .iter()
            .any(|&item| field.works.factory.inventory.get(item) > 0)
    }

    // A locked tool already on the bar can be selected without moving it.
    // Only a transfer from the pack or offhand needs an unlocked source and
    // an empty, unreserved slot. Missing tools get a separate crafting hint.
    pub(super) fn equip_blocker(self, field: &Field) -> Option<&'static str> {
        if !self.available(field) || self.hotbar(field).is_some() {
            return None;
        }
        if self
            .tiers()
            .into_iter()
            .all(|item| field.spendable(item) == 0)
        {
            return Some("Tab · Unlock tool with L");
        }
        let bar = &field.pack.layout;
        if (layout::BAR..OFF).any(|slot| bar.item(slot).is_none() && !bar.locked(slot)) {
            None
        } else if bar.builds.iter().all(Option::is_some) {
            Some("B · Clear a build shortcut")
        } else {
            Some("Tab · Free a hotbar slot")
        }
    }
}

impl Field {
    pub(super) fn method(&self, node: &valley::Node) -> Method {
        use ResourceKind as R;
        if node.requires_drill() {
            return Method::DrillOnly;
        }
        let tool = match node.kind {
            R::Wood if node.height < 1. => return Method::Gather,
            R::Wood | R::Resin => Tool::Axe,
            R::Clay | R::Sand => Tool::Shovel,
            R::Stone if node.height <= 0.5 => return Method::Gather,
            R::Stone | R::Copper | R::Tin | R::Iron | R::Coal => Tool::Pick,
            _ => return Method::Gather,
        };
        let held = self
            .pack
            .layout
            .held()
            .filter(|&item| self.works.factory.inventory.get(item) > 0);
        if held.is_some_and(|item| tool.tiers().contains(&item)) {
            Method::Mine
        } else if held.is_none() && node.kind == R::Stone {
            Method::Chip
        } else {
            Method::Needs(tool)
        }
    }

    // A deliberate tool selection never spends a use or displaces a stack.
    pub(super) fn select_tool(&mut self, tool: Tool) {
        self.next_take = None;
        self.swing = None;
        if let Some(slot) = tool.hotbar(self) {
            self.pack.layout.selected = slot - layout::BAR;
        } else {
            for item in tool.tiers() {
                self.pack.layout.equip(item);
                if self.pack.layout.held() == Some(item) {
                    break;
                }
            }
        }
        let result =
            if let Some(item) = self.pack.layout.held().filter(|i| tool.tiers().contains(i)) {
                let left = item.durability() - self.pack.layout.wear(self.pack.layout.hand());
                Ok(format!("{} equipped · {left} uses left", item.name()))
            } else if let Some(reason) = tool.equip_blocker(self) {
                Err(reason.into())
            } else {
                Err(format!("Workbench · Craft {}", tool.label()))
            };
        self.tell(result);
    }

    pub(super) fn drop_stack(&mut self, slot: usize, all: bool, player: &Player) {
        let layout = &mut self.pack.layout;
        let Some(item) = layout.stock(slot) else {
            return;
        };
        if layout.locked(slot) {
            return;
        }
        if matches!(item, Item::Pail | Item::Water) {
            self.tell(Err(
                "Keep the pail and its water together in your pack".into()
            ));
            return;
        }
        let count = if all { layout.count(slot) } else { 1 };
        let bag = &mut self.works.factory.inventory;
        let mut stock = Inventory::default();
        if self.drops.len() >= 512 || !bag.move_stack(&mut stock, item, count) {
            self.tell(Err("Recover nearby items first".into()));
            return;
        }
        // Drop at the player's feet so walls, cliffs and conveyors cannot
        // make the pile irretrievable.
        let p = player.motion.feet + Quat::from_rotation_y(player.yaw) * Vec3::new(0., 0.08, -0.6);
        self.drops.push(Drop {
            item,
            stock,
            wear: layout.wear(slot),
            position: p.to_array(),
        });
        layout.remove(slot, count);
        self.tell(Ok(format!(
            "Dropped {count} {}   ·   Right-click nearby to recover",
            item.name()
        )));
    }

    pub(super) fn recover(&mut self, feet: Vec3) -> bool {
        let Some(index) = self
            .drops
            .iter()
            .rposition(|d| can_recover(feet, d.position.into()))
        else {
            return false;
        };
        let d = &self.drops[index];
        let bag = &mut self.works.factory.inventory;
        let count = d.stock.get(d.item);
        if bag.get(d.item).checked_add(count).is_none() {
            return false;
        }
        let layout = &mut self.pack.layout;
        if d.wear > 0 && !layout.restore_tool(d.item, d.wear) {
            self.tell(Err("Make room for the tool first".into()));
            return true;
        }
        let mut d = self.drops.remove(index);
        assert!(d.stock.move_stack(bag, d.item, count));
        layout.reconcile(bag);
        self.tell(Ok(format!("Recovered {} {}", count, d.item.name())));
        true
    }

    pub(super) fn hands_input(&mut self, keys: &ButtonInput<KeyCode>, wheel: f32, player: &Player) {
        use KeyCode::*;
        let l = &mut self.pack.layout;
        if keys.just_pressed(KeyF) {
            l.move_slot(l.hand(), OFF);
        } else if keys.just_pressed(KeyQ) {
            let slot = l.hand();
            self.drop_stack(slot, keys.any_pressed([ControlLeft, ControlRight]), player);
            return;
        } else if let Some(n) = l.hotbar_input(keys, wheel) {
            l.selected = n;
        } else {
            return;
        }
        self.next_take = None;
        self.swing = None;
        self.message.clear();
        self.revision += 1;
    }
}

impl layout::Layout {
    pub(super) fn hotbar_input(&self, keys: &ButtonInput<KeyCode>, wheel: f32) -> Option<usize> {
        super::pack::number(keys).or_else(|| {
            (wheel != 0.)
                .then(|| (self.selected as i32 - wheel.signum() as i32).rem_euclid(10) as usize)
        })
    }
}

pub(super) fn sync(mut f: ResMut<Field>, mut previous: Local<Inventory>) {
    let f = &mut *f;
    if *previous != f.works.factory.inventory {
        f.pack.layout.reconcile(&f.works.factory.inventory);
        previous.clone_from(&f.works.factory.inventory);
        f.revision += 1;
    }
}

#[derive(Component)]
pub(super) struct Grip(bool);

#[derive(Component)]
pub(super) struct Held(bool);

// Cargo models lie on the belt with the handle along X and the pick head
// along Z. Seat the wooden grip between thumb and fingers, with a point
// facing forward. Keep this transform fixed as the hand moves.
fn pick_in_hand(sign: f32) -> Transform {
    let rotation =
        Quat::from_rotation_x(-0.72) * Quat::from_rotation_z(std::f32::consts::FRAC_PI_2);
    let scale = Vec3::new(0.65, 0.42, 0.38);
    let grip = Vec3::new(-0.25, 0.11, 0.);
    Transform {
        translation: Vec3::new(-0.012 * sign, 0., -0.01) - rotation * (scale * grip),
        rotation,
        scale,
    }
}

fn pick_wrist(sign: f32, phase: f32, zoom: f32) -> Transform {
    // A short lift, a forward chop and a slower return. The striking
    // point reaches the sight line with the fingers still below it.
    let ease = |t: f32| {
        let t = t.clamp(0., 1.);
        t * t * (3. - 2. * t)
    };
    let drive = ease((phase - 0.18) / 0.28);
    let lift = ease(phase / 0.18) * (1. - drive);
    let strike = drive * (1. - ease((phase - 0.46) / 0.54));
    Transform {
        translation: Vec3::new(
            sign * zoom * (0.49 - 0.30 * strike),
            zoom * (-0.35 + 0.11 * lift + 0.25 * strike),
            -0.55 + 0.02 * lift - 0.09 * strike,
        ),
        rotation: Quat::from_euler(
            EulerRot::YXZ,
            sign * (0.15 + 0.31 * strike),
            0.24 + 0.35 * lift - 0.13 * strike,
            sign * (0.12 - 0.04 * strike),
        ),
        scale: Vec3::splat(zoom / 0.7),
    }
}

pub(super) fn setup(
    mut commands: Commands,
    cameras: Query<Entity, With<Camera3d>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let Ok(camera) = cameras.single() else { return };
    let cube = meshes.add(Cuboid::default());
    let material = |hex: u32| StandardMaterial {
        base_color: Color::srgb_u8((hex >> 16) as u8, (hex >> 8) as u8, hex as u8),
        unlit: hex == 0xffffff,
        perceptual_roughness: 0.9,
        ..default()
    };
    let sleeve = materials.add(material(0x245256));
    let dark = materials.add(material(0x182b30));
    let glove = materials.add(material(0x805037));
    let cuff = materials.add(material(0xd39447));
    let white = materials.add(material(0xffffff));
    for left in [false, true] {
        let sign = if left { -1. } else { 1. };
        let grip = commands
            .spawn((Grip(left), Transform::default(), Visibility::Hidden))
            .id();
        commands.entity(camera).add_child(grip);
        commands.entity(grip).with_children(|p| {
            // Angle the forearm down from the wrist and extend it past the
            // camera crop, including the furthest reach of a strike.
            let elbow = Quat::from_rotation_y(sign * 0.11) * Quat::from_rotation_x(0.28);
            p.spawn((
                Mesh3d(cube.clone()),
                MeshMaterial3d(sleeve.clone()),
                Transform {
                    translation: Vec3::new(0., 0., 0.064) + elbow * Vec3::Z * 0.37,
                    rotation: elbow,
                    scale: Vec3::new(0.113, 0.112, 0.74),
                },
                NotShadowCaster,
            ));
            for (pos, size, color) in [
                ([0., 0., 0.065], [0.122, 0.115, 0.052], &dark),
                ([0., 0., 0.054], [0.124, 0.117, 0.014], &cuff),
                ([0., 0., 0.], [0.108, 0.104, 0.103], &glove),
                (
                    [-0.046 * sign, 0.025, -0.016],
                    [0.044, 0.043, 0.074],
                    &glove,
                ),
                ([0., 0.052, 0.], [0.092, 0.01, 0.065], &dark),
                ([0., 0.058, 0.], [0.051, 0.006, 0.036], &cuff),
                ([0., 0.036, -0.049], [0.103, 0.023, 0.038], &dark),
                ([0., 0.010, -0.049], [0.107, 0.023, 0.038], &dark),
                ([0., -0.016, -0.049], [0.105, 0.023, 0.038], &dark),
                ([0., -0.042, -0.049], [0.097, 0.023, 0.038], &dark),
            ] {
                p.spawn((
                    Mesh3d(cube.clone()),
                    MeshMaterial3d(color.clone()),
                    Transform::from_translation(pos.into()).with_scale(size.into()),
                    NotShadowCaster,
                ));
            }
            p.spawn((
                Held(left),
                Mesh3d::default(),
                MeshMaterial3d(white.clone()),
                NotShadowCaster,
            ));
        });
    }
}

pub(super) fn draw(
    field: Res<Field>,
    session: Res<Session>,
    console: Res<solfall::console_view::ConsoleView>,
    mut grips: Query<(&Grip, &mut Transform, &mut Visibility), Without<Held>>,
    mut held: Query<(&Held, &mut Mesh3d, &mut Transform, &mut Visibility)>,
    mut models: Local<BTreeMap<Item, Handle<Mesh>>>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let l = &field.pack.layout;
    let items = [l.held(), l.stock(OFF)];
    let active = !session.pack && !session.paused && !console.is_open() && !field.building();
    let phase = field.swing.map_or(0., |(tick, period)| {
        let t = (field.works.factory.ticks.saturating_sub(tick) as f32 + field.remainder as f32)
            / period as f32;
        t.min(1.)
    });
    let swing = (phase * std::f32::consts::PI).sin().max(0.);
    let zoom = (session.fov.to_radians() * 0.5).tan();
    let wrist = |sign: f32, reach: f32| {
        Quat::from_euler(
            EulerRot::YXZ,
            sign * (0.39 + reach * 0.23),
            0.51 + 0.23 * reach,
            sign * (-0.22 + reach * 0.17),
        )
    };
    for (grip, mut pose, mut visibility) in &mut grips {
        let left = grip.0;
        let item = items[left as usize];
        let show = active && (!left || item.is_some());
        *visibility = if show {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if !show {
            continue;
        }
        let sign = if left { -1. } else { 1. };
        if matches!(item, Some(Item::Pick | Item::IronPick)) {
            *pose = pick_wrist(sign, if left { 0. } else { phase }, zoom);
            continue;
        }
        let reach = if left { 0. } else { swing };
        pose.translation = Vec3::new(
            (0.548 - 0.339 * reach) * sign * zoom,
            (-0.357 + 0.184 * reach) * zoom,
            -0.525 - 0.10 * reach,
        );
        pose.rotation = wrist(sign, reach);
        pose.scale = Vec3::splat(zoom / 0.7);
    }
    for (hand, mut mesh, mut pose, mut visibility) in &mut held {
        let Some(item) = items[hand.0 as usize] else {
            *visibility = Visibility::Hidden;
            continue;
        };
        *visibility = Visibility::Inherited;
        let handle = models
            .entry(item)
            .or_insert_with(|| meshes.add(solfall::cargo_models::model(item)));
        if mesh.0 != *handle {
            mesh.0 = handle.clone();
        }
        if matches!(item, Item::Pick | Item::IronPick) {
            *pose = pick_in_hand(if hand.0 { -1. } else { 1. });
        } else if layout::limit(item) == 1 {
            let sign = if hand.0 { -1. } else { 1. };
            let reach = if hand.0 { 0. } else { swing };
            let shaft = Vec3::new(
                sign * (-0.24 - 0.14 * reach),
                0.95 - 0.56 * reach,
                -0.27 - 0.64 * reach,
            )
            .normalize();
            let side = shaft.cross(Vec3::new(-0.18 * sign, 0., -1.)).normalize();
            let rotation = wrist(sign, reach).inverse()
                * Quat::from_mat3(&Mat3::from_cols(shaft, side.cross(shaft), side));
            *pose = Transform::from_rotation(rotation)
                .with_scale(Vec3::splat(0.50))
                .with_translation(rotation * Vec3::new(0.125, -0.055, 0.));
        } else {
            *pose = Transform::from_xyz(0., 0.032, -0.075)
                .with_rotation(Quat::from_rotation_y(0.55))
                .with_scale(Vec3::splat(0.24));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tool_hits_take_up_to_four_and_spend_one_use_only_on_success() {
        use crate::shift::Target;
        use ResourceKind as R;

        let mut valley = valley::Valley::new(0);
        for (tool, kind) in [
            (Tool::Pick, R::Copper),
            (Tool::Axe, R::Resin),
            (Tool::Shovel, R::Clay),
        ] {
            for item in tool.tiers() {
                let id = valley
                    .nearest_matching(kind, Vec3::ZERO, |n| !n.requires_drill())
                    .unwrap()
                    .id;
                let mut field = Field {
                    target: Target::Resource(id),
                    ..default()
                };
                field.works.factory.inventory.add(item, 2);
                let bar = &mut field.pack.layout;
                bar.reconcile(&field.works.factory.inventory);
                bar.equip(item);
                let hand = bar.hand();
                bar.damage(hand, item.durability() - 1);
                valley.harvest(id, valley.remaining(id) - 10, 0);

                // Even the last swing takes four, then the fresh spare takes over.
                field.take(&mut valley, false).unwrap();
                assert_eq!(field.works.factory.inventory.get(kind.item()), 4);
                assert_eq!(field.works.factory.inventory.get(item), 1);
                assert_eq!(field.pack.layout.wear(hand), 0);
                field.take(&mut valley, false).unwrap();
                assert_eq!(valley.remaining(id), 2);
                assert_eq!(field.pack.layout.wear(hand), 1);
                field.take(&mut valley, false).unwrap();
                assert_eq!(valley.remaining(id), 0);
                assert!(field.take(&mut valley, false).is_err());
                assert_eq!(field.works.factory.inventory.get(kind.item()), 10);
                assert_eq!(field.pack.layout.wear(hand), 2);
            }
        }
    }

    #[test]
    fn every_gathering_tool_breaks_on_its_last_use_and_keeps_the_spares_wear() {
        use crate::shift::Target;
        use Item::*;
        use ResourceKind as R;

        let mut valley = valley::Valley::new(0);
        for (item, kind, life) in [
            (Pick, R::Copper, 384),
            (Axe, R::Resin, 384),
            (Shovel, R::Clay, 384),
            (IronPick, R::Copper, 1_152),
            (IronAxe, R::Resin, 1_152),
            (IronShovel, R::Clay, 1_152),
        ] {
            assert_eq!(item.durability(), life, "{item:?}");
            let node = valley.nearest(kind, Vec3::ZERO).unwrap().id;
            let mut field = Field {
                target: Target::Resource(node),
                ..default()
            };
            field.works.factory.inventory.add(item, 2);
            let bar = &mut field.pack.layout;
            bar.reconcile(&field.works.factory.inventory);
            bar.equip(item);
            let hand = bar.hand();
            let spare = bar.find(item).unwrap();
            assert_ne!(hand, spare);
            bar.damage(hand, life - 1);
            bar.damage(spare, life - 3);

            // A batch ends at the break, even with another tool available.
            field.take(&mut valley, true).unwrap();
            assert_eq!(field.works.factory.inventory.get(kind.item()), 1);
            assert_eq!(field.works.factory.inventory.get(item), 1);
            assert_eq!(field.pack.layout.held(), Some(item));
            assert_eq!(field.pack.layout.wear(hand), life - 3);
            field.take(&mut valley, true).unwrap();
            assert_eq!(field.works.factory.inventory.get(kind.item()), 4);
            assert_eq!(field.works.factory.inventory.get(item), 0);
            assert_eq!(field.pack.layout.held(), None);
            assert_eq!(field.pack.layout.wear(hand), 0);
        }
        // The wooden hammer is reusable equipment and never spends wear.
        assert_eq!(Hammer.durability(), 0);
    }

    #[test]
    fn unlocking_is_only_needed_when_the_tool_must_move() {
        let mut field = Field::default();
        assert_eq!(Tool::Pick.equip_blocker(&field), None);
        field.works.factory.inventory.add(Item::IronPick, 1);
        let bar = &mut field.pack.layout;
        bar.reconcile(&field.works.factory.inventory);
        let source = bar.find(Item::IronPick).unwrap();
        bar.toggle_lock(source);
        let warning = Tool::Pick.equip_blocker(&field).unwrap();
        assert_eq!(warning, "Tab · Unlock tool with L");
        field.select_tool(Tool::Pick);
        assert_eq!(field.message, warning);
        assert_eq!(field.pack.layout.held(), None);

        // A lower tier in the offhand is still a valid alternative.
        field.works.factory.inventory.add(Item::Pick, 1);
        let bar = &mut field.pack.layout;
        bar.reconcile(&field.works.factory.inventory);
        assert!(bar.move_slot(bar.find(Item::Pick).unwrap(), OFF));
        bar.damage(OFF, 17);
        assert_eq!(Tool::Pick.equip_blocker(&field), None);
        field.select_tool(Tool::Pick);
        let bar = &mut field.pack.layout;
        assert_eq!(bar.held(), Some(Item::Pick));
        assert_eq!(bar.wear(bar.hand()), 17);
        assert!(bar.locked(source));
        bar.toggle_lock(bar.hand());
        bar.selected = 1;
        assert_eq!(Tool::Pick.equip_blocker(&field), None);
        field.select_tool(Tool::Pick);
        assert_eq!(field.pack.layout.held(), Some(Item::Pick));
        assert!(field.pack.layout.locked(field.pack.layout.hand()));
    }

    #[test]
    fn build_shortcuts_reserve_space_until_one_is_cleared() {
        use crate::shift::build_menu::Blueprint;
        use solfall_sim::StationKind;
        let mut field = Field::default();
        field.works.factory.inventory.add(Item::Axe, 1);
        let bar = &mut field.pack.layout;
        bar.reconcile(&field.works.factory.inventory);
        let build = Blueprint::Station(StationKind::Workbench);
        for i in 0..10 {
            bar.bind(i, Some(build)).unwrap();
        }
        let before = bar.clone();
        assert_eq!(
            Tool::Axe.equip_blocker(&field),
            Some("B · Clear a build shortcut")
        );
        field.select_tool(Tool::Axe);
        assert_eq!(field.message, "B · Clear a build shortcut");
        assert_eq!(field.pack.layout, before);
        field.pack.layout.bind(5, None).unwrap();
        assert_eq!(Tool::Axe.equip_blocker(&field), None);
        field.select_tool(Tool::Axe);
        assert_eq!(field.pack.layout.selected, 5);
        assert_eq!(field.pack.layout.held(), Some(Item::Axe));
    }

    #[test]
    fn pick_strikes_point_first_and_returns_to_the_same_grip() {
        // Model coordinates from cargo_shapes: the handle passes through
        // the palm, the head spans ±43 cm along the item's local Z axis.
        let grip = Vec3::new(-0.25, 0.11, 0.);
        let front = Vec3::new(0.07, 0.11, -0.43);
        let rear = Vec3::new(0.07, 0.11, 0.43);
        for sign in [-1., 1.] {
            let tool = pick_in_hand(sign);
            assert!(tool.transform_point(grip).length() < 0.025);
            for fov in [50_f32, 70., 95.] {
                let zoom = (0.5 * fov.to_radians()).tan();
                let pose = |t| pick_wrist(sign, t, zoom).mul_transform(tool);
                let screen = |p: Vec3| p.xy() / (-p.z * zoom);
                let rest = pose(0.);
                assert_eq!(rest, pose(1.));
                let tip = |t| pose(t).transform_point(front);
                assert!(screen(tip(0.)).x * sign > 0.25);
                assert!(screen(tip(0.18)).y > screen(tip(0.)).y);
                assert!(screen(tip(0.46)).length() < 0.05);
                for frame in 0..=20 {
                    let t = frame as f32 / 20.;
                    let back = pose(t).transform_point(rear);
                    let point = tip(t);
                    assert!(back.z < -0.035);
                    assert!(point.z < back.z && point.y < back.y);
                    assert!((point - back).normalize().z < -0.6);
                }
            }
        }
    }
}
