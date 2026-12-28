//! Read-only pack filters and links to the simulation's recipe catalog.
use solfall_sim::{Factory, Item, Recipe, StationKind};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::shift) enum Category {
    #[default]
    All,
    Materials,
    Parts,
    Tools,
}

impl Category {
    pub(super) const ALL: [Self; 4] = [Self::All, Self::Materials, Self::Parts, Self::Tools];

    pub(super) fn name(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Materials => "Materials",
            Self::Parts => "Parts",
            Self::Tools => "Tools",
        }
    }

    pub(super) fn matches(self, item: Item, search: &str) -> bool {
        use Item::*;
        let group = match item {
            Pick | Hammer | Pail | Axe | Shovel | IronPick | IronAxe | IronShovel => Self::Tools,
            Pipe | RedSample | SteelPlate | SteelRod | CopperWire | TinWire | TinCable
            | CopperCable | GlassPane | MagneticRod | Resistor | Board | Circuit | Motor
            | Piston | Hull | Rotor | GreenSample | Belt | DrillHead | Coil | Casing | Gear
            | Valve => Self::Parts,
            _ => Self::Materials,
        };
        let needle = search.trim().as_bytes();
        (self == Self::All || self == group)
            && (needle.is_empty()
                || item
                    .name()
                    .as_bytes()
                    .windows(needle.len())
                    .any(|s| s.eq_ignore_ascii_case(needle)))
    }
}

// The pack's input and drawing code share one list. Only a restricted world
// needs a filtered copy. Keep item identities in saves, never filtered indices.
#[derive(Default)]
pub(super) struct Catalog {
    filtered: Option<(Vec<Item>, Vec<Recipe>)>,
}

impl Catalog {
    pub(super) fn sync(&mut self, factory: &Factory) {
        if factory.is_demo() != self.filtered.is_some() {
            self.filtered = factory.is_demo().then(|| {
                (
                    Item::ALL
                        .iter()
                        .copied()
                        .filter(|&i| factory.allows_item(i))
                        .collect(),
                    Recipe::ALL
                        .iter()
                        .copied()
                        .filter(|&r| factory.allows_recipe(r))
                        .collect(),
                )
            });
        }
    }

    pub(super) fn items(&self) -> &[Item] {
        self.filtered.as_ref().map_or(Item::ALL, |(items, _)| items)
    }

    fn all(&self) -> &[Recipe] {
        self.filtered
            .as_ref()
            .map_or(Recipe::ALL, |(_, recipes)| recipes)
    }

    // Raw ore before crushed ore, hammering before electric pressing.
    pub(super) fn recipes(&self, item: Item) -> impl Iterator<Item = Recipe> {
        self.all()
            .iter()
            .copied()
            .filter(move |r| r.output().0 == item)
    }

    pub(super) fn uses(&self, item: Item) -> impl Iterator<Item = Recipe> {
        self.all()
            .iter()
            .copied()
            .filter(move |r| r.inputs().iter().any(|&(input, _)| input == item))
    }
}

fn recipe(item: Item) -> Option<Recipe> {
    Catalog::default().recipes(item).next()
}

pub(super) fn process(recipe: Recipe) -> String {
    use StationKind::*;
    let Some(station) = producer(recipe) else {
        return "Check recipe source".into();
    };
    // Show the first usable route. Shared recipes can also be automated
    // later, but an assembler cannot replace the required bench at the start.
    let supply = match station {
        s if s.is_bench() => "M   Open in Crafting",
        Crusher | ForgeHammer | Wiremill => "Steam from a boiler",
        Bender | Assembler | ElectricFurnace => "LV power",
        Hearth => "Fuel",
        FirebrickFurnace => "Charcoal",
        _ => "Check station",
    };
    let mut line = format!("{}  ·  {supply}", station.name());
    if let Some(study) = station.unlock() {
        line.push_str(&format!("    /    Requires {}", study.name()));
    }
    if let Some(study) = recipe.unlock()
        && Some(study) != station.unlock()
    {
        line.push_str(&format!("    /    Requires {}", study.name()));
    }
    line
}

pub(super) fn producer(recipe: Recipe) -> Option<StationKind> {
    recipe.bench().or_else(|| {
        StationKind::ALL
            .iter()
            .copied()
            .find(|s| s.recipes().contains(&recipe))
    })
}

pub(in crate::shift) fn recipe_source(item: Item) -> Option<(StationKind, Recipe)> {
    let job = recipe(item)?;
    Some((producer(job)?, job))
}

