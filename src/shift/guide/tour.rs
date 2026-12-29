//! The two tabs follow the workshop aisles. Use IDs from the live save, so
//! machines the player adds or moves can also be inspected and tracked.
use super::{Chapter, Destination, Entry, Field};
use solfall_sim::{LinkKind, StationKind, StationKind::*};

type Stop = (StationKind, &'static str, &'static str);

const WORKSHOP: &[Stop] = &[
    (
        Workbench,
        "Right-click the Workbench. Try crafting a stone pick with the supplies in your pack.",
        "Follow the row to the Mechanical and Engineering benches. The wooden crate at the end holds refills.",
    ),
    (
        MechanicalBench,
        "Try crafting a Bronze gear. The Mechanical bench makes parts for steam machines.",
        "Use bronze for gears and pipes. Combine wire and resin to make cable for the electric lines.",
    ),
    (
        EngineeringBench,
        "Choose Basic circuit to assemble a board, resistors, copper wire and graphite.",
        "The same bench makes motors, hulls and drill heads. Try a drill head with steel plates and rods.",
    ),
    (
        Crate,
        "Shift-click a stack to move it between the crate and your pack.",
        "The wooden crate is for hand storage. Look for metal shutters on industrial storage to use belts.",
    ),
    (
        Hearth,
        "Take the copper from the output slot. The Hearth burns coal to smelt crushed ore.",
        "Across the aisle, the crusher makes two pieces per ore. Bring those pieces here by hand.",
    ),
    (
        FirebrickFurnace,
        "Watch iron and charcoal turn into steel. Take an ingot to the steam hammer.",
        "Charcoal is an ingredient here. The furnace takes 30 seconds per ingot and has no belt ports.",
    ),
    (
        Intake,
        "Find the pump at the river. Follow its low turquoise water pipe to a boiler.",
        "The pump fills the tank automatically. A full tank stops drawing water until the boiler uses some.",
    ),
    (
        Boiler,
        "Inspect fuel and water, then follow the copper steam pipe to the machine it drives.",
        "The boilers are already hot. Try pausing one with P, check its machine, then press P again.",
    ),
    (
        Crusher,
        "Open Crush copper. One ore makes two crushed pieces. Smelt both in the Hearth.",
        "Collect the output by hand. To change ores, let the current batch finish and return spare inputs.",
    ),
    (
        ForgeHammer,
        "Watch the ram press steel ingots into plates. Use these plates for LV parts.",
        "The steam hammer takes steel by hand. Compare it with the belt-fed LV bender in Industry.",
    ),
    (
        Wiremill,
        "Follow one copper ingot through the rollers. Each batch gives two copper wire.",
        "Take the wire to the Mechanical bench to make cable, or the Engineering bench to make circuits.",
    ),
];

const INDUSTRY: &[Stop] = &[
    (
        IndustrialCrate,
        "Start at the steel supply. Follow the yellow arrows through the two split belt lanes.",
        "The second store collects finished plates. Use Left and Right to switch between these machines.",
    ),
    (
        Splitter,
        "Watch steel take alternating paths. Both lanes carry the same item to the merger.",
        "If one lane fills up, the splitter can keep sending material down the other open lane.",
    ),
    (
        BeltPost,
        "Look for a turning post where the conveyor changes direction. Follow the arrows.",
        "A post passes items along. It can wait with one item if the next conveyor is full.",
    ),
    (
        Merger,
        "Follow both incoming lanes to the single belt that feeds the LV bender.",
        "The merger takes turns between available inputs. The press sets the pace once its buffer fills.",
    ),
    (
        Bender,
        "Watch steel enter the rollers and a finished plate travel to industrial storage.",
        "Follow the yellow cable to the turbine. A second bender supplies plates for instrument coils.",
    ),
    (
        Turbine,
        "Steam turns the rotor. The yellow terminals distribute LV power to the machines.",
        "The northern turbines share power among several machines. Waiting for a turn is normal.",
    ),
    (
        Drill,
        "Watch the auger extract ore. The belt under the collar leads to a furnace.",
        "Low seams run out. Deep deposits with a central spire are infinite. Both need LV power to drill.",
    ),
    (
        ElectricFurnace,
        "Follow the ore through a powered furnace. Its output goes directly onto a belt.",
        "On the iron line, a second furnace combines iron with charcoal to make steel for the bender.",
    ),
    (
        Assembler,
        "One assembler draws copper wire. The other winds four wire and a plate into a coil.",
        "Use Left and Right to compare jobs. Follow the finished coils to the research bench.",
    ),
    (
        ResearchBench,
        "Open the Order tab to check deliveries. At six coils, choose Read trace.",
        "All studies are unlocked for the tour. The two lines feed this order without taking your items.",
    ),
];

