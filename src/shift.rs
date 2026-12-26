//! Valley actions use the same camera, keyboard and fixed clock in a real game and MCP.
mod construction;
mod interface;
mod markers;
pub mod saves;
pub mod showcase;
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
use solfall_sim::{HZ, Id, Item, Recipe};

const REACH: f32 = 6.;
const FULL: u32 = 1000;
const PICK_USES: u32 = 192;
const PAGE_SIZE: usize = 12;

pub struct ShiftPlugin;

#[derive(SystemSet, Debug, Clone, Copy, Hash, Eq, PartialEq)]
pub struct Gameplay;

impl Plugin for ShiftPlugin {
    fn build(&self, app: &mut App) {
        markers::install(app);
        let mut plant = Plant::default();
        plant.placeholders(false);
        app.insert_resource(plant)
            .add_plugins(PlantPlugin)
            .add_plugins(solfall::console_view::ConsolePlugin)
            .init_resource::<Field>()
            .add_systems(
                PostUpdate,
                cargo
                    .before(bevy::transform::TransformSystem::TransformPropagate)
                    .before(bevy::render::view::VisibilitySystems::CalculateBounds),
            )
            .add_systems(PostStartup, interface::setup)
            .add_systems(
                Update,
                (interface::clicks, play, interface::refresh)
                    .chain()
                    .after(crate::controls)
                    .before(crate::camera)
                    .in_set(Gameplay),
            );
    }
}

fn cargo(plant: Res<Plant>, mut models: solfall::cargo_models::CargoModels) {
    models.sync(plant.cargo_poses());
}

#[derive(Default, Clone, Copy, PartialEq, Eq, Debug)]
enum Target {
    #[default]
    Air,
    Resource(u32),
    River,
    Station(Id),
}

#[derive(Resource)]
pub struct Field {
    pub works: Installations,
    build: construction::Construction,
    workshop: workshop::Workshop,
    page: usize,
    food: u32,
    wear: u32,
    remainder: f64,
    target: Target,
    action: Option<Recipe>,
    message: String,
    message_in_pack: bool,
    message_until: u64,
    next_take: Option<u64>,
    revision: u64,
}

impl Default for Field {
    fn default() -> Self {
        Self {
            works: default(),
            build: default(),
            workshop: default(),
            page: 0,
            food: FULL,
            wear: 0,
            remainder: 0.,
            target: default(),
            action: None,
            message: String::new(),
            message_in_pack: false,
            message_until: 0,
            next_take: None,
            revision: 0,
        }
    }
}

impl Field {
    pub fn can_sprint(&self) -> bool {
        self.food > 0
    }

    fn tell(&mut self, result: Result<String, String>) {
        self.message = result.unwrap_or_else(|reason| reason);
        self.message_until = self.works.factory.ticks + u64::from(HZ) * 3;
        self.revision += 1;
    }

