//! Interaction with installed equipment. A preview never consumes materials.
#[cfg(test)]
use super::Installations;
use super::{Field, Plant, Player, Target, Valley, ray};
use crate::{
    install::{Area, BUILD_REACH, blocks_spawn},
    valley,
};
use bevy::prelude::*;
use solfall_sim::{Id, Inventory, Item, LinkKind, Recipe, StationKind as Kind, Study};

mod batch;
mod console;
mod conveyor;
mod lines;
#[cfg(test)]
mod tests;

const FACING: [&str; 4] = ["North", "East", "South", "West"];

/// Snapshot only the operator's settings. A new machine has its own stock,
/// progress, deposit and ports, even when the original keeps working.
#[derive(Clone, Copy)]
struct CopiedSetup {
    id: Id,
    recipe: Option<Recipe>,
}

#[derive(Default)]
pub(super) struct Workshop {
    placing: bool,
    kind: usize,
    turns: u8,
    copied: Option<CopiedSetup>,
    // Keep the original station installed and operating until confirmation.
    moving: Option<Id>,
    conveyor: conveyor::Tool,
    source: Option<Id>,
    service: Option<LinkKind>,
    meter: solfall_console::routing::RouteMeter,
    connected: bool,
    bench: std::collections::BTreeMap<Kind, Recipe>,
    study: usize,
    stock: usize,
    note: String,
    pub(super) vent_warning: Option<&'static str>,
}

fn cycle(i: usize, count: usize, backwards: bool) -> usize {
    if backwards {
        (i + count - 1) % count
    } else {
        (i + 1) % count
    }
}

fn bill(items: &[(Item, u32)]) -> String {
    items
        .iter()
        .map(|(i, n)| format!("{n} {}", i.name()))
        .collect::<Vec<_>>()
        .join("   ·   ")
}

fn check_bench(kind: Kind, recipe: Recipe) -> Result<(), String> {
    if let Some(tier) = recipe.bench()
        && !kind.supports_bench(tier)
    {
        return Err(format!("Requires {}", tier.name()));
    }
    Ok(())
}

fn summary(bag: &Inventory) -> String {
    let mut items = bag.iter();
    let mut line = items
        .by_ref()
        .take(3)
        .map(|(i, n)| format!("{n} {}", i.name()))
        .collect::<Vec<_>>()
        .join("   /   ");
    if items.next().is_some() {
        line.push_str(" …");
    }
    line
}

fn storable(bag: &Inventory) -> impl Iterator<Item = (Item, u32)> {
    bag.iter()
        .filter(|(i, _)| i.durability() == 0 && !matches!(i, Item::Water | Item::Pail))
}

pub(super) fn order_ready(f: &solfall_sim::Factory) -> bool {
    // Both end studies have the same prerequisite. Neither order may strand the other.
    !f.is_demo() && Study::ALL.iter().all(|&s| f.progress.researched(s))
}

fn ground(p: Vec3) -> f32 {
    valley::height(p.x, p.z)
}

fn point(player: &Player, buildings: &crate::building::Buildings) -> Option<Vec3> {
    let (eye, dir) = ray(player);
    let hit = buildings.raycast(eye, dir, BUILD_REACH);
    let limit = hit.map_or(BUILD_REACH, |h| h.distance);
    if let Some(distance) = super::construction::terrain(eye, dir, limit) {
        return Some(eye + distance * dir);
    }
    hit.filter(|h| h.normal.y > 0.9)
        .map(|h| h.point + Vec3::Y * 0.0001)
}

impl Workshop {
    pub(super) fn choose(&mut self, kind: Kind) {
        self.kind = Kind::ALL.iter().position(|&k| k == kind).unwrap();
        self.placing = true;
    }

    pub(super) fn moving(&self) -> bool {
        self.moving.is_some()
    }

    pub(super) fn construction_aim(&self) -> bool {
        self.placing || self.source.is_some()
    }

