//! The demo shares the normal production clock. Limit choices at the point of
//! commitment and when validating a saved world, never in the tick loop.
use super::{Factory, Inventory, Item, LinkKind, Recipe, StationKind, Study};

pub const DEMO_LIMIT: &str = "Available in the full game";

impl Factory {
    pub fn first_plate_demo() -> Self {
        Self {
            first_plate_demo: true,
            ..Self::default()
        }
    }

    pub fn is_demo(&self) -> bool {
        self.first_plate_demo
    }

    /// Keep the regular catalogue order for both the bench and field controls.
    pub fn studies(&self) -> &'static [Study] {
        if self.is_demo() {
            &Study::ALL[..4]
        } else {
            Study::ALL
        }
    }

    pub(super) fn allows_study(&self, study: Study) -> bool {
        !self.is_demo() || self.studies().contains(&study)
    }

    /// Edition availability is independent of the player's current research.
    pub fn allows_station(&self, kind: StationKind) -> bool {
        kind.unlock().is_none_or(|study| self.allows_study(study))
    }

    pub fn allows_item(&self, item: Item) -> bool {
        !self.is_demo()
            || !matches!(
                item,
                Item::GreenSample | Item::Belt | Item::DrillHead | Item::Coil
            )
    }

    pub fn allows_recipe(&self, recipe: Recipe) -> bool {
        // Green samples share Electrical Theory with machines needed for the press.
        self.allows_item(recipe.output().0)
            && recipe.unlock().is_none_or(|study| self.allows_study(study))
    }

    pub(super) fn allows_stock(&self, stock: &Inventory) -> bool {
        !self.is_demo() || stock.iter().all(|(item, _)| self.allows_item(item))
    }

    /// Reject out-of-scope saves instead of stripping stations or deleting goods.
    /// Hosts must also compare is_demo() to their expected edition on load.
    pub fn check_scope(&self) -> Result<(), String> {
        if !self.is_demo() {
            return Ok(());
        }
        let p = &self.progress;
        if p.order_active
            || p.readings != 0
            || p.complete
            || p.coils != 0
            || !p.receipts.is_empty()
            || p.automatic_iron
            || p.automatic_copper
            || p.studies.iter().any(|&study| !self.allows_study(study))
            || self.links.iter().any(|link| link.kind == LinkKind::Belt)
            || !self.allows_stock(&self.inventory)
            || self.stations.values().any(|m| {
                !self.allows_station(m.kind)
                    || m.study.is_some_and(|s| !self.allows_study(s))
                    || m.recipe.is_some_and(|r| !self.allows_recipe(r))
                    || !self.allows_stock(&m.input)
                    || !self.allows_stock(&m.output)
            })
        {
            return Err(DEMO_LIMIT.into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{HZ, Id, StationKind::*, Tile};

    fn reload(f: &Factory) -> Factory {
        let saved = serde_json::to_vec(f).unwrap();
        let restored: Factory = serde_json::from_slice(&saved).unwrap();
        restored.validate().unwrap();
        assert_eq!(&restored, f);
        restored
    }

    fn lab() -> (Factory, Id) {
        let mut f = Factory::first_plate_demo();
        f.progress.copper_trial = true;
        for &item in Item::ALL {
            if f.allows_item(item) {
                f.inventory.add(item, 64);
            }
        }
        f.place(Workbench, Tile::new(-2, 0, 0)).unwrap();
        let bench = f.place(ResearchBench, Tile::new(-1, 0, 0)).unwrap();
        (f, bench)
    }

    #[test]
    fn only_demo_saves_carry_an_edition_flag() {
        let full = Factory::default();
        let saved = serde_json::to_value(&full).unwrap();
        assert!(saved.get("first_plate_demo").is_none());
        assert!(!reload(&full).is_demo());
        assert_eq!(full.studies(), Study::ALL);
        assert!(Recipe::ALL.iter().all(|&r| full.allows_recipe(r)));
        assert!(StationKind::ALL.iter().all(|&k| full.allows_station(k)));
        let demo = reload(&Factory::first_plate_demo());
        assert!(demo.is_demo());
        assert_eq!(
            demo.studies(),
            &[
                Study::BasicMechanics,
                Study::Metalworking,
                Study::PrimitiveMetallurgy,
                Study::ElectricalTheory
            ]
        );
    }

    #[test]
    fn powered_plate_counts_across_a_reload_and_does_not_stop_building() {
        let (mut f, bench) = lab();
        f.auto_feed(bench).unwrap();
        for &study in f.studies() {
            f.study(bench, study).unwrap();
            for _ in 0..study.seconds() * HZ {
                f.tick();
            }
            assert!(f.progress.researched(study));
        }
        assert_eq!(f.status(bench), "All demo studies complete");
        f.set_paused(bench, true).unwrap();
        assert_eq!(f.status(bench), "Paused");
        f.set_paused(bench, false).unwrap();
        let boiler = f.place(Boiler, Tile::default()).unwrap();
        let hammer = f.place(ForgeHammer, Tile::new(0, 0, 1)).unwrap();
        f.insert(boiler, Item::Water, 1).unwrap();
        f.insert(boiler, Item::Coal, 2).unwrap();
        f.connect(boiler, hammer, LinkKind::Steam).unwrap();
        f.insert(hammer, Item::Steel, 1).unwrap();
        for _ in 0..130 * HZ {
            f.tick();
        }
        assert_eq!(f.stations[&hammer].output.get(Item::SteelPlate), 1);
        assert_eq!(f.progress.electric_plates, 0);

        let turbine = f.place(Turbine, Tile::new(1, 0, 0)).unwrap();
        let press = f.place(Bender, Tile::new(2, 0, 0)).unwrap();
        f.connect(boiler, turbine, LinkKind::Steam).unwrap();
        f.connect(turbine, press, LinkKind::Power).unwrap();
        f.insert(press, Item::Steel, 2).unwrap();
        for _ in 1..10 * HZ {
            f.tick();
        }
        assert_eq!(f.progress.electric_plates, 0);
        let mut f = reload(&f);
        f.tick();
        assert_eq!(f.progress.electric_plates, 1);
        assert_eq!(
            f.study(bench, Study::MaterialHandling).unwrap_err(),
            DEMO_LIMIT
        );
        f.place(EngineeringBench, Tile::new(3, 0, 0)).unwrap();
        f.craft(Recipe::Circuit, 1).unwrap();
        f.place(ElectricFurnace, Tile::new(4, 0, 0)).unwrap();
        for _ in 0..10 * HZ {
            f.tick();
        }
        assert_eq!(reload(&f).progress.electric_plates, 2);
        assert!(!f.progress.complete);
    }

    #[test]
    fn late_actions_cannot_charge_stock_or_bypass_the_limit_with_stale_unlocks() {
        let (mut f, bench) = lab();
        f.progress.studies.extend(Study::ALL);
        f.progress.electric_plates = 1;
        f.inventory.add(Item::GreenSample, 4);
        f.auto_feed(bench).unwrap();
        assert_eq!(f.inventory.get(Item::GreenSample), 4);
        assert_eq!(f.stations[&bench].input.get(Item::RedSample), 64);
        let furnace = f.place(ElectricFurnace, Tile::new(1, 0, 0)).unwrap();
        let before = f.clone();
        for &study in &Study::ALL[4..] {
            assert_eq!(f.study(bench, study).unwrap_err(), DEMO_LIMIT);
        }
        for station in [
            Drill,
            Assembler,
            IndustrialCrate,
            BeltPost,
            Splitter,
            Merger,
        ] {
            assert_eq!(f.place(station, Tile::default()).unwrap_err(), DEMO_LIMIT);
        }
        for recipe in [
            Recipe::GreenSample,
            Recipe::Belt,
            Recipe::DrillHead,
            Recipe::Coil,
        ] {
            assert_eq!(f.craft(recipe, 1).unwrap_err(), DEMO_LIMIT);
        }
        assert_eq!(
            f.check_recipe(Assembler, Recipe::Circuit).unwrap_err(),
            DEMO_LIMIT
        );
        assert_eq!(
            f.insert(bench, Item::GreenSample, 1).unwrap_err(),
            DEMO_LIMIT
        );
        assert_eq!(
            f.connect(furnace, bench, LinkKind::Belt).unwrap_err(),
            DEMO_LIMIT
        );
        assert_eq!(f.start_order(bench).unwrap_err(), DEMO_LIMIT);
        assert_eq!(f.read_trace(bench).unwrap_err(), DEMO_LIMIT);
        assert_eq!(f, before);
    }

    #[test]
    fn saves_reject_advanced_work_and_goods_including_ground_stacks() {
        let (mut f, bench) = lab();
        f.progress.studies.extend(f.studies());
        f.progress.electric_plates = 1;
        f.validate().unwrap();
        let mut drop = Inventory::default();
        drop.add(Item::GreenSample, 1);
        assert_eq!(f.validate_with_drops([&drop]).unwrap_err(), DEMO_LIMIT);

        let mut bad = f.clone();
        bad.progress.studies.insert(Study::MaterialHandling);
        assert_eq!(bad.validate().unwrap_err(), DEMO_LIMIT);
        let mut bad = f.clone();
        bad.stations.get_mut(&bench).unwrap().study = Some(Study::MaterialHandling);
        assert_eq!(bad.validate().unwrap_err(), DEMO_LIMIT);
        let mut bad = f.clone();
        bad.stations.get_mut(&bench).unwrap().recipe = Some(Recipe::GreenSample);
        assert_eq!(bad.validate().unwrap_err(), DEMO_LIMIT);
        let chest = f.place(Crate, Tile::default()).unwrap();
        f.stations
            .get_mut(&chest)
            .unwrap()
            .output
            .add(Item::Coil, 1);
        assert_eq!(f.validate().unwrap_err(), DEMO_LIMIT);
    }
}
