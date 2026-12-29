//! Valley actions use the same camera, keyboard and fixed clock in a real game and MCP.
#[cfg(feature = "benchmark")]
pub(crate) mod benchmark;
mod build_menu;
mod construction;
pub(crate) mod feedback;
pub(crate) mod guide;
mod interface;
#[cfg(feature = "dev-mcp")]
pub(crate) use interface::Group as FieldLayer;
mod hands;
mod markers;
mod pack;
pub mod saves;
pub mod showcase;
mod tour;
mod vents;
mod workshop;
use crate::{
    install::Installations,
    plant::{Plant, PlantPlugin},
};

use crate::{
    Player, Session,
    motion::EYE_HEIGHT,
    valley::{self, ResourceKind, Valley},
};
use bevy::prelude::*;
use solfall::sound::Cue;
use solfall_sim::{HZ, Id, Item, Recipe};

const REACH: f32 = 6.;
const PICK_USES: u32 = Item::Pick.durability();
const GATHER_PER_HIT: u32 = 4;
const TAKE_KEY: KeyCode = KeyCode::KeyC;
const BATCH_KEY: KeyCode = KeyCode::KeyG;
const QUICK_GATHER: bool = cfg!(feature = "playtest-tools");

pub struct ShiftPlugin;

#[derive(SystemSet, Debug, Clone, Copy, Hash, Eq, PartialEq)]
pub struct Gameplay;

impl Plugin for ShiftPlugin {
    fn build(&self, app: &mut App) {
        markers::install(app);
        build_menu::install(app);
        guide::install(app);
        let mut plant = Plant::default();
        plant.placeholders(false);
        app.insert_resource(plant)
            .add_plugins((PlantPlugin, solfall::gather_hint::GatherHintPlugin))
            .add_plugins(solfall::console_view::ConsolePlugin)
            .insert_resource(Field::new_shift(cfg!(feature = "first-plate-demo")))
            .init_resource::<pack::tooltip::Tip>()
            .init_resource::<interface::HudIcons>()
            .add_systems(
                PostUpdate,
                cargo
                    .before(bevy::transform::TransformSystem::TransformPropagate)
                    .before(bevy::render::view::VisibilitySystems::CalculateBounds),
            )
            .add_systems(PostStartup, (interface::setup, hands::setup))
            .add_systems(Update, hands::draw.after(crate::camera))
            .add_systems(
                Update,
                (
                    interface::crafting::input,
                    pack::input,
                    play,
                    hands::sync,
                    guide::update,
                    guide::receipt::notify,
                    interface::refresh,
                    interface::icons,
                    interface::hotbar::refresh,
                    interface::pin::refresh,
                    interface::station::refresh,
                    pack::refresh,
                    interface::crafting::refresh,
                    pack::tooltip::show,
                )
                    .chain()
                    .after(crate::controls)
                    .before(crate::camera)
                    .in_set(Gameplay),
            );
        app.world_mut()
            .resource_mut::<solfall::console_view::ConsoleView>()
            .use_custom_station(pack::supports);
    }
}

fn cargo(
    plant: Res<Plant>,
    field: Option<Res<Field>>,
    mut models: solfall::cargo_models::CargoModels,
) {
    // Workshop tours have belt cargo but no player or dropped stacks.
    let drops = field.as_ref().into_iter().flat_map(|f| &f.drops);
    models.sync(plant.cargo_poses().chain(drops.map(hands::Drop::pose)));
}

#[derive(Default, Clone, Copy, PartialEq, Eq, Debug)]
enum Target {
    #[default]
    Air,
    Resource(u32),
    River,
    Station(Id),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Method {
    Gather,
    Chip,
    Mine,
    Needs(hands::Tool),
    DrillOnly,
}

#[derive(Resource)]
pub struct Field {
    machine_tour: bool,
    pub works: Installations,
    build_menu: build_menu::Menu,
    build: construction::Construction,
    workshop: workshop::Workshop,
    pack: pack::Pack,
    crafting: interface::crafting::Menu,
    drops: Vec<hands::Drop>,
    swing: Option<(u64, u64)>,
    remainder: f64,
    target: Target,
    action: Option<Recipe>,
    cue: Option<Cue>,
    message: String,
    message_in_pack: bool,
    tool_error: bool,
    message_until: u64,
    next_take: Option<u64>,
    revision: u64,
}

impl Default for Field {
    fn default() -> Self {
        Self {
            machine_tour: false,
            works: default(),
            build_menu: default(),
            build: default(),
            workshop: default(),
            pack: default(),
            crafting: default(),
            drops: default(),
            swing: None,
            remainder: 0.,
            target: default(),
            action: None,
            cue: None,
            message: String::new(),
            message_in_pack: false,
            tool_error: false,
            message_until: 0,
            next_take: None,
            revision: 0,
        }
    }
}

impl Field {
    // The product boundary is chosen at startup. Tests and factory benchmarks
    // can still construct a full workshop regardless of the launch feature.
    fn new_shift(demo: bool) -> Self {
        let mut field = Self::default();
        if demo {
            field.works.factory = solfall_sim::Factory::first_plate_demo();
        }
        field
    }

