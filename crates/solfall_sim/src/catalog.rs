//! Single source of truth for recipe, construction and study previews.
use serde::{Deserialize, Serialize};

pub type Bill = &'static [(Item, u32)];

macro_rules! choices {
    ($name:ident, $($variant:ident => $label:literal),+ $(,)?) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
        pub enum $name { $($variant),+ }
        impl $name {
            pub const ALL: &'static [Self] = &[$(Self::$variant),+];
            pub const fn name(self) -> &'static str {
                match self { $(Self::$variant => $label),+ }
            }
        }
    }
}

choices! { Item,
    Wood => "Wood", Fiber => "Fiber", Resin => "Resin", Stone => "Stone",
    Clay => "Clay", Sand => "Sand", Coal => "Coal", RawCopper => "Copper ore",
    RawTin => "Tin ore", RawIron => "Iron ore", Water => "Water (L)",
    Pick => "Stone pick", Hammer => "Hammer",
    Pail => "Water pail", Plank => "Plank", Paper => "Paper", Charcoal => "Charcoal",
    Copper => "Copper", Tin => "Tin", Iron => "Iron", BronzeBlend => "Bronze blend",
    Bronze => "Bronze", Pipe => "Bronze pipe", CrushedCopper => "Crushed copper",
    CoalDust => "Coal dust", RedSample => "Mechanical sample", Firebrick => "Firebrick",
    Steel => "Steel", SteelPlate => "Steel plate", SteelRod => "Steel rod",
    CopperWire => "Copper wire", TinWire => "Tin wire", TinCable => "Tin cable",
    CopperCable => "Copper cable", Glass => "Glass", GlassPane => "Glass pane",
    Graphite => "Graphite", MagneticRod => "Magnetic rod", Resistor => "Resistor",
    Board => "Board", Circuit => "Basic circuit", Motor => "Motor", Piston => "Piston",
    Hull => "LV hull", Rotor => "Rotor", GreenSample => "Electrical sample",
    Belt => "Belt section", DrillHead => "Drill head", Coil => "Instrument coil",
    Axe => "Stone axe", Shovel => "Stone shovel", IronPick => "Iron pick",
    IronAxe => "Iron axe", IronShovel => "Iron shovel",
    Casing => "Bronze casing", Gear => "Bronze gear", Valve => "Steam valve",
    CrushedTin => "Crushed tin", CrushedIron => "Crushed iron"
}

impl Item {
    pub const fn durability(self) -> u32 {
        match self {
            Self::Pick | Self::Axe | Self::Shovel => 384,
            Self::IronPick | Self::IronAxe | Self::IronShovel => 1_152,
            _ => 0,
        }
    }
}

choices! { Study,
    BasicMechanics => "Basic Mechanics", Metalworking => "Metalworking",
    PrimitiveMetallurgy => "Primitive Metallurgy", ElectricalTheory => "Electrical Theory",
    MaterialHandling => "Material Handling", PoweredExtraction => "Powered Extraction",
    AutomatedAssembly => "Automated Assembly"
}

impl Study {
    pub const fn cost(self) -> Bill {
        use Item::*;
        match self {
            Self::BasicMechanics => &[(RedSample, 2)],
            Self::Metalworking => &[(RedSample, 4)],
            Self::PrimitiveMetallurgy => &[(RedSample, 6)],
            Self::ElectricalTheory => &[(RedSample, 8)],
            _ => &[(RedSample, 4), (GreenSample, 4)],
        }
    }
    pub const fn seconds(self) -> u32 {
        match self {
            Self::BasicMechanics => 15,
            Self::Metalworking => 30,
            Self::PrimitiveMetallurgy => 45,
            _ => 60,
        }
    }
    pub const fn requires(self) -> &'static [Study] {
        use Study::*;
        match self {
            BasicMechanics => &[],
            Metalworking | PrimitiveMetallurgy => &[BasicMechanics],
            ElectricalTheory => &[Metalworking, PrimitiveMetallurgy],
            MaterialHandling => &[ElectricalTheory],
            PoweredExtraction | AutomatedAssembly => &[MaterialHandling],
        }
    }
    pub const fn unlocks(self) -> &'static str {
        match self {
            Self::BasicMechanics => "Steam hammer and shore intake",
            Self::Metalworking => "Wiremill, cables and glass cutting",
            Self::PrimitiveMetallurgy => "Firebrick furnace, steel, rods and plates",
            Self::ElectricalTheory => {
                "Engineering bench, circuits, turbine, LV bender and electric furnace"
            }
            Self::MaterialHandling => "Conveyors, junctions, industrial storage and LV ports",
            Self::PoweredExtraction => "LV drill and drill heads",
            Self::AutomatedAssembly => "LV assembler and instrument order",
        }
    }
}

