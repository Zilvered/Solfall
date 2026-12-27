use serde::{Deserialize, Serialize};
pub type Bill = &'static [(Item, u32)];

macro_rules! menu {
    ($t:ident { $($key:ident : $text:literal),* })=>{
        #[derive(Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Debug, Deserialize, Serialize)]
        pub enum $t { $($key,)* }
        impl $t {
            pub const ALL:&'static [Self]=&[$(Self::$key,)*];
            pub const fn name(self)->&'static str {
                const LABELS:&[&str]=&[$($text,)*];
                LABELS[self as usize]
            }
        }
    }
}
menu!(Item {
    Wood: "Wood",
    Fiber: "Fiber",
    Resin: "Resin",
    Stone: "Stone",
    Clay: "Clay",
    Sand: "Sand",
    Coal: "Coal",
    RawCopper: "Copper ore",
    RawTin: "Tin ore",
    RawIron: "Iron ore",
    Water: "Water (L)",
    Berries: "Berries",
    Roots: "Roots",
    Pick: "Stone pick",
    Hammer: "Hammer",
    Pail: "Water pail",
    Plank: "Plank",
    Paper: "Paper",
    Charcoal: "Charcoal",
    Copper: "Copper",
    Tin: "Tin",
    Iron: "Iron",
    BronzeBlend: "Bronze blend",
    Bronze: "Bronze",
    Pipe: "Bronze pipe",
    CrushedCopper: "Crushed copper",
    CoalDust: "Coal dust",
    RedSample: "Mechanical sample",
    Firebrick: "Firebrick",
    Steel: "Steel",
    SteelPlate: "Steel plate",
    SteelRod: "Steel rod",
    CopperWire: "Copper wire",
    TinWire: "Tin wire",
    TinCable: "Tin cable",
    CopperCable: "Copper cable",
    Glass: "Glass",
    GlassPane: "Glass pane",
    Graphite: "Graphite",
    MagneticRod: "Magnetic rod",
    Resistor: "Resistor",
    Board: "Board",
    Circuit: "Basic circuit",
    Motor: "Motor",
    Piston: "Piston",
    Hull: "LV hull",
    Rotor: "Rotor",
    GreenSample: "Electrical sample",
    Belt: "Belt section",
    DrillHead: "Drill head",
    Coil: "Instrument coil"
});
menu!(LinkKind {
    Belt: "Belt",
    Water: "Water pipe",
    Steam: "Steam pipe",
    Power: "LV cable"
});
impl LinkKind {
    pub const ALL_SERVICES: &'static [Self] = &[Self::Water, Self::Steam, Self::Power, Self::Belt];
    pub const fn item(self) -> Item {
        [Item::Belt, Item::Pipe, Item::Pipe, Item::TinCable][self as usize]
    }
}
use Item::*;
use Study::*;
macro_rules! studies{
    ($($s:ident,$name:literal,$description:literal,$time:literal,[$($needs:ident),*],$bill:expr;)+)=>{
        menu!(Study{$($s:$name),+});
        impl Study{
            pub const fn cost(self)->Bill {
                const COSTS:&[Bill]=&[$($bill),+];
                COSTS[self as usize]
            }
            pub const fn seconds(self)->u32{[$($time),+][self as usize]}
            pub const fn requires(self)->&'static [Study]{match self{$($s=>&[$($needs),*]),+}}
            pub const fn unlocks(self)->&'static str{[$($description),+][self as usize]}
        }
    }
}
const DUAL: Bill = &[(RedSample, 4), (GreenSample, 4)];
studies! {
    BasicMechanics,"Basic Mechanics","Steam hammer and shore intake",15,[],&[(RedSample,2)];
    Metalworking,"Metalworking","Wiremill, cables and glass cutting",30,[BasicMechanics],&[(RedSample,4)];
    PrimitiveMetallurgy,"Primitive Metallurgy","Firebrick furnace, steel, rods and plates",
        45,[BasicMechanics],&[(RedSample,6)];
    ElectricalTheory,"Electrical Theory","Circuits, turbine, bender and electrical samples",60,
    [Metalworking,PrimitiveMetallurgy],&[(RedSample,8)];
    MaterialHandling,"Material Handling","Conveyors, junctions and automatic ports",60,[ElectricalTheory],DUAL;
    PoweredExtraction,"Powered Extraction","LV drill and drill heads",60,[MaterialHandling],DUAL;
    AutomatedAssembly,"Automated Assembly","LV assembler and instrument order",60,[MaterialHandling],DUAL;
}
macro_rules! jobs{
    ($($id:ident,$label:literal,$time:literal,$gate:expr,$result:expr,$ingredients:expr;)+)=>{
        menu!(Recipe{$($id:$label),+});
        impl Recipe{
            pub const fn inputs(self)->Bill {
                const BILLS:&[Bill]=&[$($ingredients),+];
                BILLS[self as usize]
            }
            pub const fn output(self)->(Item,u32) {
                const PRODUCTS:&[(Item,u32)]=&[$($result),+];
                PRODUCTS[self as usize]
            }
            pub const fn seconds(self)->u32 {
                const TIMES:&[u32]=&[$($time),+];
                TIMES[self as usize]
            }
            pub const fn unlock(self)->Option<Study> {
                const GATES:&[Option<Study>]=&[$($gate),+];
                GATES[self as usize]
            }
            pub const fn by_hand(self)->bool{(self as usize)<2}
            pub const fn craftable(self)->bool{self.seconds()==0}
        }
    }
}
const ELECTRIC: Option<Study> = Some(ElectricalTheory);
const METAL: Option<Study> = Some(Metalworking);
const STEEL: Option<Study> = Some(PrimitiveMetallurgy);
jobs! {
    Pick,"Stone pick",0,None,(Pick,1),&[(Stone,3),(Wood,2),(Fiber,1)];
    Hammer,"Wooden hammer",0,None,(Hammer,1),&[(Wood,2),(Fiber,1)];
    Plank,"Saw planks",0,None,(Plank,4),&[(Wood,1)];
    Paper,"Press paper",0,None,(Paper,2),&[(Wood,1)];
    Pail,"Water pail",0,None,(Pail,1),&[(Iron,3)];
    BronzeBlend,"Blend bronze",0,None,(BronzeBlend,4),&[(Copper,3),(Tin,1)];
    Pipe,"Bronze pipe",0,None,(Pipe,4),&[(Bronze,2)];
    RedSample,"Mechanical samples",0,None,(RedSample,4),&[(Bronze,1),(Paper,1),(CoalDust,1)];
    CopperCable,"Copper cable",0,METAL,(CopperCable,1),&[(CopperWire,1),(Resin,1)];
    TinCable,"Tin cable",0,METAL,(TinCable,1),&[(TinWire,1),(Resin,1)];
    GlassPane,"Cut glass",0,METAL,(GlassPane,2),&[(Glass,1)];
    Graphite,"Press graphite",0,ELECTRIC,(Graphite,4),&[(Coal,1)];
    MagneticRod,"Magnetic rod",0,ELECTRIC,(MagneticRod,1),&[(SteelRod,1),(Graphite,4)];
    Resistor,"Resistors",0,ELECTRIC,(Resistor,4),&[(CopperWire,2),(CoalDust,1),(Paper,1)];
    Board,"Board",0,ELECTRIC,(Board,1),&[(Plank,1),(CopperWire,2),(Resin,1)];
    Circuit,"Basic circuit",0,ELECTRIC,(Circuit,1),&[(Board,1),(Resistor,2),(CopperWire,2),(Graphite,2)];
    Motor,"Motor",0,ELECTRIC,(Motor,1),&[(CopperWire,4),(TinCable,2),(SteelRod,2),(MagneticRod,1)];
    Hull,"LV hull",0,ELECTRIC,(Hull,1),&[(SteelPlate,6),(TinCable,2),(Bronze,1)];
    Rotor,"Turbine rotor",0,ELECTRIC,(Rotor,1),&[(SteelPlate,4),(SteelRod,1)];
    Piston,"Piston",0,ELECTRIC,(Piston,1),&[(Iron,1),(Bronze,1),(Plank,1)];
    GreenSample,"Electrical samples",0,ELECTRIC,(GreenSample,4),
        &[(Circuit,1),(CopperCable,1),(SteelPlate,1),(GlassPane,1)];
    Belt,"Belt kit",0,Some(MaterialHandling),(Belt,8),&[(SteelPlate,1),(Plank,2),(Resin,1)];
    DrillHead,"Drill head",0,Some(PoweredExtraction),(DrillHead,1),&[(SteelPlate,2),(SteelRod,2)];
    Copper,"Smelt copper ore",5,None,(Copper,1),&[(RawCopper,1)];
    Tin,"Smelt tin",5,None,(Tin,1),&[(RawTin,1)];
    Iron,"Smelt iron",5,None,(Iron,1),&[(RawIron,1)];
    Bronze,"Cast bronze",5,None,(Bronze,1),&[(BronzeBlend,1)];
    SmeltCrushed,"Smelt crushed copper",5,None,(Copper,1),&[(CrushedCopper,1)];
    Glass,"Smelt glass",5,None,(Glass,1),&[(Sand,1)];
    Firebrick,"Fire clay",5,None,(Firebrick,1),&[(Clay,1)];
    Charcoal,"Char wood",5,None,(Charcoal,1),&[(Wood,1)];
    CrushedCopper,"Crush copper",10,None,(CrushedCopper,2),&[(RawCopper,1)];
    CoalDust,"Grind coal",10,None,(CoalDust,1),&[(Coal,1)];
    Steel,"Forge steel",30,STEEL,(Steel,1),&[(Iron,1),(Charcoal,1)];
    SteelPlate,"Hammer plate",10,Some(BasicMechanics),(SteelPlate,1),&[(Steel,1)];
    SteelRod,"Forge rods",10,STEEL,(SteelRod,2),&[(Steel,1)];
    CopperWire,"Draw copper",10,METAL,(CopperWire,2),&[(Copper,1)];
    TinWire,"Draw tin",10,METAL,(TinWire,2),&[(Tin,1)];
    PressPlate,"Press plate",10,ELECTRIC,(SteelPlate,1),&[(Steel,1)];
    Coil,"Instrument coil",10,Some(AutomatedAssembly),(Coil,1),&[(CopperWire,4),(SteelPlate,1)];
}
macro_rules! equipment{
    ($($k:ident,$label:literal,$study:expr,$cost:expr,[$($job:ident),*];)+)=>{
        menu!(StationKind{$($k:$label),+});
        impl StationKind{
            pub const fn cost(self)->Bill {
                const PRICES:&[Bill]=&[$($cost),+];
                PRICES[self as usize]
            }
            pub const fn recipes(self)->&'static [Recipe]{match self{$(Self::$k=>&[$(Recipe::$job),*]),+}}
            pub const fn unlock(self)->Option<Study>{[$($study),+][self as usize]}
            pub const fn upgrade_cost(self)->Bill{
                match self{Self::Boiler=>&[(Bronze,6)],Self::FirebrickFurnace=>&[(Firebrick,27),(Bronze,4)],_=>&[]}
            }
        }
    }
}
equipment! {
    Workbench,"Workbench",None,&[(Wood,4)],[Plank,Paper,Pail,BronzeBlend,Pipe,RedSample,CopperCable,TinCable,
    GlassPane,Graphite,MagneticRod,Resistor,Board,Circuit,Motor,Hull,Rotor,Piston,GreenSample,Belt,DrillHead];
    Hearth,"Hearth",None,&[(Stone,8)],[Copper,Tin,Iron,Bronze,SmeltCrushed,Glass,Firebrick,Charcoal];
    Boiler,"Boiler",None,&[(Stone,8),(Bronze,6)],[];
    Crusher,"Steam crusher",None,&[(Bronze,6),(Stone,2)],[CrushedCopper,CoalDust];
    ResearchBench,"Research bench",None,&[(Bronze,2),(Plank,4),(Paper,1),(Charcoal,1)],[];
    ForgeHammer,"Steam hammer",Some(BasicMechanics),&[(Bronze,4),(Iron,2),(Plank,2),(Pipe,1)],[SteelPlate,SteelRod];
    Wiremill,"Steam wiremill",METAL,&[(Bronze,6),(Copper,2),(Iron,1)],[CopperWire,TinWire];
    FirebrickFurnace,"Firebrick furnace",STEEL,&[(Stone,8),(Firebrick,27),(Bronze,4)],[Steel];
    Turbine,"LV turbine",ELECTRIC,&[(SteelPlate,2),(Motor,2),(Hull,1),(TinCable,2),(Circuit,1),(Rotor,1)],[];
    Bender,"LV bender",ELECTRIC,&[(SteelPlate,2),(Motor,2),(Hull,1),(TinCable,2),(Circuit,1),(Piston,1)],[PressPlate];
    Drill,"LV drill",Some(PoweredExtraction),&[(SteelPlate,8),(Circuit,2),(Motor,2),(DrillHead,1)],[];
    Assembler,"LV assembler",Some(AutomatedAssembly),&[(Hull,1),(Motor,2),(Piston,1),(Circuit,2)],
    [Coil,RedSample,GreenSample,Belt,Circuit,TinCable,CopperCable,Motor,DrillHead];
    Intake,"Shore intake",Some(BasicMechanics),&[(Bronze,2),(Plank,2)],[];
    Crate,"Storage crate",None,&[(Plank,4)],[];
    Splitter,"Belt splitter",Some(MaterialHandling),&[(Belt,2)],[];
    Merger,"Belt merger",Some(MaterialHandling),&[(Belt,2)],[];
}