    fn laying_belt(&self) -> bool {
        self.placing && !self.moving() && self.selected() == Kind::BeltPost
    }

    pub(super) fn objective(&self) -> Option<&'static str> {
        if self.moving() {
            Some("Choose a new site or rotate in place")
        } else if self.laying_belt() {
            Some("Snap conveyors to ground or industrial ports")
        } else if self.placing {
            Some("Check clearance and material costs")
        } else if self.source.is_some() {
            Some("Aim at the receiving station")
        } else {
            None
        }
    }

    pub(super) fn selected(&self) -> Kind {
        Kind::ALL[self.kind]
    }

    fn retrofit_target(&self, field: &Field) -> Option<Id> {
        let Target::Station(id) = field.target else {
            return None;
        };
        (!self.selected().upgrade_cost().is_empty()
            && field.works.factory.stations.get(&id)?.kind == Kind::Hearth)
            .then_some(id)
    }

    fn bench_job(&self, kind: Kind) -> Recipe {
        self.bench.get(&kind).copied().unwrap_or_else(|| {
            if kind == Kind::Workbench {
                Recipe::Plank
            } else {
                kind.recipes()[0]
            }
        })
    }

    fn cargo(&self, bag: &Inventory) -> Option<(Item, u32)> {
        let mut items = storable(bag);
        let first = items.next()?;
        Some(if self.stock == 0 {
            first
        } else {
            items.nth(self.stock - 1).unwrap_or(first)
        })
    }

    pub(super) fn instructions(&self, field: &Field) -> Option<String> {
        let works = &field.works;
        let target = field.target;
        if self.placing {
            let k = self.selected();
            if self.laying_belt() {
                return Some(self.conveyor.instructions(&self.note));
            }
            if let Some(id) = self.moving {
                return Some(format!(
                    "Move {} #{id}    ·    Keeps contents and work\n{}\nF Rotate    E Move    Esc Cancel",
                    k.name(),
                    self.note
                ));
            }
            if self.copied.is_none() && self.retrofit_target(field).is_some() {
                return Some(format!(
                    "{}    /    Retrofit hearth    ·    {}\n{}\n[  ] Change    E Retrofit    Esc Cancel",
                    k.name(),
                    bill(k.upgrade_cost()),
                    self.note
                ));
            }
            let title = match self.copied {
                Some(setup) => {
                    let mut name = format!("Copy #{}    ·    {}", setup.id, k.name());
                    if let Some(job) = setup.recipe {
                        name.push_str("    /    ");
                        name.push_str(job.name());
                    }
                    name
                }
                None => k.name().to_owned(),
            };
            return Some(format!(
                "{title}    /    {}\n{}\n[  ] Change    F Rotate    E Place    Shift+E Repeat    Esc Cancel",
                bill(k.cost()),
                self.note
            ));
        }
        if let Some(id) = self.source {
            let name = works.factory.stations.get(&id)?.kind.name();
            let commands = if self.connected {
                "I Inspect    Q Remove    Shift+Q Remove and repeat    Esc Cancel"
            } else if self.service.is_none()
                && let Target::Station(to) = target
                && to != id
                && works
                    .factory
                    .route(id, to)
                    .or_else(|| works.factory.route(to, id))
                    == Some(LinkKind::Belt)
            {
                "[  ] Service    I Inspect    B Build menu    Esc Cancel"
            } else {
                "[  ] Service    I Inspect    E Connect    Shift+E Repeat    Esc Cancel"
            };
            return Some(format!("{name} #{id}    →    {}\n{commands}", self.note));
        }
        let Target::Station(id) = target else {
            return None;
        };
        let f = &works.factory;
        let s = f.stations.get(&id)?;
        if s.kind.is_bench() {
            let recipe = self.bench_job(s.kind);
            let (item, count) = recipe.output();
            let need = check_bench(s.kind, recipe)
                .and_then(|()| field.craft_limit(recipe))
                .err()
                .unwrap_or_else(|| "Ready".into());
            let batch = field
                .batch_hint(s)
                .map(|text| format!("     {text}"))
                .unwrap_or_default();
            return Some(format!(
                "{}   /   {count} {}   ·   {need}\nCost   {}     [  ] Recipe     C Craft{batch}\nI or right-click   Open     V Crafting     T Copy     M Move     K Remove",
                s.kind.name(),
                item.name(),
                bill(recipe.inputs())
            ));
        }
        let name = format!(
            "{}   [I] or right-click   [T] Copy   [M] Move",
            s.kind.name()
        );
        let state = f.status(id);
        let mut output = summary(&s.output);
        if !output.is_empty() {
            output = format!("   /   {output}");
        }
        Some(match s.kind {
            Kind::ResearchBench => {
                let study = f.studies()[self.study];
                let selection = if order_ready(f) {
                    f.progress.order_hint().to_owned()
                } else {
                    format!(
                        "{}    /    {}",
                        study.name(),
                        if f.progress.researched(study) {
                            "Studied".into()
                        } else {
                            bill(study.cost())
                        }
                    )
                };
                let action = if f.is_demo() { "Start" } else { "Start / Read" };
                format!(
                    "{name}   ·   {state}\n{selection}\n[I]   Open panel     [  ]   Study     Enter   {action}     K   Remove"
                )
            }
            Kind::BeltPost => format!(
                "Conveyor #{id}   ·   {state}\nB   Extend conveyor     X   Inspect line     K   Remove"
            ),
            Kind::Crate | Kind::IndustrialCrate => {
                let choice = self.cargo(&f.inventory).map_or_else(
                    || "No loose stock".into(),
                    |(i, n)| format!("{} in pack  ·  {n}", i.name()),
                );
                let ports = if s.kind == Kind::IndustrialCrate {
                    "B   Conveyor"
                } else {
                    "Manual storage"
                };
                format!(
                    "{name}   /   {state}{output}\n{choice}\nOpen storage to move stacks     {ports}     K   Remove"
                )
            }
            _ => {
                let job = s
                    .recipe
                    .filter(|r| !state.contains(r.name()))
                    .map(|r| format!("   /   {}", r.name()))
                    .unwrap_or_default();
                let inputs = summary(&s.input);
                let mut line = Vec::new();
                if !inputs.is_empty() {
                    line.push(format!("Loaded    {inputs}"));
                }
                if (s.kind == Kind::Drill || s.recipe.is_some()) && s.seconds() > 0 {
                    let n = s.recipe.map_or(1, |r| r.output().1);
                    line.push(format!(
                        "Rated  {:.0} / min",
                        60.0 * n as f32 / s.seconds() as f32
                    ));
                }
                let load = if line.is_empty() {
                    String::new()
                } else {
                    format!("\n{}", line.join("     ·     "))
                };
                let recipe = if s.kind.recipes().len() > 1 {
                    "[  ] Recipe    "
                } else {
                    ""
                };
                let power = if s.paused { "Resume" } else { "Pause" };
                let line = if s.kind.has_ports() {
                    "X   Line    "
                } else {
                    ""
                };
                format!(
                    "{name}{job}   ·   {state}{output}{load}\n{recipe}P   {power}    {line}K   Remove"
                )
            }
        })
    }

    #[cfg(feature = "dev-mcp")]
    pub(super) fn report(&self, field: &Field) -> serde_json::Value {
        use serde_json::json;
        let works = &field.works;
        let target = field.target;
        let bag = |b: &Inventory| {
            b.iter()
                .map(|(i, n)| (i.name(), n))
                .collect::<std::collections::BTreeMap<_, _>>()
        };
        let f = &works.factory;
        let stations=f.stations.values().map(|s|json!({
            "id":s.id, "kind":s.kind.name(),"pose":works.pose(s.id),"input":bag(&s.input),
            "output":bag(&s.output),"job":s.recipe.map(Recipe::name),"status":f.status(s.id),
            "running":s.running,"progress":s.fraction(),"produced":s.produced,"paused":s.paused,
        })).collect::<Vec<_>>();
        let routes = f
            .links
            .iter()
            .map(|l| {
                let cargo = l
                    .cargo
                    .iter()
                    .map(|c| {
                        json!({
                            "item":c.item.name(),"dispatched":c.dispatched,"arrival":c.arrival
                        })
                    })
                    .collect::<Vec<_>>();
                let mut line = json!({"from":l.from, "to":l.to, "kind":l.kind.name(), "sections":l.sections,
                   "transfers":l.transfers, "cargo":cargo});
                if let Some(ports) = works.service_ports(l.from, l.to, l.kind) {
                    line["ports"] = json!([ports.a.to_array(), ports.b.to_array()]);
                    line["faces"] = json!(ports.faces());
                }
                line
            })
            .collect::<Vec<_>>();
        json!({"target": if let Target::Station(id)=target {Some(id)} else {None},
            "buildMenu":field.build_menu.open,
            "ventWarning":self.vent_warning,
            "building":self.placing.then(|| self.selected().name()),"source":self.source.or(self.conveyor.anchor),
            "beltReverse":self.conveyor.reverse,"beltArch":self.conveyor.arch,
            "moving":self.moving,
            "turns":self.turns,"copy":self.copied.map(|s|s.id),
            "previewJob":self.copied.and_then(|s| s.recipe).map(Recipe::name),
            "instructions":self.instructions(field),"stations":stations,
            "batch":if let Target::Station(id)=target {f.stations.get(&id).and_then(|s|field.batch_hint(s))} else {None},
            "routes":routes,"links":f.links.len()})
    }
}