    fn tell(&mut self, result: Result<String, String>) {
        self.tell_as(result, Cue::Resolve);
    }

    fn tell_as(&mut self, result: Result<String, String>, success: Cue) {
        self.cue = Some(if result.is_ok() { success } else { Cue::Reject });
        self.tool_error = false;
        self.message = result.unwrap_or_else(|reason| reason);
        self.message_until = self.works.factory.ticks + u64::from(HZ) * 3;
        self.revision += 1;
    }

    fn tick(&mut self, valley: &mut Valley, feet: Vec3, buildings: &crate::building::Buildings) {
        self.works.tick(valley);
        let now = self.works.factory.ticks;
        if now.is_multiple_of(u64::from(HZ)) {
            valley.regrow(now / u64::from(HZ), |p| {
                feet.xz().distance_squared(p.xz()) < 2.25
                    || self.works.covers(p)
                    || buildings.covers_growth(p)
            });
        }
        if now == self.message_until {
            self.message.clear();
            self.revision += 1;
        }
    }

    // Gathering updates the ledger before the pack is opened. Only the
    // reserved quantities need a lookup in the physical slots.
    fn spendable(&self, item: Item) -> u32 {
        self.works
            .factory
            .inventory
            .get(item)
            .saturating_sub(self.pack.layout.locked_count(item))
    }

    fn unlock_hint(item: Item) -> String {
        crate::site::SiteError::Locked(item).to_string()
    }

    fn fuel_locked(&self) -> bool {
        solfall_sim::FUELS
            .iter()
            .any(|&i| self.works.factory.inventory.get(i) > 0)
            && solfall_sim::FUELS.iter().all(|&i| self.spendable(i) == 0)
    }

    fn locked_ingredient(&self, bill: &[(Item, u32)], batches: u32) -> Option<Item> {
        bill.iter().find_map(|&(item, cost)| {
            let total = self.works.factory.inventory.get(item);
            let need = cost.saturating_mul(batches);
            (total >= need && self.spendable(item) < need).then_some(item)
        })
    }

    // The simulation owns the bill and the inventory ledger. The player's
    // physical stack locks are the one extra condition on a purchase.
    fn check_payment(&self, bill: &[(Item, u32)]) -> Result<(), String> {
        match self.locked_ingredient(bill, 1) {
            Some(item) => Err(Self::unlock_hint(item)),
            None => Ok(()),
        }
    }

    fn paid(&mut self, bill: &[(Item, u32)], batches: u32) {
        // Reconciliation normally preserves the hotbar first. Deduct from
        // the free stack instead when the pack contains reserved stock.
        for &(item, cost) in bill {
            if self.pack.layout.locked_count(item) > 0 {
                self.pack.spent_unlocked(item, cost * batches);
            }
        }
    }

    fn craft_limit(&self, recipe: Recipe) -> Result<u32, String> {
        let factory = &self.works.factory;
        factory.can_craft(recipe, 1)?;
        let (output, units) = recipe.output();
        let mut limit = (u32::MAX - factory.inventory.get(output)) / units;
        for &(item, cost) in recipe.inputs() {
            let available = self.spendable(item);
            if available < cost {
                return Err(Self::unlock_hint(item));
            }
            limit = limit.min(available / cost);
        }
        Ok(limit)
    }

    fn craft(&mut self, recipe: Recipe, maximum: bool) -> Result<String, String> {
        let batches = if maximum {
            self.craft_limit(recipe)?
        } else {
            1
        };
        self.craft_batches(recipe, batches)
    }

