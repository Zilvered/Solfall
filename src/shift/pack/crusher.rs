//! Read the selected crusher without reserving stock or predicting utility flow.
use solfall_console::{
    Action,
    inventory::{Command as Transfer, Port, Quantity},
    station::Command as Control,
};
use solfall_sim::{Factory, Id, Item, LinkKind, Recipe, StationKind, StationState};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::shift) enum Op {
    Load(Item, Quantity),
    Collect,
    Pause,
    NextRecipe,
}

#[derive(Clone, Debug, PartialEq)]
pub(in crate::shift) struct Snapshot {
    pub(in crate::shift) id: Id,
    pub(in crate::shift) recipe: Recipe,
    pub(in crate::shift) state: StationState,
    pub(in crate::shift) status: String,
    pub(in crate::shift) paused: bool,
    pub(in crate::shift) progress: f32,
    /// Seconds of work at rated speed. A shared boiler can take longer.
    pub(in crate::shift) remaining_secs: u32,
    pub(in crate::shift) rated_per_min: u32,
    pub(in crate::shift) boiler: Option<Id>,
    pub(in crate::shift) warning: Option<String>,
    pub(in crate::shift) input: Item,
    pub(in crate::shift) input_count: u32,
    pub(in crate::shift) output: Item,
    pub(in crate::shift) output_count: u32,
    /// Collect also takes finished goods left from an earlier recipe.
    pub(in crate::shift) output_total: u32,
    next_recipe: Recipe,
}

impl Snapshot {
    pub(in crate::shift) fn read(factory: &Factory, id: Id) -> Option<Self> {
        let station = factory.stations.get(&id)?;
        if station.kind != StationKind::Crusher {
            return None;
        }
        let recipe = station.recipe?;
        let recipes = station.kind.recipes();
        let index = recipes.iter().position(|&r| r == recipe)?;
        let (input, _) = recipe.inputs()[0];
        let (output, batch) = recipe.output();
        let (state, status) = factory.status_detail(id);
        let progress = station.fraction();
        let seconds = recipe.seconds();
        let input_count = station.input.get(input);
        let remaining_secs = if input_count == 0 || state == StationState::OutputFull {
            0
        } else {
            seconds - (progress * seconds as f32) as u32
        };

        // A local fault (e.g. no ore) can hide the supply fault in the main status.
        let boiler = factory
            .links
            .iter()
            .find(|link| link.to == id && link.kind == LinkKind::Steam)
            .map(|link| link.from);
        let warning = match boiler {
            None => Some("Connect a boiler with a steam pipe".into()),
            Some(source) => match factory.station_state(source) {
                StationState::Paused => Some("Resume the boiler".into()),
                StationState::VentBlocked => Some("Clear the boiler vent".into()),
                StationState::NeedsService | StationState::Warming => Some(factory.status(source)),
                _ => None,
            },
        };
        Some(Self {
            id,
            recipe,
            state,
            status,
            paused: station.paused,
            progress,
            remaining_secs,
            rated_per_min: 60 * batch / seconds,
            boiler,
            warning,
            input,
            input_count,
            output,
            output_count: station.output.get(output),
            output_total: station.output.iter().map(|(_, count)| count).sum(),
            next_recipe: recipes[(index + 1) % recipes.len()],
        })
    }