choices! { StationKind,
    Workbench => "Workbench", Hearth => "Hearth", Boiler => "Boiler",
    Crusher => "Steam crusher", ResearchBench => "Research bench",
    ForgeHammer => "Steam hammer", Wiremill => "Steam wiremill",
    FirebrickFurnace => "Firebrick furnace", Turbine => "LV turbine",
    Bender => "LV bender", Drill => "LV drill", Assembler => "LV assembler",
    Intake => "Shore intake", Crate => "Storage crate",
    Splitter => "Belt splitter", Merger => "Belt merger",
    BeltPost => "Conveyor", MechanicalBench => "Mechanical bench",
    EngineeringBench => "Engineering bench", IndustrialCrate => "Industrial storage",
    ElectricFurnace => "LV electric furnace"
}

choices! { LinkKind, Belt => "Belt", Water => "Water pipe", Steam => "Steam pipe", Power => "LV cable" }

impl LinkKind {
    pub const ALL_SERVICES: &'static [Self] = &[Self::Water, Self::Steam, Self::Power, Self::Belt];
    pub const fn item(self) -> Item {
        match self {
            Self::Belt => Item::Belt,
            Self::Water | Self::Steam => Item::Pipe,
            Self::Power => Item::TinCable,
        }
    }
}

// Where two recipes have the same output, give each operation a distinct name.
// All machines can preview their exact inputs before a first batch is available.
macro_rules! recipes {
    ($($r:ident $label:literal [$($input:ident $n:literal),+] -> $out:ident $count:literal, $seconds:literal, $gate:expr;)+) => {
        choices! { Recipe, $($r => $label),+ }
        impl Recipe {
            pub const fn inputs(self) -> Bill {
                match self {$(Self::$r => &[$((Item::$input, $n)),+]),+}
            }
            pub const fn output(self) -> (Item, u32) {
                match self {$(Self::$r => (Item::$out, $count)),+}
            }
            pub const fn seconds(self) -> u32 {
                match self {$(Self::$r => $seconds),+}
            }
            pub const fn unlock(self) -> Option<Study> {
                match self {$(Self::$r => $gate),+}
            }
        }
    }
}