impl Field {
    pub(super) fn building(&self) -> bool {
        self.build_menu.open
            || self.build.active()
            || self.workshop.placing
            || self.workshop.source.is_some()
    }

    pub fn cancel_tool(&mut self) -> bool {
        self.build_menu.from_bar = false;
        let w = &mut self.workshop;
        let active = self.build.cancel() || w.placing || w.source.is_some();
        w.placing = false;
        w.moving = None;
        w.copied = None;
        w.conveyor = default();
        w.source = None;
        w.service = None;
        w.connected = false;
        w.meter = default();
        w.note.clear();
        w.vent_warning = None;
        if active {
            if self.tool_error {
                self.message.clear();
                self.tool_error = false;
            }
            self.revision += 1;
        }
        active
    }

    fn tell_tool(&mut self, outcome: Result<String, String>) {
        let failed = outcome.is_err();
        self.tell_as(outcome, super::Cue::Place);
        self.tool_error = failed;
    }

    fn note(&mut self, line: String) {
        if self.workshop.note != line {
            if self.tool_error {
                self.message.clear();
                self.tool_error = false;
            }
            self.workshop.note = line;
            self.revision += 1;
        }
    }

    pub(super) fn handle_workshop(
        &mut self,
        keys: &ButtonInput<KeyCode>,
        player: &Player,
        valley: &mut Valley,
        plant: &mut Plant,
        buildings: &crate::building::Buildings,
    ) -> bool {
        use KeyCode::*;
        let area = Area {
            feet: player.motion.feet,
            ground: &|p| buildings.support_height(p, ground(p)),
            blocked: &|b| blocks_spawn(b) || buildings.intersects(b),
        };
        if !self.workshop.placing {
            plant.preview(None);
        }
        if self.workshop.source.is_none() && !self.workshop.laying_belt() {
            plant.preview_link(None);
        }
        if self.workshop.placing {
            let point = if self.workshop.moving()
                && let Target::Station(id) = self.target
            {
                // Rotate in place, and never drop a machine behind another one.
                self.works.pose(id).map(|(position, _)| position)
            } else {
                point(player, buildings).or_else(|| {
                    // The station may be in front of the wall hit by the longer ray.
                    let Target::Station(id) = self.target else {
                        return None;
                    };
                    self.works.pose(id).map(|(position, _)| position)
                })
            };
            self.build_station(keys, point, valley, area, plant);
            if keys.just_pressed(KeyE) && self.update_vents(buildings) {
                self.works.sync(plant);
            }
            let warning = plant
                .candidate()
                .and_then(|p| super::vents::placement(p, buildings));
            if warning.is_some() {
                plant.warn_preview();
            }
            if self.workshop.vent_warning != warning {
                self.workshop.vent_warning = warning;
                self.revision += 1;
            }
            return true;
        }
        if self.workshop.source.is_some() {
            self.route(keys, valley, area, plant);
            return true;
        }
        let Target::Station(id) = self.target else {
            return false;
        };
        if keys.just_pressed(KeyM) {
            match self.works.can_move(area.feet, id) {
                Ok(()) => self.start_placement(id, None),
                Err(reason) => self.tell(Err(reason)),
            }
            return true;
        }
        if keys.just_pressed(KeyT) {
            self.copy_station(id);
            return true;
        }
        if keys.just_pressed(KeyX) {
            let kind = self.works.factory.stations[&id].kind;
            if !kind.has_ports() {
                self.tell(Err(format!(
                    "{} is manual   ·   No connection ports",
                    kind.name()
                )));
                return true;
            }
            self.workshop.source = Some(id);
            self.note("Aim at a destination".into());
            return true;
        }
        if keys.just_pressed(KeyK) {
            let result = self.works.dismantle(valley, area.feet, id);
            if result.is_ok() {
                self.target = Target::Air;
            }
            self.tell(result.map(|_| "Dismantled    ·    Materials returned".into()));
        } else if keys.any_just_pressed([
            KeyC,
            super::BATCH_KEY,
            Enter,
            KeyU,
            KeyP,
            BracketLeft,
            BracketRight,
        ]) {
            let result = if self.works.reachable(area.feet, id) {
                self.operate(id, keys)
            } else {
                Err("Move closer to the station".into())
            };
            self.tell(result);
        } else {
            return true;
        }
        self.works.sync(plant);
        true
    }