pub(super) fn source(item: Item) -> &'static str {
    if let Some((station, _)) = recipe_source(item) {
        return station.name();
    }
    match item {
        Item::Wood => "Branches and trees",
        Item::Fiber => "Tall grass",
        Item::Resin => "Resin trees",
        Item::Stone => "Loose stones or outcrops",
        Item::Clay => "Clay deposits",
        Item::Sand => "Sand deposits",
        Item::Coal => "Coal seam",
        Item::RawCopper => "Copper seam",
        Item::RawTin => "Tin seam",
        Item::RawIron => "Iron seam",
        Item::Water => "River with a water pail",
        _ => "Gather in the valley",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filters_use_the_display_name_and_keep_all_items_reachable() {
        assert!(Category::Materials.matches(Item::RawCopper, "  PER ORe  "));
        assert!(!Category::Materials.matches(Item::CopperWire, "copper"));
        assert!(Category::Parts.matches(Item::Circuit, "basic"));
        assert!(!Category::All.matches(Item::RawCopper, "RawCopper"));
        for tool in [Item::Pick, Item::Hammer, Item::Pail] {
            assert!(Category::Tools.matches(tool, ""));
        }
        for &item in Item::ALL {
            assert!(Category::All.matches(item, "  "));
            assert_eq!(
                Category::ALL[1..]
                    .iter()
                    .filter(|c| c.matches(item, item.name()))
                    .count(),
                1
            );
        }
    }

    #[test]
    fn previews_prefer_the_earliest_route_and_its_actual_station() {
        assert_eq!(recipe(Item::RawCopper), None);
        assert_eq!(source(Item::RawCopper), "Copper seam");
        assert_eq!(source(Item::Pick), StationKind::Workbench.name());
        assert_eq!(source(Item::Motor), StationKind::EngineeringBench.name());
        assert_eq!(source(Item::Gear), StationKind::MechanicalBench.name());
        assert_eq!(recipe(Item::Copper), Some(Recipe::Copper));
        assert_eq!(recipe(Item::SteelPlate), Some(Recipe::SteelPlate));
        assert_eq!(source(Item::SteelPlate), StationKind::ForgeHammer.name());
        assert_eq!(source(Item::Coil), StationKind::Assembler.name());
        for &r in Recipe::ALL {
            if let Some(tier) = r.bench() {
                assert_eq!(producer(r), Some(tier));
                assert!(process(r).starts_with(tier.name()));
                assert!(!process(r).contains(StationKind::Assembler.name()));
            }
        }
        for &item in Item::ALL {
            if let Some(r) = recipe(item) {
                assert_eq!(r.output().0, item);
                assert!(
                    StationKind::ALL
                        .iter()
                        .any(|s| { s.name() == source(item) && s.recipes().contains(&r) })
                );
            }
        }
    }

    #[test]
    fn demo_catalog_filters_search_and_uses_without_changing_item_identity() {
        let mut p = super::super::Pack::default();
        let demo = Factory::first_plate_demo();
        p.catalog.sync(&demo);
        p.book = true;
        p.search = "electrical sample".into();
        assert_eq!(p.catalog().count(), 0);
        assert!(
            !p.catalog
                .uses(Item::Circuit)
                .any(|r| r == Recipe::GreenSample)
        );
        for &item in Item::ALL {
            if demo.allows_item(item) {
                p.browse(item, false);
                assert_eq!(p.visible(p.cursor), Some(item));
            }
        }
        assert!(
            p.catalog
                .recipes(Item::SteelPlate)
                .eq([Recipe::SteelPlate, Recipe::PressPlate])
        );
        p.catalog.sync(&Factory::default());
        assert!(
            p.catalog
                .uses(Item::Circuit)
                .any(|r| r == Recipe::GreenSample)
        );
    }

    #[test]
    fn each_ore_has_a_direct_smelt_and_a_crushing_path() {
        use Item::*;
        use Recipe as R;
        let book = Catalog::default();
        for (ore, raw, crushed, smelt) in [
            (RawCopper, R::Copper, CrushedCopper, R::SmeltCrushed),
            (RawTin, R::Tin, CrushedTin, R::SmeltCrushedTin),
            (RawIron, R::Iron, CrushedIron, R::SmeltCrushedIron),
        ] {
            let crush = recipe(crushed).unwrap();
            assert!(book.uses(ore).eq([raw, crush]));
            assert_eq!(crush.inputs(), &[(ore, 1)]);
            assert_eq!(crush.output(), (crushed, 2));
            assert_eq!(source(crushed), StationKind::Crusher.name());
            assert!(book.uses(crushed).eq([smelt]));
            assert_eq!(smelt.inputs(), &[(crushed, 1)]);
            assert_eq!(smelt.output(), raw.output());
            assert!(book.recipes(raw.output().0).eq([raw, smelt]));
        }
    }
}