    pub(in crate::shift) fn command(&self, op: Op) -> Action {
        let port = Port {
            id: self.id,
            kind: StationKind::Crusher,
            recipe: Some(self.recipe),
        };
        match op {
            Op::Load(item, quantity) => Transfer::Insert {
                port,
                item,
                quantity,
            }
            .into(),
            Op::Collect => Transfer::CollectAll(port).into(),
            Op::Pause => Control::Pause {
                id: self.id,
                kind: port.kind,
                paused: !self.paused,
            }
            .into(),
            Op::NextRecipe => Control::Select {
                id: self.id,
                expected: port.recipe,
                recipe: self.next_recipe,
            }
            .into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Item::{Bronze, Coal, CoalDust, CrushedCopper, Pipe, RawCopper, Stone, Water, Wood};
    use Quantity::{Half, Max, One};
    use solfall_console::apply;
    use solfall_sim::{BUFFER, HZ, Tile};

    fn rig() -> (Factory, Id, Id) {
        let mut f = Factory::default();
        for (item, n) in [
            (Wood, 4),
            (Stone, 10),
            (Bronze, 12),
            (Pipe, 1),
            (Coal, 8),
            (Water, 4),
            (RawCopper, BUFFER + 1),
        ] {
            f.inventory.add(item, n);
        }
        f.place(StationKind::Workbench, Tile::new(-1, 0, 0))
            .unwrap();
        let boiler = f.place(StationKind::Boiler, Tile::default()).unwrap();
        let id = f.place(StationKind::Crusher, Tile::new(1, 0, 0)).unwrap();
        (f, boiler, id)
    }

    fn run(f: &mut Factory, seconds: u32) {
        for _ in 0..seconds * HZ {
            f.tick();
        }
    }

    fn hot() -> (Factory, Id) {
        let (mut f, boiler, id) = rig();
        f.connect(boiler, id, LinkKind::Steam).unwrap();
        f.insert(boiler, Water, 4).unwrap();
        f.insert(boiler, Coal, 4).unwrap();
        run(&mut f, 120);
        assert!(f.stations[&boiler].hot());
        (f, id)
    }

    fn act(f: &mut Factory, id: Id, op: Op) -> Result<(), String> {
        let command = Snapshot::read(f, id).unwrap().command(op);
        apply(f, command)
    }

    #[test]
    fn reports_steam_even_when_empty_and_never_switches_recipe_on_drop() {
        let (mut f, boiler, id) = rig();
        assert!(Snapshot::read(&f, boiler).is_none());
        assert!(Snapshot::read(&f, 999).is_none());
        let view = Snapshot::read(&f, id).unwrap();
        assert_eq!((view.state, view.boiler), (StationState::NeedsInput, None));
        assert!(view.warning.unwrap().contains("Connect"));
        let before = f.clone();
        assert!(act(&mut f, id, Op::Load(Coal, One)).is_err());
        assert_eq!(f, before);
        act(&mut f, id, Op::Load(RawCopper, One)).unwrap();
        run(&mut f, 10);
        let view = Snapshot::read(&f, id).unwrap();
        assert_eq!(view.state, StationState::NeedsService);
        assert_eq!(
            (view.progress, view.input_count, view.output_total),
            (0., 1, 0)
        );
        f.connect(boiler, id, LinkKind::Steam).unwrap();
        let view = Snapshot::read(&f, id).unwrap();
        assert_eq!(view.boiler, Some(boiler));
        assert_eq!(view.warning.as_deref(), Some("Boiler needs water"));
        f.insert(boiler, Water, 1).unwrap();
        assert_eq!(
            Snapshot::read(&f, id).unwrap().warning.as_deref(),
            Some("Boiler needs fuel")
        );
        f.insert(boiler, Coal, 1).unwrap();
        assert_eq!(Snapshot::read(&f, id).unwrap().state, StationState::Warming);
        f.set_paused(boiler, true).unwrap();
        assert_eq!(
            Snapshot::read(&f, id).unwrap().warning.as_deref(),
            Some("Resume the boiler")
        );
    }

    #[test]
    fn pause_preserves_the_batch_and_one_ore_yields_two_collectible_units_once() {
        let (mut f, id) = hot();
        act(&mut f, id, Op::Load(RawCopper, One)).unwrap();
        run(&mut f, 5);
        let view = Snapshot::read(&f, id).unwrap();
        assert_eq!(view.state, StationState::Running);
        assert_eq!(view.warning, None);
        assert_eq!((view.input, view.output), (RawCopper, CrushedCopper));
        assert_eq!(
            (view.progress, view.remaining_secs, view.rated_per_min),
            (0.5, 5, 12)
        );
        for paused in [false, true] {
            let before = f.clone();
            assert!(act(&mut f, id, Op::NextRecipe).is_err());
            assert_eq!(f, before);
            let view = Snapshot::read(&f, id).unwrap();
            assert_eq!((view.paused, view.progress), (paused, 0.5));
            act(&mut f, id, Op::Pause).unwrap();
            if !paused {
                run(&mut f, 10);
            }
        }
        run(&mut f, 4);
        assert_eq!(Snapshot::read(&f, id).unwrap().remaining_secs, 1);
        run(&mut f, 1);
        let view = Snapshot::read(&f, id).unwrap();
        assert_eq!(
            (view.input_count, view.output_count, view.remaining_secs),
            (0, 2, 0)
        );
        let collect = view.command(Op::Collect);
        apply(&mut f, collect).unwrap();
        assert!(apply(&mut f, collect).is_err());
        assert_eq!(f.inventory.get(RawCopper), BUFFER);
        assert_eq!(f.inventory.get(CrushedCopper), 2);
        f.validate().unwrap();
    }

    #[test]
    fn switching_between_batches_invalidates_old_ports_and_collects_both_products() {
        let (mut f, id) = hot();
        act(&mut f, id, Op::Load(RawCopper, One)).unwrap();
        run(&mut f, 10);
        let old = Snapshot::read(&f, id).unwrap();
        act(&mut f, id, Op::NextRecipe).unwrap();
        assert!(apply(&mut f, old.command(Op::Collect)).is_err());
        act(&mut f, id, Op::Load(Coal, One)).unwrap();
        run(&mut f, 10);
        let view = Snapshot::read(&f, id).unwrap();
        assert_eq!(
            (view.recipe, view.input, view.output),
            (Recipe::CoalDust, Coal, CoalDust)
        );
        assert_eq!(
            (view.rated_per_min, view.output_count, view.output_total),
            (6, 1, 3)
        );
        act(&mut f, id, Op::Collect).unwrap();
        assert_eq!(
            (f.inventory.get(CrushedCopper), f.inventory.get(CoalDust)),
            (2, 1)
        );
        act(&mut f, id, Op::NextRecipe).unwrap();
        assert_eq!(
            Snapshot::read(&f, id).unwrap().recipe,
            Recipe::CrushedCopper
        );
    }

    #[test]
    fn full_buffers_stop_transfers_and_work_until_collection() {
        let (mut f, id) = hot();
        act(&mut f, id, Op::Load(RawCopper, Half)).unwrap();
        assert_eq!(
            Snapshot::read(&f, id).unwrap().input_count,
            (BUFFER + 1).div_ceil(2)
        );
        act(&mut f, id, Op::Load(RawCopper, Max)).unwrap();
        assert!(act(&mut f, id, Op::Load(RawCopper, One)).is_err());
        assert_eq!(f.inventory.get(RawCopper), 1);
        run(&mut f, BUFFER / 2 * 10);
        let full = Snapshot::read(&f, id).unwrap();
        assert_eq!(full.state, StationState::OutputFull);
        assert_eq!((full.output_count, full.input_count), (BUFFER, BUFFER / 2));
        run(&mut f, 10);
        assert_eq!(Snapshot::read(&f, id).unwrap(), full);
        act(&mut f, id, Op::Collect).unwrap();
        run(&mut f, 10);
        assert_eq!(Snapshot::read(&f, id).unwrap().output_total, 2);
    }
}