    fn copy_station(&mut self, id: Id) {
        let station = &self.works.factory.stations[&id];
        let kind = station.kind;
        let recipe = station.recipe;
        if let Some(job) = recipe
            && let Err(reason) = self.works.factory.check_recipe(kind, job)
        {
            self.tell(Err(reason));
            return;
        }
        self.start_placement(id, Some(CopiedSetup { id, recipe }));
    }

    // Supplying a snapshot starts a paid copy. Otherwise move the original.
    fn start_placement(&mut self, id: Id, copy: Option<CopiedSetup>) {
        let kind = self.works.factory.stations[&id].kind;
        let w = &mut self.workshop;
        w.choose(kind);
        w.turns = self.works.turns[&id];
        w.copied = copy;
        w.moving = copy.is_none().then_some(id);
        w.note.clear();
        self.message.clear();
        self.revision += 1;
    }

    fn build_station(
        &mut self,
        keys: &ButtonInput<KeyCode>,
        point: impl Into<Option<Vec3>>,
        valley: &mut Valley,
        area: Area,
        plant: &mut Plant,
    ) {
        use KeyCode::*;
        let w = &mut self.workshop;
        let point = point.into();
        if !w.moving() {
            let previous_kind = w.kind;
            if let Some(i) = super::pack::number(keys) {
                w.kind = i;
            } else if keys.any_just_pressed([BracketLeft, BracketRight]) {
                loop {
                    w.kind = cycle(w.kind, Kind::ALL.len(), keys.just_pressed(BracketLeft));
                    if self.works.factory.allows_station(w.selected()) {
                        break;
                    }
                }
            }
            if previous_kind != w.kind {
                w.copied = None;
                w.conveyor = default();
                plant.preview_link(None);
                self.revision += 1;
            }
        }
        if w.laying_belt() {
            self.lay_conveyor(keys, point, valley, area, plant);
            return;
        }
        if keys.just_pressed(KeyF) {
            w.turns = (w.turns + 1) % 4;
        }
        // The spire itself selects the central bay, even at eye level.
        // Aiming beside it keeps the ground snap anywhere on the ore bed.
        let point = if w.selected() == Kind::Drill
            && let Target::Resource(id) = self.target
            && let Some(n) = valley.node(id).filter(|n| n.requires_drill())
        {
            Some(n.position)
        } else {
            point
        };
        let Some(point) = point else {
            plant.preview(None);
            self.note(format!("Aim at ground or a deck within {BUILD_REACH} m"));
            return;
        };
        if let Some(id) = w.moving {
            let turns = w.turns;
            let kind = w.selected();
            let (ghost, check) = self.works.preview_move(valley, area, id, point, turns);
            plant.preview(ghost);
            let hint = check.err().unwrap_or_else(|| "Ready to move".into());
            self.note(format!("{}    ·    {hint}", FACING[turns as usize]));
            if keys.just_pressed(KeyE) {
                let result = self.works.relocate(valley, area, id, point, turns);
                if result.is_ok() {
                    self.cancel_tool();
                    plant.preview(None);
                    self.works.sync(plant);
                }
                self.tell_tool(result.map(|()| format!("{} #{id} moved", kind.name())));
            }
            return;
        }
        let kind = w.selected();
        let turns = w.turns;
        let copied = w.copied;
        let upgrade = self.workshop.retrofit_target(self);
        // Copying must never replace a running hearth or detach its lines.
        if copied.is_some() && upgrade.is_some() {
            plant.preview(None);
            self.note("Aim at a free site to place a copy".into());
            return;
        }
        let (cost, check) =
            if let Some(id) = upgrade {
                let cost = kind.upgrade_cost();
                let check = self
                    .works
                    .check_upgrade(valley, area, id, kind)
                    .and_then(|()| self.check_payment(cost));
                // Mark the existing hearth red on refusal, without drawing a
                // second machine through it.
                plant.preview(self.works.pose(id).filter(|_| check.is_err()).map(
                    |(base, turns)| crate::plant::Preview {
                        kind: Kind::Hearth,
                        base,
                        turns,
                        valid: false,
                    },
                ));
                (cost, check)
            } else {
                let cost = kind.cost();
                let (mut ghost, check) = self.works.preview(valley, area, kind, point, turns);
                let check = check.and_then(|()| self.check_payment(cost));
                ghost.valid = check.is_ok();
                plant.preview(Some(ghost));
                (cost, check)
            };
        let hint = match &check {
            Err(reason) => reason.as_str(),
            Ok(()) if upgrade.is_some() => "Ready to retrofit",
            Ok(()) => "Ready to place",
        };
        self.note(if upgrade.is_some() {
            hint.to_owned()
        } else {
            format!("{}    ·    {hint}", FACING[turns as usize])
        });
        if !keys.just_pressed(KeyE) {
            return;
        }
        if let Err(reason) = check {
            self.tell_tool(Err(reason));
            return;
        }
        let result = if let Some(id) = upgrade {
            self.works.upgrade(valley, area, id, kind).map(|()| id)
        } else {
            self.works.place(valley, area, kind, point, turns)
        };
        if let Ok(id) = result {
            self.paid(cost, 1);
            if let Some(job) = copied.and_then(|s| s.recipe) {
                // A new station has no partial job. Research never decreases
                // during placement and loading a save discards the tool.
                self.works
                    .factory
                    .select(id, job)
                    .expect("checked recipe on a fresh station");
            }
            plant.preview(None);
            if upgrade.is_some() || !keys.any_pressed([ShiftLeft, ShiftRight]) {
                self.cancel_tool();
            }
            self.works.sync(plant);
        }
        self.tell_tool(result.map(|_| format!("{} installed", kind.name())));
    }

