//! Building controls run against the same crosshair and inventory as gathering.
//! The preview is a live quote. A click never reuses a quote from a prior frame.
use super::{Field, REACH, Target, ray};
use crate::{
    Player,
    building::{Finish, Hit, Id, Plan, Shape, Sign, hits_player, overlaps},
    install::{BUILD_REACH, Installations},
    motion::Block,
    site::{self, Ghost, Site, SiteError},
    valley::{self, Valley},
};
use bevy::prelude::*;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Prompt {
    #[default]
    Aim,
    Ready,
    CoversVent(solfall_sim::StationKind, solfall_sim::Id),
    Refused(SiteError),
    Door(bool),
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Construction {
    enabled: bool,
    choice: usize,
    metal: bool,
    turn: u8,
    lift: i32,
    plaque: u8,
    prompt: Prompt,
    under_cursor: Option<Shape>,
}

impl Construction {
    pub(super) fn choose(&mut self, shape: Shape, finish: Finish) {
        self.choice = Shape::ALL.iter().position(|&s| s == shape).unwrap();
        self.metal = finish == Finish::Metal;
        self.plaque = 0;
        self.enabled = true;
    }

    pub(crate) fn active(&self) -> bool {
        self.enabled
    }

    pub(crate) fn cancel(&mut self) -> bool {
        self.prompt = Prompt::Aim;
        self.under_cursor = None;
        std::mem::take(&mut self.enabled)
    }

    fn select(&mut self, keys: &ButtonInput<KeyCode>) {
        use KeyCode::*;
        let digits = [
            Digit1, Digit2, Digit3, Digit4, Digit5, Digit6, Digit7, Digit8, Digit9, Digit0, Minus,
            Equal,
        ];
        if let Some(i) = digits.iter().position(|&k| keys.just_pressed(k)) {
            self.choice = i;
        } else if keys.just_pressed(BracketRight) {
            self.choice = (self.choice + 1) % Shape::ALL.len();
        } else if keys.just_pressed(BracketLeft) {
            self.choice = (self.choice + Shape::ALL.len() - 1) % Shape::ALL.len();
        }
        if keys.just_pressed(KeyF) {
            self.turn = (self.turn + 1) % 4;
        }
        if keys.just_pressed(KeyT) {
            self.metal = !self.metal;
        }
        if Shape::ALL[self.choice] == Shape::Foundation {
            if keys.just_pressed(PageUp) {
                self.lift = (self.lift + 1).min(8);
            }
            if keys.just_pressed(PageDown) {
                self.lift = (self.lift - 1).max(0);
            }
        }
        if Shape::ALL[self.choice] == Shape::Sign && keys.just_pressed(KeyV) {
            self.plaque = (self.plaque + 1) % 5;
        }
    }

    fn template(&self) -> Plan {
        let finish = if self.metal {
            Finish::Metal
        } else {
            Finish::Timber
        };
        let mut plan = Plan::new(Shape::ALL[self.choice], finish, 0, 0, 0, self.turn);
        if plan.shape == Shape::Sign {
            plan.sign = match self.plaque {
                1 => Some(Sign::Label("FOUNDRY".into())),
                2 => Some(Sign::Label("POWER HOUSE".into())),
                3 => Some(Sign::FirstPlate(1)),
                4 => Some(Sign::ExitStamp(today())),
                _ => None,
            };
        }
        plan
    }

    pub(crate) fn instructions(&self) -> Option<String> {
        if !self.enabled {
            return match self.prompt {
                Prompt::Door(true) => Some("C    Close door".into()),
                Prompt::Door(false) => Some("C    Open door".into()),
                _ => None,
            };
        }
        let p = self.template();
        let title = match &p.sign {
            Some(Sign::Label(s)) => s.as_str(),
            Some(Sign::FirstPlate(_)) => "First plate 0001",
            Some(Sign::ExitStamp(_)) => "First Shift stamp",
            None => p.shape.name(),
        };
        let extra = match p.shape {
            Shape::Sign => "    V  Wording",
            Shape::Foundation => "    PgUp / PgDn  Height",
            _ => "",
        };
        let action = match self.prompt {
            Prompt::Aim => format!("Aim at ground or a bay within {BUILD_REACH} m"),
            Prompt::Refused(error) => error.to_string(),
            Prompt::CoversVent(kind, id) => {
                format!(
                    "Blocks {} #{id} vent   ·   E Place   ·   {}",
                    kind.name(),
                    materials(&p)
                )
            }
            _ => format!("E  Place   ·   {}", materials(&p)),
        };
        let remove = self.under_cursor.map_or("Remove", Shape::name);
        Some(format!(
            "{}   ·   {title}{extra}\n{action}\n[ ]  Piece    F  Rotate    T  Finish    Q  {remove}    H  Exit",
            p.finish.name()
        ))
    }
}

fn materials(p: &Plan) -> String {
    site::bill(p)
        .map(|(item, n)| format!("{n} {}", item.name()))
        .collect::<Vec<_>>()
        .join("  +  ")
}

// Engrave the UTC installation date once on the piece. It survives reloads.
fn today() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let mut days = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
        / 86_400;
    let mut year = 1970_u32;
    let leap = |y: u32| y.is_multiple_of(4) && (!y.is_multiple_of(100) || y.is_multiple_of(400));
    while days >= 365 + u64::from(leap(year)) {
        days -= 365 + u64::from(leap(year));
        year += 1;
    }
    let mut month = 1;
    for span in [
        31,
        28 + u64::from(leap(year)),
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ] {
        if days < span {
            break;
        }
        days -= span;
        month += 1;
    }
    format!("{year:04}-{month:02}-{:02}", days + 1)
}