pub(super) fn entries(field: &Field, chapter: Chapter) -> Vec<Entry> {
    let stops = match chapter {
        Chapter::Workshop => WORKSHOP,
        Chapter::Industry => INDUSTRY,
    };
    let stations = &field.works.factory.stations;
    stops
        .iter()
        .map(|&(kind, action, detail)| Entry {
            title: kind.name(),
            action: action.into(),
            detail: detail.into(),
            costs: vec![],
            targets: stations
                .values()
                .filter(|s| s.kind == kind)
                .map(|s| Destination::Unit(s.id))
                .collect(),
            done: false,
        })
        .collect()
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Card {
    pub(super) title: String,
    pub(super) status: String,
    pub(super) flow: String,
}

pub(super) fn card(field: &Field, target: Option<Destination>) -> Card {
    let f = &field.works.factory;
    let station = target.and_then(|d| match d {
        Destination::Unit(id) => f.stations.get(&id),
        _ => None,
    });
    let Some(s) = station else {
        return Card {
            title: "No station placed".into(),
            status: "Rebuild it with B or start a fresh tour.".into(),
            ..Default::default()
        };
    };
    let title = match s.recipe {
        Some(job) => format!(
            "LIVE    /    {}    /    {} #{}",
            job.name(),
            s.kind.name(),
            s.id
        ),
        None => format!("LIVE    /    {} #{}", s.kind.name(), s.id),
    };
    let status = f.status(s.id);
    let flow = if let Some((item, solfall_sim::INFINITE_RESERVE)) = s.deposit {
        format!("{}  ·  Infinite     Mined  ·  {}", item.name(), s.produced)
    } else if let Some((item, remaining)) = s.deposit {
        format!(
            "{} remaining  ·  {remaining}     Mined  ·  {}",
            item.name(),
            s.produced
        )
    } else if s.kind.is_bench() {
        format!(
            "{} recipes  ·  Right-click to browse and craft",
            s.kind.recipes().len()
        )
    } else if s.kind.storage() {
        format!(
            "{} items in storage",
            s.output.iter().map(|(_, n)| u64::from(n)).sum::<u64>()
        )
    } else if let Some(job) = s.recipe {
        let (item, _) = job.output();
        format!(
            "Total made  ·  {}     {} in output  ·  {}",
            s.produced,
            item.name(),
            s.output.get(item)
        )
    } else {
        let mut incoming = 0;
        let mut outgoing = 0;
        let mut delivered = 0_u64;
        for link in &f.links {
            if link.to == s.id {
                incoming += 1;
            }
            if link.from == s.id {
                outgoing += 1;
                if link.kind == LinkKind::Belt {
                    delivered = delivered.saturating_add(link.transfers);
                }
            }
        }
        if s.kind.can_send(LinkKind::Belt) {
            format!("Inputs  {incoming}     Outputs  {outgoing}     Items sent  {delivered}")
        } else {
            format!("Incoming lines  {incoming}     Outgoing lines  {outgoing}")
        }
    };
    Card {
        title,
        status,
        flow,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn changing_jobs_does_not_relabel_previous_output() {
        let (mut field, _, _) = crate::shift::tour::build().unwrap();
        let f = &mut field.works.factory;
        let s = f.stations.values().find(|s| s.kind == Crusher).unwrap();
        let (id, made) = (s.id, s.produced);
        assert!(made > 0);
        f.unload(id).unwrap();
        f.select(id, solfall_sim::Recipe::CrushedTin).unwrap();
        let info = card(&field, Some(Destination::Unit(id)));
        assert_eq!(
            info.flow,
            format!("Total made  ·  {made}     Crushed tin in output  ·  0")
        );
    }

    #[test]
    fn every_machine_has_a_stop_and_a_live_target() {
        let (field, _, _) = crate::shift::tour::build().unwrap();
        let mut kinds = Vec::new();
        for chapter in [Chapter::Workshop, Chapter::Industry] {
            let pages = entries(&field, chapter);
            assert!(pages.len() <= 12);
            for page in pages {
                assert!(!page.targets.is_empty(), "{}", page.title);
                for dest in &page.targets {
                    let Destination::Unit(id) = *dest else {
                        panic!()
                    };
                    assert_eq!(field.works.factory.stations[&id].kind.name(), page.title);
                    assert!(!card(&field, Some(*dest)).status.is_empty());
                }
                kinds.push(page.title);
            }
        }
        assert_eq!(kinds.len(), StationKind::ALL.len());
        for kind in StationKind::ALL {
            assert!(kinds.contains(&kind.name()));
        }
    }
}
