//! Exhaust obstruction is derived from the built workshop on edits and load.
//! The simulation already suspends blocked machines without spending inputs.
use super::{Field, Installations};
use crate::{
    building::{Buildings, Piece},
    motion::Block,
    plant,
};
use solfall_sim::{Id, StationKind as Kind};

fn outlet(works: &Installations, id: Id, kind: Kind) -> Option<Block> {
    let (base, turns) = works.pose(id)?;
    plant::exhaust(kind, base, turns)
}

pub(super) fn warning(works: &Installations, piece: &Piece) -> Option<(Kind, Id)> {
    works.factory.stations.values().find_map(|s| {
        // Construction pieces and the reach of a single outlet fit within
        // adjacent bays. Skip distant machines before looking up their pose.
        if s.blocked_vent
            || s.tile.x.abs_diff(piece.plan.x) > 1
            || s.tile.z.abs_diff(piece.plan.z) > 1
        {
            return None;
        }
        let b = outlet(works, s.id, s.kind)?;
        piece.intersects(b).then_some((s.kind, s.id))
    })
}

/// Recompute even on old saves, whose flag did not reflect building geometry.
pub(super) fn refresh(works: &mut Installations, buildings: &Buildings) -> Option<(Id, bool)> {
    let mut changed = Vec::new();
    for s in works.factory.stations.values() {
        let Some(b) = outlet(works, s.id, s.kind) else {
            continue;
        };
        let blocked = buildings.intersects(b);
        if s.blocked_vent != blocked {
            changed.push((s.id, blocked));
        }
    }
    for &(id, blocked) in &changed {
        let s = works.factory.stations.get_mut(&id).unwrap();
        s.blocked_vent = blocked;
        if blocked {
            s.running = false;
        }
    }
    changed.into_iter().next()
}

pub(super) fn fix(kind: Kind) -> &'static str {
    if kind == Kind::Crusher {
        "Clear the rear exhaust"
    } else {
        "Leave 1 m above the chimney"
    }
}

pub(super) fn placement(p: plant::Preview, buildings: &Buildings) -> Option<&'static str> {
    if !p.valid || !buildings.intersects(plant::exhaust(p.kind, p.base, p.turns)?) {
        return None;
    }
    Some(if p.kind == Kind::Crusher {
        "Rear exhaust blocked here   ·   F to rotate"
    } else {
        "Chimney blocked here   ·   Leave 1 m above it"
    })
}