    fn craft_batches(&mut self, recipe: Recipe, batches: u32) -> Result<String, String> {
        if let Some(item) = self.locked_ingredient(recipe.inputs(), batches) {
            return Err(Self::unlock_hint(item));
        }
        self.works.factory.craft(recipe, batches)?;
        self.paid(recipe.inputs(), batches);
        self.pack.remember(recipe);
        let item = recipe.output().0;
        self.pack.layout.reconcile(&self.works.factory.inventory);
        if pack::layout::limit(item) == 1 {
            self.pack.layout.equip(item);
        }
        Ok(format!(
            "Made {} × {}",
            batches * recipe.output().1,
            item.name()
        ))
    }

    fn pail_space(&self) -> Result<u32, &'static str> {
        let bag = &self.works.factory.inventory;
        let capacity = bag.get(Item::Pail).saturating_mul(4);
        if capacity == 0 {
            return Err("A pail holds 4 L. Make one from three iron ingots.");
        }
        let space = capacity.saturating_sub(bag.get(Item::Water));
        if space == 0 {
            return Err("All pails full");
        }
        Ok(space)
    }

    fn water(&mut self) -> Result<String, String> {
        let added = self.pail_space()?.min(4);
        self.works.factory.inventory.add(Item::Water, added);
        Ok(format!("Fresh water    +{added} L"))
    }

    fn drill_hint(&self) -> &'static str {
        let factory = &self.works.factory;
        if factory.is_demo() {
            "LV drill in full game · Mine low seams"
        } else if factory
            .progress
            .researched(solfall_sim::Study::PoweredExtraction)
        {
            "B → LV drill · Place on this deposit's flat ore bed"
        } else {
            "Needs LV drill · Mine low seams"
        }
    }

    fn take(&mut self, valley: &mut Valley, group: bool) -> Result<String, String> {
        let id = match self.target {
            Target::Station(_) => return Err("Look beyond the equipment to gather".into()),
            Target::Air => return Err("Aim at a resource within six metres".into()),
            Target::River => return self.water(),
            Target::Resource(id) => id,
        };
        let node = valley.node(id).ok_or("Resource unavailable")?;
        let item = node.kind.item();
        let method = self.method(node);
        if method == Method::DrillOnly {
            return Err(self.drill_hint().into());
        }
        if let Method::Needs(tool) = method {
            if let Some(reason) = tool.equip_blocker(self) {
                return Err(reason.into());
            }
            let next = if tool.available(self) {
                "Middle-click to equip"
            } else {
                "Craft at a Workbench"
            };
            return Err(format!("Equip {}   ·   {next}", tool.label()));
        }
        if method == Method::Chip && group {
            return Err("Equip a pick to mine batches".into());
        }
        let l = &mut self.pack.layout;
        let slot = l.hand();
        let tool = l.held().filter(|_| method == Method::Mine);
        let max = if group {
            // The private batch shortcut spends one use per unit and stops at breakage.
            tool.map_or(64, |t| 64.min(pack::layout::durability(t) - l.wear(slot)))
        } else if method == Method::Chip {
            1
        } else {
            GATHER_PER_HIT
        };
        let count = valley.harvest_by_hand(id, max, self.works.factory.ticks / u64::from(HZ));
        if count == 0 {
            return Err("Deposit exhausted".into());
        }
        let bag = &mut self.works.factory.inventory;
        bag.add(item, count);
        let mut broken = "";
        if let Some(tool) = tool {
            let wear = l.wear(slot) + if group { count } else { 1 };
            if wear == pack::layout::durability(tool) {
                bag.take(tool, 1);
                l.remove(slot, 1);
                l.replace(slot, tool);
                broken = if l.held().is_some() {
                    "    ·    Spare equipped"
                } else {
                    "    ·    Tool worn out"
                };
            } else {
                l.damage(slot, wear);
            }
        }
        Ok(format!(
            "+{count}  {}     ·     {} in pack{broken}",
            item.name(),
            bag.get(item)
        ))
    }

    #[cfg(feature = "dev-mcp")]
    pub fn site_report(&self, site: &crate::site::Site) -> serde_json::Value {
        let buildings = site.buildings();
        serde_json::json!({"count":buildings.iter().len(),"open":buildings.iter().filter(|(_,p)|p.open).count(),"instructions":self.build.instructions()})
    }

    #[cfg(feature = "dev-mcp")]
    pub fn report(&self, layers: &Query<(&FieldLayer, &Node)>) -> serde_json::Value {
        let items: std::collections::BTreeMap<_, _> = self
            .works
            .factory
            .inventory
            .iter()
            .map(|(k, v)| (k.name(), v))
            .collect();
        serde_json::json!({"items":items, "sound":self.cue.map(|cue|format!("{cue:?}")), "crafting": self.crafting.report(), "quick_gather": QUICK_GATHER, "pack":self.pack.report(), "hud":interface::hotbar::report(self, layers),"wear":self.pack.layout.wear(self.pack.layout.hand()),"drops":self.drops,"swing":self.swing,"ticks":self.works.factory.ticks,
            "demo":self.works.factory.is_demo(), "machineTour":self.machine_tour, "objective":interface::objective(self), "workshop":self.workshop.report(self), "message":self.message,"target":match self.target {Target::Resource(id)=>Some(id),_=>None}})
    }
}