use Study::*;
recipes! {
    Pick "Stone pick" [Stone 3, Wood 2, Fiber 1] -> Pick 1, 0, None;
    Axe "Stone axe" [Stone 2, Wood 2, Fiber 1] -> Axe 1, 0, None;
    Shovel "Stone shovel" [Stone 1, Wood 2, Fiber 1] -> Shovel 1, 0, None;
    IronPick "Iron pick" [Iron 3, Wood 2] -> IronPick 1, 0, None;
    IronAxe "Iron axe" [Iron 2, Wood 2] -> IronAxe 1, 0, None;
    IronShovel "Iron shovel" [Iron 1, Wood 2] -> IronShovel 1, 0, None;
    Hammer "Wooden hammer" [Wood 2, Fiber 1] -> Hammer 1, 0, None;
    Plank "Saw planks" [Wood 1] -> Plank 4, 0, None;
    Paper "Press paper" [Wood 1] -> Paper 2, 0, None;
    Pail "Water pail" [Iron 3] -> Pail 1, 0, None;
    BronzeBlend "Blend bronze" [Copper 3, Tin 1] -> BronzeBlend 4, 0, None;
    Pipe "Bronze pipe" [Bronze 2] -> Pipe 4, 0, None;
    RedSample "Mechanical samples" [Bronze 1, Paper 1, CoalDust 1] -> RedSample 4, 0, None;
    CopperCable "Copper cable" [CopperWire 1, Resin 1] -> CopperCable 1, 0, Some(Metalworking);
    TinCable "Tin cable" [TinWire 1, Resin 1] -> TinCable 1, 0, Some(Metalworking);
    GlassPane "Cut glass" [Glass 1] -> GlassPane 2, 0, Some(Metalworking);
    Graphite "Press graphite" [Coal 1] -> Graphite 4, 0, Some(ElectricalTheory);
    MagneticRod "Magnetic rod" [SteelRod 1, Graphite 4] -> MagneticRod 1, 0, Some(ElectricalTheory);
    Resistor "Resistors" [CopperWire 2, CoalDust 1, Paper 1] -> Resistor 4, 0, Some(ElectricalTheory);
    Board "Board" [Plank 1, CopperWire 2, Resin 1] -> Board 1, 0, Some(ElectricalTheory);
    Circuit "Basic circuit" [Board 1, Resistor 2, CopperWire 2, Graphite 2] -> Circuit 1, 0, Some(ElectricalTheory);
    Motor "Motor" [CopperWire 4, TinCable 2, SteelRod 2, MagneticRod 1] -> Motor 1, 0, Some(ElectricalTheory);
    Hull "LV hull" [SteelPlate 6, TinCable 2, Bronze 1] -> Hull 1, 0, Some(ElectricalTheory);
    Rotor "Turbine rotor" [SteelPlate 4, SteelRod 1] -> Rotor 1, 0, Some(ElectricalTheory);
    Piston "Piston" [Iron 1, Bronze 1, Plank 1] -> Piston 1, 0, Some(ElectricalTheory);
    GreenSample "Electrical samples" [Circuit 1, CopperCable 1, SteelPlate 1, GlassPane 1] -> GreenSample 4, 0, Some(ElectricalTheory);
    Belt "Belt kit" [SteelPlate 1, Plank 2, Resin 1] -> Belt 8, 0, Some(MaterialHandling);
    DrillHead "Drill head" [SteelPlate 2, SteelRod 2] -> DrillHead 1, 0, Some(PoweredExtraction);
    Casing "Form bronze casing" [Bronze 4] -> Casing 1, 0, None;
    Gear "Cut bronze gear" [Bronze 1] -> Gear 1, 0, None;
    Valve "Fit steam valve" [Bronze 2] -> Valve 1, 0, None;
    Copper "Smelt copper ore" [RawCopper 1] -> Copper 1, 5, None;
    Tin "Smelt tin" [RawTin 1] -> Tin 1, 5, None;
    Iron "Smelt iron" [RawIron 1] -> Iron 1, 5, None;
    Bronze "Cast bronze" [BronzeBlend 1] -> Bronze 1, 5, None;
    SmeltCrushed "Smelt crushed copper" [CrushedCopper 1] -> Copper 1, 5, None;
    Glass "Smelt glass" [Sand 1] -> Glass 1, 5, None;
    Firebrick "Fire clay" [Clay 1] -> Firebrick 1, 5, None;
    Charcoal "Char wood" [Wood 1] -> Charcoal 1, 5, None;
    CrushedCopper "Crush copper" [RawCopper 1] -> CrushedCopper 2, 10, None;
    CoalDust "Grind coal" [Coal 1] -> CoalDust 1, 10, None;
    Steel "Forge steel" [Iron 1, Charcoal 1] -> Steel 1, 30, Some(PrimitiveMetallurgy);
    SteelPlate "Hammer plate" [Steel 1] -> SteelPlate 1, 10, Some(BasicMechanics);
    SteelRod "Forge rods" [Steel 1] -> SteelRod 2, 10, Some(PrimitiveMetallurgy);
    CopperWire "Draw copper" [Copper 1] -> CopperWire 2, 10, Some(Metalworking);
    TinWire "Draw tin" [Tin 1] -> TinWire 2, 10, Some(Metalworking);
    PressPlate "Press plate" [Steel 1] -> SteelPlate 1, 10, Some(ElectricalTheory);
    Coil "Instrument coil" [CopperWire 4, SteelPlate 1] -> Coil 1, 10, Some(AutomatedAssembly);
    CrushedTin "Crush tin" [RawTin 1] -> CrushedTin 2, 10, None;
    CrushedIron "Crush iron" [RawIron 1] -> CrushedIron 2, 10, None;
    SmeltCrushedTin "Smelt crushed tin" [CrushedTin 1] -> Tin 1, 5, None;
    SmeltCrushedIron "Smelt crushed iron" [CrushedIron 1] -> Iron 1, 5, None;
}