    fn operate(&mut self, id: Id, keys: &ButtonInput<KeyCode>) -> Result<String, String> {
        use KeyCode::*;
        if keys.just_pressed(super::BATCH_KEY) {
            return self.load_batch(id);
        }
        let f = &mut self.works.factory;
        let w = &mut self.workshop;
        let s = &f.stations[&id];
        let prev = keys.just_pressed(BracketLeft);
        let change = prev || keys.just_pressed(BracketRight);
        match s.kind {
            kind if kind.is_bench() && change => {
                let recipes = kind.recipes();
                let current = w.bench_job(kind);
                let mut i = recipes.iter().position(|&r| r == current).unwrap_or(0);
                for _ in recipes {
                    i = cycle(i, recipes.len(), prev);
                    if f.allows_recipe(recipes[i]) {
                        w.bench.insert(kind, recipes[i]);
                        break;
                    }
                }
                return Ok(String::new());
            }
            kind if kind.is_bench() && keys.just_pressed(KeyC) => {
                let job = w.bench_job(kind);
                check_bench(kind, job)?;
                return self.craft(job, false);
            }
            Kind::ResearchBench if keys.just_pressed(Enter) => {
                if f.progress.order_active {
                    f.read_trace(id)?;
                    return Ok("Trace recorded   ·   First Shift complete".into());
                }
                if order_ready(f) {
                    f.start_order(id)?;
                    return Ok("Order accepted   ·   Six coils".into());
                }
                f.study(id, f.studies()[w.study])?;
            }
            Kind::ResearchBench if change => {
                w.study = cycle(w.study, f.studies().len(), prev);
                return Ok(String::new());
            }
            Kind::Crate | Kind::IndustrialCrate if change => {
                let count = storable(&f.inventory).count().max(1);
                w.stock = cycle(w.stock, count, prev);
                return Ok(String::new());
            }
            Kind::Crate | Kind::IndustrialCrate if keys.just_pressed(KeyC) => {
                use solfall_console::inventory::{Command, Quantity};
                let (item, n) = w
                    .cargo(&f.inventory)
                    .ok_or("Choose an item from your pack")?;
                let command = Command::Insert {
                    port: s.into(),
                    item,
                    quantity: Quantity::Stack(64),
                };
                self.pack.inventory_action(f, command)?;
                let count = n - f.inventory.get(item);
                w.stock = 0;
                return Ok(format!("Stored {count} {}", item.name()));
            }
            _ if change => {
                let list = s.kind.recipes();
                let Some(i) = list.iter().position(|&r| Some(r) == s.recipe) else {
                    return Err("No selectable recipes".into());
                };
                let next = list[cycle(i, list.len(), prev)];
                let current = s.recipe;
                return self.pack.select_recipe(f, id, current, next);
            }
            _ if keys.just_pressed(KeyC) => {
                self.pack.feed_machine(f, id)?;
            }
            _ if keys.just_pressed(KeyU) => {
                f.unload(id)?;
                return Ok("Inputs returned".into());
            }
            _ if keys.just_pressed(KeyP) => f.set_paused(id, !s.paused)?,
            _ => return Ok(String::new()),
        }
        // The live prompt owns progress and pauses. A frozen toast would contradict it.
        Ok(String::new())
    }
}

#[cfg(test)]
mod feedback_tests {
    use super::*;
    #[test]
    fn cancel_clears_a_tool_error_but_keeps_later_save_feedback() {
        let mut f = Field::default();
        f.workshop.placing = true;
        f.tell_tool(Err("Tile occupied".into()));
        assert!(f.cancel_tool());
        assert!(f.message.is_empty());
        f.workshop.placing = true;
        f.tell_tool(Err("Too close".into()));
        f.tell(Ok("Saved".into()));
        assert!(f.cancel_tool());
        assert_eq!(f.message, "Saved");
    }
}