fn ray(player: &Player) -> (Vec3, Vec3) {
    let eye = player
        .prior
        .lerp(player.motion.feet, player.accumulator / crate::STEP)
        + EYE_HEIGHT * Vec3::Y;
    let forward =
        Quat::from_rotation_y(player.yaw) * Quat::from_rotation_x(player.pitch) * Vec3::NEG_Z;
    (eye, forward)
}

fn aim(
    player: &Player,
    valley: &Valley,
    works: &Installations,
    buildings: &crate::building::Buildings,
    max_reach: f32,
) -> Target {
    let (eye, forward) = ray(player);
    let reach = buildings
        .raycast(eye, forward, max_reach)
        .map_or(max_reach, |hit| hit.distance);
    let station = works.pick(eye, forward, reach);
    if let Some(hit) = valley.pick(eye, forward, station.map_or(reach, |(_, d)| d)) {
        // Deep spires are drill targets out to construction range. Never
        // extend the reach of a hand tool on harvestable resources.
        return if hit.distance <= REACH
            || valley
                .node(hit.id)
                .is_some_and(valley::Node::requires_drill)
        {
            Target::Resource(hit.id)
        } else {
            Target::Air
        };
    }
    if let Some((id, _)) = station {
        return Target::Station(id);
    }
    if forward.y < -0.001 {
        let dist = (valley::WATER_Y - eye.y) / forward.y;
        let p = eye + forward * dist;
        if (0.0..=reach.min(REACH)).contains(&dist) && valley::water(p.x, p.z) {
            return Target::River;
        }
    }
    Target::Air
}

fn impact(material: ResourceKind, height: f32) -> Cue {
    use ResourceKind::*;
    match material {
        Wood if height < 1. => Cue::HarvestWood,
        Wood | Resin => Cue::Chop,
        Stone => Cue::HarvestStone,
        Clay | Sand => Cue::Earth,
        Coal => Cue::Coal,
        Copper => Cue::Copper,
        Tin => Cue::Tin,
        Iron => Cue::Iron,
        Fiber => Cue::Grass,
        Water => Cue::Resolve,
    }
}