impl Recipe {
    /// The specific bench for manual crafting. Machine jobs have no bench.
    pub const fn bench(self) -> Option<StationKind> {
        if !self.craftable() {
            return None;
        }
        Some(match self {
            Self::Pipe
            | Self::Casing
            | Self::Valve
            | Self::Gear
            | Self::CopperCable
            | Self::TinCable
            | Self::GlassPane => StationKind::MechanicalBench,
            Self::Circuit
            | Self::Motor
            | Self::Graphite
            | Self::Resistor
            | Self::Board
            | Self::MagneticRod
            | Self::Hull
            | Self::Rotor
            | Self::Piston
            | Self::GreenSample
            | Self::Belt
            | Self::DrillHead => StationKind::EngineeringBench,
            _ => StationKind::Workbench,
        })
    }

    pub const fn craftable(self) -> bool {
        self.seconds() == 0
    }
}

impl StationKind {
    pub const fn is_bench(self) -> bool {
        matches!(
            self,
            Self::Workbench | Self::MechanicalBench | Self::EngineeringBench
        )
    }
    pub const fn storage(self) -> bool {
        matches!(self, Self::Crate | Self::IndustrialCrate)
    }
    pub const fn supports_bench(self, required: Self) -> bool {
        use StationKind::*;
        matches!(
            (self, required),
            (Workbench, Workbench)
                | (MechanicalBench, MechanicalBench)
                | (EngineeringBench, EngineeringBench)
        )
    }