/// The terrain renderer uses valley::height's triangular surface. Bracket the
/// first crossing, then refine it to keep snaps steady near a bay boundary.
pub(super) fn terrain(eye: Vec3, dir: Vec3, reach: f32) -> Option<f32> {
    let above = |t: f32| {
        let p = eye + dir * t;
        p.y > valley::height(p.x, p.z)
    };
    let mut lo = 0.;
    while lo < reach {
        let mut hi = (lo + 0.20_f32).min(reach);
        if !above(hi) {
            for _ in 0..8 {
                let mid = (lo + hi) * 0.5;
                if above(mid) {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            return Some(hi);
        }
        lo = hi;
    }
    None
}

#[derive(Clone, Copy)]
struct Aim {
    point: Vec3,
    hit: Option<Hit>,
}

fn aim(eye: Vec3, dir: Vec3, field: &Field, valley: &Valley, site: &Site) -> Option<Aim> {
    let hit = site.buildings().raycast(eye, dir, BUILD_REACH);
    let reach = hit.map_or(BUILD_REACH, |h| h.distance);
    let ground = terrain(eye, dir, reach);
    let distance = ground.unwrap_or(reach);
    // Never demolish a surface hidden by a tree, a station or a bank.
    if field.works.pick(eye, dir, distance).is_some() || valley.pick(eye, dir, distance).is_some() {
        return None;
    }
    if let Some(hit) = hit
        && hit.distance <= distance + 0.002
    {
        return Some(Aim {
            point: hit.point,
            hit: Some(hit),
        });
    }
    ground.map(|distance| Aim {
        point: eye + dir * distance,
        hit: None,
    })
}

fn remove(
    field: &mut Field,
    site: &mut Site,
    hit: Option<Hit>,
    feet: Vec3,
) -> Result<String, String> {
    let id = hit.ok_or("Aim directly at a building piece")?.id;
    let contact = site.deck_contact(id);
    if contact.is_some_and(|b| hits_player(b, feet))
        && feet.y > valley::height(feet.x, feet.z) + 0.02
    {
        return Err("Step off the raised deck first".into());
    }
    let blocked = contact.is_some_and(|b| field.works.blocked(b));
    let paid = site
        .remove(&mut field.works.factory, id, |_| blocked)
        .map_err(|e| e.to_string())?;
    Ok(format!("Recovered    {}", materials(&paid)))
}

/// A drill hides the outcrop while it runs. Dismantling the drill must
/// leave enough space for the exposed remainder of the seam.
pub(crate) fn reserved_seam(works: &Installations, valley: &Valley, b: Block) -> bool {
    works.deposits.values().any(|&id| {
        valley
            .node(id)
            .is_some_and(|n| valley.remaining(id) > 0 && overlaps(n.block(), b))
    })
}

impl Field {
    pub(super) fn locked_supply(&self, plan: &Plan) -> Option<solfall_sim::Item> {
        site::bill(plan).find_map(|line| self.locked_ingredient(&[line], 1))
    }
}

fn quote(
    field: &Field,
    site: &Site,
    valley: &Valley,
    target: Aim,
    eye: Vec3,
    feet: Vec3,
) -> site::SitePreview {
    let mut p = site.snap(
        &field.build.template(),
        target.point,
        target.hit,
        valley::height,
    );
    if p.shape == Shape::Foundation {
        p.y += field.build.lift;
    }
    let center = p.center();
    let mut resources = Vec::new();
    valley.blocks(center, 2., &mut resources);
    let mut preview = site.preview(&field.works.factory, p, valley::height, feet, |b| {
        field.works.blocked(b)
            || reserved_seam(&field.works, valley, b)
            || resources.iter().any(|&r| overlaps(r, b))
    });
    let bounds = preview.piece.footprint();
    if eye.distance_squared(eye.clamp(bounds.min, bounds.max)) > BUILD_REACH * BUILD_REACH {
        preview.result = Err(SiteError::OutOfReach);
    }
    preview.piece.blocks(|b| {
        if hits_player(b, valley::SPAWN) {
            preview.result = Err(SiteError::SpawnBlocked);
        }
    });
    if preview.result.is_ok()
        && let Some(item) = field.locked_supply(&preview.piece.plan)
    {
        preview.result = Err(SiteError::Locked(item));
    }
    preview
}

fn door(field: &mut Field, site: &mut Site, id: Id, feet: Vec3) -> Result<String, String> {
    let open = site
        .toggle_door(id, feet, |b| {
            field.works.blocked(b) || hits_player(b, valley::SPAWN)
        })
        .map_err(|e| e.to_string())?;
    field.build.prompt = Prompt::Door(open);
    Ok(if open { "Door open" } else { "Door closed" }.into())
}

/// A mode toggle consumes the initiating press. Other controls remain with
/// the workshop whenever the construction tool is stowed.
pub(super) fn operate(
    keys: &ButtonInput<KeyCode>,
    player: &Player,
    field: &mut Field,
    valley: &Valley,
    site: &mut Site,
    ghost: &mut Ghost,
) -> bool {
    let before = field.build;
    let generation = site.generation();
    let handled = update(keys, player, field, valley, site, ghost);
    if generation != site.generation() {
        field.update_vents(site.buildings());
    }
    if field.build != before {
        field.revision += 1;
    }
    handled
}

fn update(
    keys: &ButtonInput<KeyCode>,
    player: &Player,
    field: &mut Field,
    valley: &Valley,
    site: &mut Site,
    ghost: &mut Ghost,
) -> bool {
    use KeyCode::*;
    if keys.just_pressed(KeyB) {
        field.build.cancel();
        ghost.clear();
        return false;
    }
    if keys.just_pressed(KeyH) {
        field.build_menu.from_bar = false;
        if field.build.cancel() {
            ghost.clear();
            return true;
        }
        field.build.enabled = true;
    }
    let (eye, dir) = ray(player);
    let feet = player.motion.feet;
    if !field.build.active() {
        ghost.clear();
        field.build.prompt = Prompt::Aim;
        if field.workshop.construction_aim() || site.buildings().iter().len() == 0 {
            return false;
        }
        let solid = site.buildings().raycast(eye, dir, REACH);
        let limit = solid.map_or(REACH, |h| h.distance);
        let mut door_id = solid.and_then(|h| {
            site.buildings()
                .get(h.id)
                .filter(|p| p.plan.shape == Shape::Doorway)
                .map(|_| h.id)
        });
        if door_id.is_none() && field.target == Target::Air {
            door_id = site.buildings().open_portal(eye, dir, limit);
        }
        if let Some(id) = door_id
            && field.works.pick(eye, dir, limit).is_none()
            && valley.pick(eye, dir, limit).is_none()
            && terrain(eye, dir, limit).is_none()
        {
            field.build.prompt = Prompt::Door(site.buildings().get(id).is_some_and(|p| p.open));
            if keys.just_pressed(KeyC) {
                let outcome = door(field, site, id, feet);
                field.tell(outcome);
                return true;
            }
        }
        return false;
    }
    field.build.select(keys);
    let target = aim(eye, dir, field, valley, site);
    let hit = target.and_then(|t| t.hit);
    field.build.under_cursor = hit
        .and_then(|h| site.buildings().get(h.id))
        .map(|p| p.plan.shape);
    if keys.just_pressed(KeyQ) {
        let outcome = remove(field, site, hit, feet);
        field.tell(outcome);
        ghost.clear();
        return true;
    }
    let Some(target) = target else {
        ghost.clear();
        field.build.prompt = Prompt::Aim;
        return true;
    };
    let preview = quote(field, site, valley, target, eye, feet);
    field.build.prompt = match preview.result {
        Ok(()) => match super::vents::warning(&field.works, &preview.piece) {
            Some((kind, id)) => Prompt::CoversVent(kind, id),
            None => Prompt::Ready,
        },
        Err(e) => Prompt::Refused(e),
    };
    ghost.show(
        &preview,
        matches!(field.build.prompt, Prompt::CoversVent(..)),
    );
    if keys.just_pressed(KeyE) {
        // The quote above checked all installations and routes under this
        // same exclusive Field borrow. Only inventory changes during payment.
        let plan = preview.piece.plan;
        let name = plan.shape.name();
        let bill = site::bill(&plan);
        let outcome = preview
            .result
            .and_then(|_| {
                site.place(&mut field.works.factory, plan, valley::height, feet, |_| {
                    false
                })
            })
            .map(|_| {
                for line in bill {
                    field.paid(&[line], 1);
                }
                format!("Placed    {name}")
            })
            .map_err(|e| e.to_string());
        field.tell_as(outcome, super::Cue::Place);
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        install::Area,
        motion::{EYE_HEIGHT, Motion},
        valley::ResourceKind,
    };
    use KeyCode::*;
    use solfall_sim::{Item, StationKind};

    struct Rig {
        player: Player,
        field: Field,
        valley: Valley,
        site: Site,
        ghost: Ghost,
    }

    impl Rig {
        fn new() -> Self {
            // A clear, level part of the actual mill terrace.
            let feet = Vec3::new(-24., 0., 2.);
            let player = Player {
                motion: Motion::new(feet),
                prior: feet,
                pitch: -(EYE_HEIGHT / 4.).atan(),
                yaw: 0.,
                ..Player::in_valley()
            };
            let mut field = Field::default();
            for item in [Item::Stone, Item::Plank, Item::Wood, Item::SteelPlate] {
                field.works.factory.inventory.add(item, 10);
            }
            Self {
                player,
                field,
                valley: Valley::new(0),
                site: Site::default(),
                ghost: Ghost::default(),
            }
        }

        fn press(&mut self, buttons: &[KeyCode]) -> bool {
            let mut keys = ButtonInput::default();
            for &button in buttons {
                keys.press(button);
            }
            operate(
                &keys,
                &self.player,
                &mut self.field,
                &self.valley,
                &mut self.site,
                &mut self.ghost,
            )
        }
    }

    #[test]
    fn a_locked_second_material_blocks_the_whole_purchase() {
        let mut r = Rig::new();
        let inventory = r.field.works.factory.inventory.clone();
        let layout = &mut r.field.pack.layout;
        layout.reconcile(&inventory);
        layout.toggle_lock(layout.find(Item::Stone).unwrap());
        let before = layout.clone();
        let generation = r.site.generation();
        assert!(r.press(&[KeyH]));
        assert_eq!(
            r.field.build.prompt,
            Prompt::Refused(SiteError::Locked(Item::Stone))
        );
        assert!(r.press(&[KeyE]));
        assert_eq!(r.field.message, Field::unlock_hint(Item::Stone));
        assert_eq!(r.site.generation(), generation);
        assert_eq!(r.site.buildings().iter().len(), 0);
        assert_eq!(r.field.works.factory.inventory, inventory);
        assert_eq!(r.field.pack.layout, before);
    }

    #[test]
    fn placing_a_foundation_charges_unlocked_hotbar_planks_before_reserved_stock() {
        use crate::shift::pack::layout::{BAR, PAGE_SIZE};
        let mut r = Rig::new();
        let inventory = &mut r.field.works.factory.inventory;
        inventory.add(Item::Plank, 56);
        let layout = &mut r.field.pack.layout;
        layout.reconcile(inventory);
        let reserved = layout.find(Item::Plank).unwrap();
        assert_eq!(layout.count(reserved), 64);
        layout.toggle_lock(reserved);
        let spare = (0..PAGE_SIZE)
            .find(|&i| layout.stock(i) == Some(Item::Plank) && layout.count(i) == 2)
            .unwrap();
        assert!(layout.move_slot(spare, BAR));
        assert!(r.press(&[KeyH]));
        assert_eq!(r.field.build.prompt, Prompt::Ready);
        assert_eq!(r.field.pack.layout.count(BAR), 2);
        assert!(r.press(&[KeyE]));
        assert_eq!(r.site.buildings().iter().len(), 1);
        let inventory = &r.field.works.factory.inventory;
        assert_eq!(inventory.get(Item::Plank), 64);
        assert_eq!(inventory.get(Item::Stone), 8);
        let layout = &mut r.field.pack.layout;
        layout.reconcile(inventory);
        assert_eq!(layout.stock(BAR), None);
        assert!(layout.locked(reserved));
        assert_eq!(layout.count(reserved), 64);
    }

    #[test]
    fn a_foundation_can_be_placed_and_recovered_beyond_interaction_distance() {
        let mut r = Rig::new();
        let stock = r.field.works.factory.inventory.clone();
        r.player.pitch = -(EYE_HEIGHT / 10.).atan();
        assert!(r.press(&[KeyH]));
        assert!(r.press(&[KeyE]));
        let floor = r.site.buildings().get(1).unwrap();
        let distance = floor.plan.center().distance(r.player.motion.feet);
        assert!(distance > REACH && distance < BUILD_REACH);
        assert!(r.press(&[KeyQ]));
        assert_eq!(r.site.buildings().iter().len(), 0);
        assert_eq!(r.field.works.factory.inventory, stock);
    }

    #[test]
    fn keyboard_build_open_close_and_dismantle_pay_exactly_once() {
        let mut r = Rig::new();
        let original = r.field.works.factory.inventory.clone();
        assert!(r.press(&[KeyH]));
        assert!(r.field.build.instructions().unwrap().contains("Foundation"));
        assert!(r.press(&[KeyE]));
        assert!(r.field.build.active());
        let first = r.site.buildings().get(1).unwrap();
        assert_eq!((first.plan.x, first.plan.z), (-12, -1));
        r.press(&[KeyE]);
        assert_eq!(r.site.buildings().iter().len(), 1);
        assert_eq!(r.field.works.factory.inventory.get(Item::Plank), 8);
        r.press(&[Digit5, KeyE]);
        assert_eq!(
            r.site.buildings().get(2).unwrap().plan.shape,
            Shape::Doorway
        );
        r.press(&[KeyH]);
        assert!(!r.field.build.active());
        r.player.pitch = 0.;
        assert!(r.press(&[KeyC]));
        assert!(r.site.buildings().get(2).unwrap().open);
        assert!(r.press(&[KeyC]));
        assert!(!r.site.buildings().get(2).unwrap().open);
        r.press(&[KeyH]);
        r.press(&[KeyQ]);
        r.player.pitch = -(EYE_HEIGHT / 4.).atan();
        r.press(&[KeyQ]);
        assert_eq!(r.site.buildings().iter().len(), 0);
        assert_eq!(r.field.works.factory.inventory, original);
    }

    #[test]
    fn exiting_a_structure_shortcut_restores_normal_digit_selection() {
        use crate::shift::build_menu::Blueprint;
        let mut r = Rig::new();
        r.field
            .pack
            .layout
            .bind(2, Some(Blueprint::Structure(Shape::Wall, Finish::Metal)))
            .unwrap();
        let mut input = ButtonInput::default();
        input.press(Digit3);
        assert!(r.field.build_shortcut(&input, 0.));
        assert_eq!(r.field.build.template().shape, Shape::Wall);
        assert!(r.press(&[KeyH]));
        assert!(!r.field.build.active());
        r.field.workshop.choose(StationKind::Workbench);
        assert!(!r.field.build_shortcut(&input, 0.));
    }

    #[test]
    fn cycling_orientation_finish_height_and_modal_exit_are_deliberate() {
        let mut r = Rig::new();
        r.press(&[KeyH, BracketLeft]);
        assert_eq!(r.field.build.template().shape, Shape::Sign);
        r.press(&[KeyV]);
        assert!(r.field.build.instructions().unwrap().contains("FOUNDRY"));
        r.press(&[BracketRight, KeyF, KeyT, PageUp]);
        r.press(&[KeyE]);
        let p = &r.site.buildings().get(1).unwrap().plan;
        assert_eq!((p.turn, p.y, p.finish), (1, 1, Finish::Metal));
        assert!(!r.press(&[KeyB]));
        assert!(!r.field.build.active());
        r.press(&[KeyH]);
        assert!(r.field.build.cancel());
        assert!(!r.field.build.cancel());
    }

    #[test]
    fn stations_block_the_ray_and_reset_clearance_blocks_the_quote() {
        let mut r = Rig::new();
        let area = Area {
            feet: r.player.motion.feet,
            ground: &|p| valley::height(p.x, p.z),
            blocked: &|_| false,
        };
        r.field
            .works
            .place(
                &mut r.valley,
                area,
                StationKind::Workbench,
                Vec3::new(-24., 0., -2.),
                0,
            )
            .unwrap();
        let before = r.field.works.factory.inventory.clone();
        r.press(&[KeyH, KeyE]);
        assert_eq!(r.site.buildings().iter().len(), 0);
        assert_eq!(r.field.works.factory.inventory, before);
        r.player.motion.feet = Vec3::Z * 2.;
        r.player.prior = r.player.motion.feet;
        r.player.pitch = -(EYE_HEIGHT / 2.).atan();
        r.press(&[PageUp, KeyE]);
        assert_eq!(
            r.field.build.prompt,
            Prompt::Refused(SiteError::SpawnBlocked)
        );
        assert_eq!(r.site.buildings().iter().len(), 0);
        assert_eq!(r.field.works.factory.inventory, before);
    }

    #[test]
    fn hidden_drill_seam_stays_reserved_until_exhausted() {
        let mut r = Rig::new();
        let n = *r.valley.nearest(ResourceKind::Tin, Vec3::ZERO).unwrap();
        r.field.works.deposits.insert(1, n.id);
        assert!(r.valley.set_drilled(n.id, true));
        let edge = Block::new(n.position + Vec3::X * 0.8, Vec3::splat(0.2));
        assert!(reserved_seam(&r.field.works, &r.valley, edge));
        r.valley.harvest(n.id, n.capacity, 0);
        assert!(!reserved_seam(&r.field.works, &r.valley, edge));
    }
}