    fn tick(
        &mut self,
        valley: &mut Valley,
        feet: Vec3,
        sprinting: bool,
        buildings: &crate::building::Buildings,
    ) {
        self.works.tick(valley);
        let now = self.works.factory.ticks;
        if now.is_multiple_of(u64::from(HZ)) {
            if sprinting || now.is_multiple_of(2 * u64::from(HZ)) {
                self.food = self.food.saturating_sub(1);
            }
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

    fn eat(&mut self) -> Result<String, String> {
        if self.food == FULL {
            return Err("Already full".into());
        }
        for (item, refill) in [(Item::Berries, 160), (Item::Roots, 260)] {
            if self.works.factory.inventory.take(item, 1) {
                self.food = (self.food + refill).min(FULL);
                return Ok(format!(
                    "Ate {}   ·   {}% full",
                    item.name().to_lowercase(),
                    self.food.div_ceil(10)
                ));
            }
        }
        Err("No food in pack. Look for berries or roots.".into())
    }

    fn craft(&mut self, recipe: Recipe) -> Result<String, String> {
        self.works.factory.craft(recipe, 1)?;
        Ok(format!("Made  {}", recipe.output().0.name()))
    }

    fn water(&mut self) -> Result<String, String> {
        let bag = &mut self.works.factory.inventory;
        let capacity = bag.get(Item::Pail).saturating_mul(4);
        if capacity == 0 {
            return Err("A pail holds 4 L. Make one from three iron ingots.".into());
        }
        let space = capacity.saturating_sub(bag.get(Item::Water));
        if space == 0 {
            return Err("All pails full".into());
        }
        let added = space.min(4);
        bag.add(Item::Water, added);
        Ok(format!("Fresh water    +{added} L"))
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
        let rock = node.kind.drillable() || (node.kind == ResourceKind::Stone && node.height > 0.5);
        let chip = node.kind == ResourceKind::Stone
            && rock
            && self.works.factory.inventory.get(Item::Pick) == 0
            && !group;
        if rock && !chip && self.works.factory.inventory.get(Item::Pick) == 0 {
            return Err("Needs a stone pick. Open the pack with Tab.".into());
        }
        if group && self.food == 0 {
            return Err("Eat before gathering a full batch. E still gathers.".into());
        }
        let limit = if group {
            64
        } else if rock {
            1
        } else {
            4
        };
        let max = if rock {
            limit.min(PICK_USES - self.wear)
        } else {
            limit
        };
        let count = valley.harvest(id, max, self.works.factory.ticks / u64::from(HZ));
        if count == 0 {
            return Err("Deposit exhausted".into());
        }
        let bag = &mut self.works.factory.inventory;
        bag.add(item, count);
        self.food = self
            .food
            .saturating_sub(if rock { count } else { count.div_ceil(4) });
        let mut broken = "";
        if rock && !chip {
            self.wear += count;
            if self.wear == PICK_USES {
                bag.take(Item::Pick, 1);
                self.wear = 0;
                broken = "    ·    Pick worn out";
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
    pub fn report(&self) -> serde_json::Value {
        let items: std::collections::BTreeMap<_, _> = self
            .works
            .factory
            .inventory
            .iter()
            .map(|(k, v)| (k.name(), v))
            .collect();
        serde_json::json!({"items":items,"food":self.food,"wear":self.wear,"ticks":self.works.factory.ticks,
            "objective":interface::objective(self), "workshop":self.workshop.report(&self.works,self.target), "message":self.message,"target":match self.target {Target::Resource(id)=>Some(id),_=>None}})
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
) -> Target {
    let (eye, forward) = ray(player);
    let reach = buildings
        .raycast(eye, forward, REACH)
        .map_or(REACH, |hit| hit.distance);
    let station = works.pick(eye, forward, reach);
    if let Some(hit) = valley.pick(eye, forward, station.map_or(reach, |(_, d)| d)) {
        return Target::Resource(hit.id);
    }
    if let Some((id, _)) = station {
        return Target::Station(id);
    }
    if forward.y < -0.001 {
        let dist = (valley::WATER_Y - eye.y) / forward.y;
        let p = eye + forward * dist;
        if (0.0..=reach).contains(&dist) && valley::water(p.x, p.z) {
            return Target::River;
        }
    }
    Target::Air
}

fn play(
    keys: Res<ButtonInput<KeyCode>>,
    player: Res<Player>,
    session: Res<Session>,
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
    if session.paused || session.pack || !keys.pressed(KeyCode::KeyE) {
        field.next_take = None;
    }
    if session.paused {
        return;
    }
    let f = &mut *field;
    if !f.build.active() || session.pack {
        ghost.clear();
    }
    if f.message_in_pack && !session.pack {
        f.message.clear();
        f.message_in_pack = false;
        f.revision += 1;
    }
    let before = f.works.factory.ticks;
    f.remainder += time.delta_secs_f64().min(0.25) * f64::from(HZ);
    while f.remainder >= 1. {
        f.tick(
            &mut valley,
            player.motion.feet,
            player.motion.velocity.xz().length() > 5.5,
            site.buildings(),
        );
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
    let target = if session.pack {
        Target::Air
    } else {
        aim(&player, &valley, &f.works, site.buildings())
    };
    if f.target != target {
        f.target = target;
        valley.highlight(if let Target::Resource(id) = target {
            Some(id)
        } else {
            None
        });
        f.revision += 1;
    }
    use KeyCode::*;
    if !session.pack {
        console.update_trace(time.delta_secs());
        if f.operate_console(
            &mut console,
            &keys,
            &player,
            &valley,
            &mut plant,
            site.buildings(),
        ) {
            f.next_take = None;
            return;
        }
    }
    if session.pack {
        plant.preview(None);
        plant.preview_link(None);
        let pages = f
            .works
            .factory
            .inventory
            .iter()
            .count()
            .div_ceil(PAGE_SIZE)
            .max(1);
        f.page = f.page.min(pages - 1);
        if keys.any_just_pressed([BracketLeft, BracketRight]) {
            f.page = (f.page
                + if keys.just_pressed(BracketLeft) {
                    pages - 1
                } else {
                    1
                })
                % pages;
            f.revision += 1;
        }
    }
    if !session.pack {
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
    let outcome = if keys.just_pressed(KeyC) {
        f.eat()
    } else if session.pack {
        let craft = if keys.just_pressed(Digit1) {
            Some(Recipe::Pick)
        } else if keys.just_pressed(Digit2) {
            Some(Recipe::Hammer)
        } else {
            clicked
        };
        let Some(recipe) = craft else { return };
        f.craft(recipe)
    } else if keys.just_pressed(KeyG)
        || keys.just_pressed(KeyE)
        || (target != Target::Air && f.next_take.is_some_and(|due| f.works.factory.ticks >= due))
    {
        f.next_take = keys.pressed(KeyE).then_some(f.works.factory.ticks + 7);
        f.take(&mut valley, keys.just_pressed(KeyG))
    } else {
        return;
    };
    f.message_in_pack = session.pack;
    f.tell(outcome);
}

#[cfg(test)]
mod tests {
    use super::*;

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
        assert_eq!(f.wear, 0);
        f.craft(Recipe::Pick).unwrap();
        assert_eq!(f.works.factory.inventory.get(Item::Pick), 1);
    }

    #[test]
    fn no_free_ore_and_no_hunger_dead_end() {
        let mut v = Valley::new(0);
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
        f.craft(Recipe::Pick).unwrap();
        f.target = Target::Resource(copper);
        for _ in 0..3 {
            f.take(&mut v, true).unwrap();
        }
        assert_eq!(f.works.factory.inventory.get(Item::RawCopper), 192);
        assert_eq!(v.remaining(copper), 7008);
        assert_eq!(f.works.factory.inventory.get(Item::Pick), 0);
        f.food = 0;
        f.target = Target::Resource(v.nearest(ResourceKind::Berries, Vec3::ZERO).unwrap().id);
        assert!(!f.can_sprint() && f.take(&mut v, true).is_err());
        f.take(&mut v, false).unwrap();
        f.eat().unwrap();
        assert!(f.can_sprint());
        f.works.factory.validate().unwrap();
    }
}