    pub const fn recipes(self) -> &'static [Recipe] {
        use Recipe::*;
        match self {
            Self::Workbench => &[
                Pick,
                Axe,
                Shovel,
                IronPick,
                IronAxe,
                IronShovel,
                Hammer,
                Plank,
                Paper,
                Pail,
                BronzeBlend,
                RedSample,
            ],
            Self::MechanicalBench => &[Pipe, Casing, Gear, Valve, CopperCable, TinCable, GlassPane],
            Self::EngineeringBench => &[
                Graphite,
                MagneticRod,
                Resistor,
                Board,
                Circuit,
                Motor,
                Hull,
                Rotor,
                Piston,
                GreenSample,
                Belt,
                DrillHead,
            ],
            Self::ElectricFurnace => &[
                Copper,
                Tin,
                Iron,
                Bronze,
                SmeltCrushed,
                Glass,
                Firebrick,
                Charcoal,
                Steel,
                SmeltCrushedTin,
                SmeltCrushedIron,
            ],
            Self::Hearth => &[
                Copper,
                Tin,
                Iron,
                Bronze,
                SmeltCrushed,
                Glass,
                Firebrick,
                Charcoal,
                SmeltCrushedTin,
                SmeltCrushedIron,
            ],
            Self::Crusher => &[CrushedCopper, CoalDust, CrushedTin, CrushedIron],
            Self::FirebrickFurnace => &[Steel],
            Self::ForgeHammer => &[SteelPlate, SteelRod],
            Self::Wiremill => &[CopperWire, TinWire],
            Self::Bender => &[PressPlate],
            Self::Assembler => &[
                Coil,
                RedSample,
                GreenSample,
                Belt,
                Circuit,
                TinCable,
                CopperCable,
                Motor,
                DrillHead,
                Casing,
                Gear,
                Valve,
                Piston,
                Hull,
                Rotor,
                Resistor,
                Board,
                MagneticRod,
                Graphite,
                Pipe,
                CopperWire,
                TinWire,
            ],
            _ => &[],
        }
    }
    pub const fn unlock(self) -> Option<Study> {
        match self {
            Self::ForgeHammer | Self::Intake => Some(BasicMechanics),
            Self::Wiremill => Some(Metalworking),
            Self::FirebrickFurnace => Some(PrimitiveMetallurgy),
            Self::Turbine | Self::Bender | Self::ElectricFurnace | Self::EngineeringBench => {
                Some(ElectricalTheory)
            }
            Self::Splitter | Self::Merger | Self::BeltPost | Self::IndustrialCrate => {
                Some(MaterialHandling)
            }
            Self::Drill => Some(PoweredExtraction),
            Self::Assembler => Some(AutomatedAssembly),
            _ => None,
        }
    }
    pub const fn cost(self) -> Bill {
        use Item::*;
        match self {
            Self::Workbench => &[(Wood, 4)],
            Self::Hearth => &[(Stone, 8)],
            Self::Boiler => &[(Stone, 8), (Casing, 1), (Valve, 1)],
            Self::Crusher => &[(Casing, 1), (Gear, 2), (Stone, 2)],
            Self::MechanicalBench => &[(Plank, 4), (Stone, 2)],
            Self::EngineeringBench => &[(Plank, 4), (CopperWire, 2), (Iron, 1)],
            Self::IndustrialCrate => &[(Plank, 4), (Belt, 2), (SteelPlate, 1)],
            Self::ElectricFurnace => &[(Hull, 1), (Circuit, 1), (TinCable, 2), (Firebrick, 8)],
            Self::BeltPost => &[(Belt, 1)],
            Self::ResearchBench => &[(Bronze, 2), (Plank, 4), (Paper, 1), (Charcoal, 1)],
            Self::ForgeHammer => &[(Bronze, 4), (Iron, 2), (Plank, 2), (Pipe, 1)],
            Self::Wiremill => &[(Bronze, 6), (Copper, 2), (Iron, 1)],
            Self::FirebrickFurnace => &[(Stone, 8), (Firebrick, 27), (Bronze, 4)],
            Self::Turbine => &[
                (SteelPlate, 2),
                (Motor, 2),
                (Hull, 1),
                (TinCable, 2),
                (Circuit, 1),
                (Rotor, 1),
            ],
            Self::Bender => &[
                (SteelPlate, 2),
                (Motor, 2),
                (Hull, 1),
                (TinCable, 2),
                (Circuit, 1),
                (Piston, 1),
            ],
            Self::Drill => &[(SteelPlate, 8), (Circuit, 2), (Motor, 2), (DrillHead, 1)],
            Self::Assembler => &[(Hull, 1), (Motor, 2), (Piston, 1), (Circuit, 2)],
            Self::Intake => &[(Bronze, 2), (Plank, 2)],
            Self::Crate => &[(Plank, 4)],
            Self::Splitter | Self::Merger => &[(Belt, 2)],
        }
    }
    pub const fn upgrade_cost(self) -> Bill {
        use Item::*;
        match self {
            Self::Boiler => &[(Casing, 1), (Valve, 1)],
            Self::FirebrickFurnace => &[(Firebrick, 27), (Bronze, 4)],
            _ => &[],
        }
    }
}