impl Field {
    pub(super) fn update_vents(&mut self, buildings: &Buildings) -> bool {
        if let Some((id, blocked)) = refresh(&mut self.works, buildings) {
            let kind = self.works.factory.stations[&id].kind;
            let note = if blocked { fix(kind) } else { "Vent clear" };
            self.tell(Ok(format!("{} #{id}   ·   {note}", kind.name())));
            return true;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::building::{Finish, Plan, Shape};
    use bevy::prelude::Vec3;
    use solfall_sim::{HZ, Item, LinkKind, StationState, Tile};

    fn piece(b: &mut Buildings, shape: Shape, x: i32, y: i32, turn: u8) -> u32 {
        let p = Plan::new(shape, Finish::Timber, x, y, 0, turn);
        b.place(p, |_, _| 0., Vec3::Z * 5., |_| false).unwrap()
    }

    fn rig(kind: Kind) -> (Installations, Id) {
        let mut w = Installations::default();
        for &item in Item::ALL {
            w.factory.inventory.add(item, 64);
        }
        w.factory
            .place(Kind::Workbench, Tile::new(-2, 0, 0))
            .unwrap();
        let id = w.factory.place(kind, Tile::default()).unwrap();
        w.turns.insert(id, 0);
        w.levels.insert(id, 0.);
        (w, id)
    }

    #[test]
    fn crusher_exhaust_follows_the_back_of_the_machine_and_preserves_pause() {
        for turns in 0..4 {
            let (mut w, id) = rig(Kind::Crusher);
            w.turns.insert(id, turns);
            w.factory.set_paused(id, true).unwrap();
            let mut b = Buildings::default();
            piece(&mut b, Shape::Foundation, 0, 0, 0);
            let front = piece(&mut b, Shape::Railing, 0, 0, turns);
            assert_eq!(warning(&w, b.get(front).unwrap()), None);
            assert_eq!(refresh(&mut w, &b), None);
            let back = piece(&mut b, Shape::Railing, 0, 0, (turns + 2) % 4);
            let ghost = plant::Preview {
                kind: Kind::Crusher,
                base: Vec3::ZERO,
                turns,
                valid: true,
            };
            assert!(placement(ghost, &b).unwrap().contains("F to rotate"));
            assert_eq!(
                placement(
                    plant::Preview {
                        turns: (turns + 1) % 4,
                        ..ghost
                    },
                    &b
                ),
                None
            );
            assert_eq!(
                placement(
                    plant::Preview {
                        valid: false,
                        ..ghost
                    },
                    &b
                ),
                None
            );
            assert_eq!(warning(&w, b.get(back).unwrap()), Some((Kind::Crusher, id)));
            assert_eq!(refresh(&mut w, &b), Some((id, true)));
            assert_eq!(refresh(&mut w, &b), None);
            b.remove(back).unwrap();
            assert_eq!(refresh(&mut w, &b), Some((id, false)));
            assert!(w.factory.stations[&id].paused);
        }
    }

    #[test]
    fn stale_flags_are_rebuilt_and_clear_on_a_higher_ceiling() {
        let (mut w, id) = rig(Kind::Hearth);
        w.factory.stations.get_mut(&id).unwrap().blocked_vent = true;
        assert_eq!(refresh(&mut w, &Buildings::default()), Some((id, false)));
        for (height, blocked) in [(2, true), (3, false)] {
            let mut b = Buildings::default();
            piece(&mut b, Shape::Foundation, 1, height, 0);
            piece(&mut b, Shape::Floor, 0, height, 0);
            let ghost = plant::Preview {
                kind: Kind::Hearth,
                base: Vec3::ZERO,
                turns: 0,
                valid: true,
            };
            assert_eq!(placement(ghost, &b).is_some(), blocked);
            assert_eq!(refresh(&mut w, &b), Some((id, blocked)));
        }
    }

    #[test]
    fn an_obstructed_boiler_keeps_its_charge_and_warmup_progress() {
        let (mut w, boiler) = rig(Kind::Boiler);
        let f = &mut w.factory;
        let crusher = f.place(Kind::Crusher, Tile::new(0, 0, 1)).unwrap();
        f.connect(boiler, crusher, LinkKind::Steam).unwrap();
        f.insert(boiler, Item::Water, 1).unwrap();
        f.insert(boiler, Item::Coal, 1).unwrap();
        f.insert(crusher, Item::RawCopper, 1).unwrap();
        for _ in 0..10 * HZ {
            f.tick();
        }
        assert!(f.stations[&boiler].running);
        let mut b = Buildings::default();
        piece(&mut b, Shape::Foundation, 1, 4, 0);
        let ceiling = piece(&mut b, Shape::Floor, 0, 4, 0);
        assert_eq!(refresh(&mut w, &b), Some((boiler, true)));
        assert_eq!(w.factory.station_state(boiler), StationState::VentBlocked);
        let stopped = w.factory.stations.clone();
        for _ in 0..30 * HZ {
            w.factory.tick();
        }
        assert_eq!(w.factory.stations, stopped);
        b.remove(ceiling).unwrap();
        assert_eq!(refresh(&mut w, &b), Some((boiler, false)));
        w.factory.tick();
        assert!(w.factory.stations[&boiler].running);
        assert!(w.factory.stations[&boiler].fraction() > stopped[&boiler].fraction());
    }
}
