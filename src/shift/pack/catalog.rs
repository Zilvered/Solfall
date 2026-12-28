//! Read-only pack filters and links to the simulation's recipe catalog.
use solfall_sim::{Item, Recipe, StationKind};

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

// Catalog order puts ore before crushed copper and hammering before electric pressing.
pub(super) fn recipes(item: Item) -> impl Iterator<Item = Recipe> {
    Recipe::ALL
        .iter()
        .copied()
        .filter(move |r| r.output().0 == item)
}

pub(super) fn recipe(item: Item) -> Option<Recipe> {
    recipes(item).next()
}

pub(super) fn uses(item: Item) -> impl Iterator<Item = Recipe> {
    Recipe::ALL
        .iter()
        .copied()
        .filter(move |r| r.inputs().iter().any(|&(input, _)| input == item))
}

pub(super) fn process(recipe: Recipe) -> String {
    use StationKind::*;
    let Some(station) = producer(recipe) else {
        return "By hand    /    M   Open recipe in Crafting".into();
    };
    // Show the first usable route. Shared recipes can also be automated
    // later, but an assembler cannot replace the minimum bench at the start.
    let supply = match station {
        s if s.is_bench() => "Stand nearby",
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

pub(super) fn source(item: Item) -> &'static str {
    if let Some(r) = recipe(item) {
        if r.by_hand() {
            return "By hand";
        }
        if let Some(station) = producer(r) {
            return station.name();
        }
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
        assert_eq!(source(Item::Pick), "By hand");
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
                    r.by_hand()
                        || StationKind::ALL
                            .iter()
                            .any(|s| { s.name() == source(item) && s.recipes().contains(&r) })
                );
            }
        }
    }

    #[test]
    fn copper_ore_has_both_uses_and_crushed_copper_has_its_own_bill() {
        assert_eq!(
            uses(Item::RawCopper).collect::<Vec<_>>(),
            [Recipe::Copper, Recipe::CrushedCopper]
        );
        let crush = recipe(Item::CrushedCopper).unwrap();
        assert_eq!(crush.inputs(), &[(Item::RawCopper, 1)]);
        assert_eq!(crush.output(), (Item::CrushedCopper, 2));
        assert_eq!(source(Item::CrushedCopper), StationKind::Crusher.name());
        assert!(uses(Item::CrushedCopper).eq([Recipe::SmeltCrushed]));
    }
}