fn play(
    (keys, mouse, wheel): (
        Res<ButtonInput<KeyCode>>,
        Res<ButtonInput<MouseButton>>,
        Res<bevy::input::mouse::AccumulatedMouseScroll>,
    ),
    player: Res<Player>,
    (mut session, guide, mut ui_was_open): (ResMut<Session>, Res<guide::Guide>, Local<bool>),
    time: Res<Time<Real>>,
    mut field: ResMut<Field>,
    mut valley: ResMut<Valley>,
    (mut plant, mut site, mut ghost, mut console): (
        ResMut<Plant>,
        ResMut<crate::site::Site>,
        ResMut<crate::site::Ghost>,
        ResMut<solfall::console_view::ConsoleView>,
    ),
) {
    // Menu buttons act on press, so their dismissal edge must not swing
    // the tool or place a block in the world underneath.
    let world_click = !*ui_was_open;
    *ui_was_open = session.background
        || session.paused
        || session.pack
        || guide.owns_input()
        || console.is_open()
        || field.build_menu.consumed;
    let holding = keys.pressed(TAKE_KEY) || mouse.pressed(MouseButton::Left);
    if session.paused || session.pack || guide.owns_input() || !holding {
        field.next_take = None;
    }
    let f = &mut *field;
    if session.paused {
        if f.target != Target::Air {
            plant.inspect_supply(None);
            f.target = Target::Air;
            valley.highlight(None);
            f.revision += 1;
        }
        return;
    }
    if !f.build.active() || session.pack {
        ghost.clear();
    }
    if f.message_in_pack != session.pack {
        f.message_in_pack = session.pack;
        if !f.message.is_empty() {
            f.message.clear();
            f.revision += 1;
        }
    }
    let before = f.works.factory.ticks;
    f.remainder += time.delta_secs_f64().min(0.25) * f64::from(HZ);
    while f.remainder >= 1. {
        f.tick(&mut valley, player.motion.feet, site.buildings());
        f.remainder -= 1.;
    }
    if before != f.works.factory.ticks {
        f.works.sync(&mut plant);
        if (matches!(f.target, Target::Station(_)) && f.works.factory.ticks / 3 != before / 3)
            || (!f.works.factory.stations.is_empty() && f.works.factory.ticks / 10 != before / 10)
        {
            f.revision += 1;
        }
    }
    if session.background {
        f.action = None;
        f.next_take = None;
        return;
    }
    let target = if session.pack || guide.open || f.build_menu.open {
        Target::Air
    } else {
        let construction = f.workshop.construction_aim()
            || keys.any_just_pressed([KeyCode::KeyM, KeyCode::KeyK, KeyCode::KeyX]);
        let range = if construction {
            crate::install::BUILD_REACH
        } else {
            REACH
        };
        aim(&player, &valley, &f.works, site.buildings(), range)
    };
    let inspect = match target {
        Target::Station(id) if !f.workshop.construction_aim() && !f.build.active() => Some(id),
        _ => None,
    };
    if plant.inspected() != inspect {
        plant.inspect_supply(inspect);
    }
    if f.target != target {
        f.target = target;
        valley.highlight(if let Target::Resource(id) = target {
            Some(id)
        } else {
            None
        });
        f.revision += 1;
    }
    if f.build_menu.consumed {
        f.action = None;
        f.next_take = None;
        plant.preview(None);
        plant.preview_link(None);
        ghost.clear();
        return;
    }
    if guide.owns_input() {
        f.action = None;
        return;
    }
    use KeyCode::*;
    let mut keys = std::borrow::Cow::Borrowed(&*keys);
    if !session.pack {
        if !console.is_open() && !keys.any_just_pressed([Tab, Escape]) {
            if f.build_shortcut(&keys, wheel.delta.y) {
                plant.preview(None);
                plant.preview_link(None);
                ghost.clear();
                return;
            }
            f.conveyor_mouse(&mouse, world_click);
            if f.building() {
                if keys.just_pressed(KeyC) && !f.workshop.moving() {
                    keys.to_mut().press(KeyE);
                }
                if keys.just_pressed(KeyK) {
                    keys.to_mut().press(KeyQ);
                }
            } else {
                f.hands_input(&keys, wheel.delta.y, &player);
            }
            if world_click && mouse.just_pressed(MouseButton::Right) {
                if f.building() {
                    keys.to_mut().press(KeyE);
                } else if matches!(f.target, Target::Station(_)) {
                    keys.to_mut().press(KeyI);
                } else if f.recover(player.motion.feet) {
                    return;
                } else if target == Target::Air {
                    keys.to_mut().press(KeyC);
                }
            }
            if mouse.just_pressed(MouseButton::Middle) {
                keys.to_mut().press(KeyT);
            }
            if keys.just_pressed(KeyT)
                && !f.building()
                && let Target::Resource(id) = target
                && let Some(node) = valley.node(id)
            {
                match f.method(node) {
                    Method::Needs(tool) => f.select_tool(tool),
                    Method::Chip => f.select_tool(hands::Tool::Pick),
                    Method::DrillOnly => {
                        let reason = f.drill_hint();
                        f.tell(Err(reason.into()));
                    }
                    _ => {}
                }
                return;
            }
        }

        if !console.is_open()
            && !f.building()
            && keys.just_pressed(KeyI)
            && let Target::Station(id) = target
            && let Some(station) = f.works.factory.stations.get(&id)
            && station.kind.is_bench()
            && f.works.reachable(player.motion.feet, id)
        {
            session.pack = true;
            f.open_workbench(station.kind);
            f.next_take = None;
            return;
        }
        console.update_trace(time.delta_secs());
        if f.operate_console(
            &mut console,
            &keys,
            &player,
            &valley,
            &mut plant,
            site.buildings(),
        ) {
            console.restrict_pack_costs(|item| f.spendable(item));
            f.next_take = None;
            return;
        }
    }
    if session.pack {
        plant.preview(None);
        plant.preview_link(None);
    } else {
        if keys.just_pressed(KeyH) && !f.build.active() {
            f.cancel_tool();
            plant.preview(None);
            plant.preview_link(None);
        }
        if construction::operate(&keys, &player, f, &valley, &mut site, &mut ghost)
            || f.handle_workshop(&keys, &player, &mut valley, &mut plant, site.buildings())
        {
            f.next_take = None;
            return;
        }
    }
    let clicked = f.action.take();
    let mut cue = Cue::Resolve;
    let outcome = if session.pack {
        if !f.crafting.open {
            return;
        }
        let Some(recipe) = clicked else { return };
        f.craft_here(recipe, player.motion.feet)
    } else if (QUICK_GATHER && keys.just_pressed(BATCH_KEY))
        || keys.just_pressed(TAKE_KEY)
        || (world_click && mouse.just_pressed(MouseButton::Left))
        || (target != Target::Air && f.next_take.is_some_and(|due| f.works.factory.ticks >= due))
    {
        let period = if f
            .pack
            .layout
            .held()
            .is_some_and(|i| pack::layout::durability(i) > PICK_USES)
        {
            4
        } else {
            7
        };
        f.next_take = holding.then_some(f.works.factory.ticks + period);
        f.swing = Some((f.works.factory.ticks, period));
        if target == Target::Air {
            f.next_take = None;
            f.cue = None;
            return;
        }
        if let Target::Resource(id) = target
            && let Some(node) = valley.node(id)
        {
            cue = impact(node.kind, node.height);
        }
        let result = f.take(&mut valley, QUICK_GATHER && keys.just_pressed(BATCH_KEY));
        if result.is_err() {
            f.next_take = None;
        }
        result
    } else {
        return;
    };
    f.message_in_pack = session.pack;
    f.tell_as(outcome, cue);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filling_pails_obeys_the_same_capacity_as_the_prompt() {
        let mut f = Field::default();
        assert!(f.pail_space().is_err());
        assert!(f.water().is_err());
        f.works.factory.inventory.add(Item::Pail, 1);
        f.works.factory.inventory.add(Item::Water, 3);
        assert_eq!(f.pail_space(), Ok(1));
        f.water().unwrap();
        assert_eq!(f.pail_space(), Err("All pails full"));
        assert!(f.water().is_err());
        assert_eq!(f.works.factory.inventory.get(Item::Water), 4);
        f.works.factory.inventory.add(Item::Pail, 1);
        assert_eq!(f.pail_space(), Ok(4));
        f.water().unwrap();
        assert_eq!(f.works.factory.inventory.get(Item::Water), 8);
    }

    fn place_workbench(field: &mut Field) {
        let f = &mut field.works.factory;
        f.inventory.add(Item::Wood, 4);
        f.place(
            solfall_sim::StationKind::Workbench,
            solfall_sim::Tile::default(),
        )
        .unwrap();
    }

    #[test]
    fn you_can_replace_the_last_pick_when_loose_stone_runs_out() {
        let mut v = Valley::new(0);
        let stones: Vec<_> = v
            .nodes()
            .iter()
            .copied()
            .filter(|n| n.kind == ResourceKind::Stone)
            .collect();
        for node in stones.iter().filter(|n| n.height <= 0.5) {
            assert_eq!(v.harvest(node.id, node.capacity, 0), node.capacity);
        }
        let id = stones.iter().find(|n| n.height > 0.5).unwrap().id;
        let mut f = Field {
            target: Target::Resource(id),
            ..default()
        };
        f.works.factory.inventory.add(Item::Wood, 2);
        f.works.factory.inventory.add(Item::Fiber, 1);
        assert!(f.take(&mut v, true).is_err());
        for _ in 0..3 {
            f.take(&mut v, false).unwrap();
        }
        assert_eq!(f.works.factory.inventory.get(Item::Stone), 3);
        assert_eq!(f.pack.layout.wear(f.pack.layout.hand()), 0);
        place_workbench(&mut f);
        f.craft(Recipe::Pick, false).unwrap();
        assert_eq!(f.works.factory.inventory.get(Item::Pick), 1);
    }

    #[test]
    fn deep_deposits_reject_every_hand_tool_and_the_private_batch_key() {
        for layout in 0..=2 {
            let mut valley = Valley::new(layout);
            let deep = valley
                .nodes()
                .iter()
                .copied()
                .filter(valley::Node::requires_drill)
                .collect::<Vec<_>>();
            assert!(deep.len() >= 4);
            for node in deep {
                for tool in [None, Some(Item::Pick), Some(Item::IronPick)] {
                    let mut field = Field {
                        target: Target::Resource(node.id),
                        ..default()
                    };
                    let f = &mut field.works.factory;
                    if let Some(item) = tool {
                        f.inventory.add(item, 1);
                        field.pack.layout.reconcile(&f.inventory);
                        field.pack.layout.equip(item);
                    }
                    let before = f.inventory.clone();
                    for batch in [false, true] {
                        assert!(
                            field
                                .take(&mut valley, batch)
                                .unwrap_err()
                                .contains("LV drill")
                        );
                        assert_eq!(valley.remaining(node.id), node.capacity);
                        assert_eq!(field.works.factory.inventory, before);
                        assert_eq!(field.pack.layout.wear(field.pack.layout.hand()), 0);
                    }
                }
            }
        }
    }

    // Test a full tool lifetime on an existing first-generation save too.
    fn original_valley() -> Valley {
        Valley::restore(
            0,
            serde_json::from_str(r#"{"generator":1,"layout":0,"changes":{}}"#).unwrap(),
        )
        .unwrap()
    }

    #[test]
    fn mining_batches_stop_at_the_last_pick_use() {
        let mut v = original_valley();
        let copper = v.nearest(ResourceKind::Copper, Vec3::ZERO).unwrap().id;
        let mut f = Field {
            target: Target::Resource(copper),
            ..default()
        };
        assert!(f.take(&mut v, true).is_err());
        assert_eq!(v.remaining(copper), 7200);
        for kind in [ResourceKind::Wood, ResourceKind::Stone, ResourceKind::Fiber] {
            f.target = Target::Resource(v.nearest(kind, Vec3::ZERO).unwrap().id);
            f.take(&mut v, false).unwrap();
        }
        place_workbench(&mut f);
        f.craft(Recipe::Pick, false).unwrap();
        f.target = Target::Resource(copper);
        for mined in (64..=PICK_USES).step_by(64) {
            f.take(&mut v, true).unwrap();
            assert_eq!(f.works.factory.inventory.get(Item::RawCopper), mined);
            assert_eq!(f.pack.layout.wear(f.pack.layout.hand()), mined % PICK_USES);
        }
        assert_eq!(v.remaining(copper), 7200 - PICK_USES);
        assert_eq!(f.works.factory.inventory.get(Item::Pick), 0);
        assert!(f.take(&mut v, true).is_err());
        assert_eq!(v.remaining(copper), 7200 - PICK_USES);
        f.works.factory.validate().unwrap();
    }

    #[test]
    fn selecting_a_tool_respects_a_full_bar_and_preserves_wear() {
        use pack::layout::{BAR, OFF};
        let mut f = Field::default();
        let bag = &mut f.works.factory.inventory;
        bag.add(Item::Axe, 10);
        bag.add(Item::IronShovel, 1);
        let l = &mut f.pack.layout;
        l.reconcile(bag);
        for slot in BAR..OFF {
            let from = l.find(Item::Axe).unwrap();
            assert!(l.move_slot(from, slot));
        }
        let shovel = l.find(Item::IronShovel).unwrap();
        l.damage(shovel, 71);
        let before = l.clone();
        f.select_tool(hands::Tool::Shovel);
        assert_eq!(before, f.pack.layout);
        assert!(f.message.contains("Free a hotbar slot"));
        let l = &mut f.pack.layout;
        assert!(l.move_slot(BAR + 3, OFF));
        f.select_tool(hands::Tool::Shovel);
        assert_eq!(f.pack.layout.hand(), BAR + 3);
        assert_eq!(f.pack.layout.held(), Some(Item::IronShovel));
        assert_eq!(f.pack.layout.wear(BAR + 3), 71);
        assert_eq!(f.pack.layout.stock(OFF), Some(Item::Axe));
    }

    #[test]
    fn equipped_tool_tier_and_slot_determine_wear_and_batch_size() {
        let mut valley = original_valley();
        let id = valley.nearest(ResourceKind::Iron, Vec3::ZERO).unwrap().id;
        let mut f = Field {
            target: Target::Resource(id),
            ..default()
        };
        let bag = &mut f.works.factory.inventory;
        bag.add(Item::IronPick, 1);
        bag.add(Item::Axe, 1);
        f.pack.layout.reconcile(bag);
        assert!(f.take(&mut valley, true).is_err());
        f.pack.layout.equip(Item::Axe);
        assert!(f.take(&mut valley, true).is_err());
        f.pack.layout.equip(Item::IronPick);
        for _ in 1..Item::IronPick.durability() / 64 {
            f.take(&mut valley, true).unwrap();
        }
        assert_eq!(f.pack.layout.wear(f.pack.layout.hand()), 1_088);
        f.take(&mut valley, true).unwrap();
        assert_eq!(f.works.factory.inventory.get(Item::RawIron), 1_152);
        assert_eq!(f.pack.layout.held(), None);
        assert!(f.take(&mut valley, true).is_err());
    }

    #[test]
    fn stacks_of_water_cannot_be_separated_from_their_pails() {
        let mut f = Field::default();
        f.works.factory.inventory.add(Item::Pail, 1);
        f.water().unwrap();
        f.pack.layout.reconcile(&f.works.factory.inventory);
        for item in [Item::Water, Item::Pail] {
            f.drop_stack(
                f.pack.layout.find(item).unwrap(),
                true,
                &Player::in_valley(),
            );
        }
        assert!(f.drops.is_empty());
        assert!(f.water().is_err());
        assert_eq!(f.works.factory.inventory.get(Item::Water), 4);
    }

    #[test]
    fn workbench_batches_leave_the_locked_stack_in_place() {
        use pack::layout::BAR;
        let mut field = Field::default();
        place_workbench(&mut field);
        let bag = &mut field.works.factory.inventory;
        bag.add(Item::Wood, 68);
        bag.add(Item::Fiber, 6);
        let layout = &mut field.pack.layout;
        layout.reconcile(bag);
        let locked = layout.find(Item::Wood).unwrap();
        layout.toggle_lock(locked);
        let spare = (0..50)
            .find(|&i| layout.stock(i) == Some(Item::Wood) && i != locked)
            .unwrap();
        assert!(layout.move_slot(spare, BAR));
        let before = bag.clone();
        assert_eq!(field.craft_limit(Recipe::Hammer), Ok(2));
        assert!(
            field
                .craft_batches(Recipe::Hammer, 3)
                .unwrap_err()
                .contains("Unlock Wood")
        );
        assert_eq!(field.works.factory.inventory, before);
        assert_eq!(field.pack.previous, None);
        field.craft(Recipe::Hammer, true).unwrap();
        assert_eq!(field.works.factory.inventory.get(Item::Hammer), 2);
        assert_eq!(field.works.factory.inventory.get(Item::Wood), 64);
        assert_eq!(field.pack.layout.count(locked), 64);
        assert!(field.pack.layout.locked(locked));
        assert_eq!(field.spendable(Item::Wood), 0);
        assert_eq!(
            field.craft(Recipe::Hammer, false),
            field.craft(Recipe::Hammer, true)
        );
        assert_eq!(field.works.factory.inventory.get(Item::Wood), 64);
        field.pack.layout.toggle_lock(locked);
        field.craft(Recipe::Hammer, false).unwrap();
        assert_eq!(field.works.factory.inventory.get(Item::Wood), 62);
    }

    #[test]
    fn a_max_craft_does_not_change_the_next_single_craft() {
        let mut f = Field::default();
        place_workbench(&mut f);
        f.works.factory.inventory.add(Item::Wood, 8);
        f.works.factory.inventory.add(Item::Fiber, 4);
        f.craft(Recipe::Hammer, true).unwrap();
        assert_eq!(f.works.factory.inventory.get(Item::Hammer), 4);
        f.works.factory.inventory.add(Item::Wood, 8);
        f.works.factory.inventory.add(Item::Fiber, 4);
        f.craft(Recipe::Hammer, false).unwrap();
        assert_eq!(f.works.factory.inventory.get(Item::Hammer), 5);
        assert_eq!(f.works.factory.inventory.get(Item::Wood), 6);
    }
}
