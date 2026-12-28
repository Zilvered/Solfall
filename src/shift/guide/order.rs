//! The guide can see machine buffers and belt cargo, but only the simulation
//! knows which items qualify. A coil counts when the bench records delivery.
use super::*;
use Destination::{Resource, Station, Unit};
use solfall_sim::{
    Factory, LinkKind, ORDER_SIZE, Recipe, Station as Machine, StationKind::*, Study,
};

pub(super) fn entries(f: &Factory) -> [Entry; 4] {
    let p = &f.progress;
    let bench = f.stations.values().find(|s| s.kind == ResearchBench);
    let targets = stations(f, &[ResearchBench]);
    let start = Entry {
        title: "Start coil order",
        action: if p.order_active {
            "The research bench accepted the six-coil order."
        } else if bench.is_none() {
            "Build a research bench near the coil line."
        } else if !p.researched(Study::AutomatedAssembly) {
            "Right-click the bench · Click 4 Research · Finish Automated Assembly."
        } else {
            "Right-click the research bench · Click 5 Order · Choose Start order."
        }
        .into(),
        detail: "The bench records deliveries. Factory checks also count before you start.".into(),
        done: p.order_active,
        costs: vec![],
        targets: targets.clone(),
    };
    let reading = Entry {
        title: "Take the reading",
        action: if p.complete {
            "Reading recorded. Open the Order tab to review it."
        } else if bench.is_none() {
            "Build a research bench for the instrument."
        } else if p.ready_to_read() {
            "Click 5 Order at the bench · Select Read trace and press Enter."
        } else {
            p.order_hint()
        }
        .into(),
        detail: format!(
            "{} / {ORDER_SIZE} coils received · Order shows the four factory checks.",
            p.coils
        ),
        done: p.complete,
        costs: vec![],
        targets,
    };
    [start, checks(f), delivery(f, bench), reading]
}

fn stations(f: &Factory, kinds: &[StationKind]) -> Vec<Destination> {
    kinds
        .iter()
        .copied()
        .filter(|&kind| f.stations.values().any(|s| s.kind == kind))
        .map(Station)
        .collect()
}

fn checks(f: &Factory) -> Entry {
    let p = &f.progress;
    let records = [
        p.electric_plates > 0,
        p.shore_water,
        p.automatic_copper,
        p.automatic_iron,
    ];
    let count = records.iter().filter(|&&done| done).count();
    let (action, targets) = if p.electric_plates == 0 {
        (
            "Press a steel ingot into a plate with a powered LV bender.".into(),
            stations(f, &[Bender, Turbine, ResearchBench]),
        )
    } else if !p.shore_water {
        if let Some(pipe) = f.links.iter().find(|l| l.kind == LinkKind::Water) {
            (
                format!(
                    "Intake · {}. Water must enter the boiler.",
                    f.status(pipe.from)
                ),
                vec![Unit(pipe.from), Unit(pipe.to)],
            )
        } else {
            let mut targets = stations(f, &[Intake, Boiler]);
            if !targets.contains(&Station(Intake)) {
                targets.insert(0, Resource(Item::Water));
            }
            (
                "Pipe a shore intake to a boiler with room for water.".into(),
                targets,
            )
        }
    } else if count == records.len() {
        (
            "All four checks recorded. Review them at the research bench.".into(),
            stations(f, &[ResearchBench]),
        )
    } else if !p.researched(Study::PoweredExtraction) {
        (
            "Research Powered Extraction to unlock LV drills.".into(),
            stations(f, &[ResearchBench]),
        )
    } else {
        let ore = if !p.automatic_copper {
            Item::RawCopper
        } else {
            Item::RawIron
        };
        ore_route(f, ore)
    };
    Entry {
        title: "Factory checks",
        action,
        detail: format!(
            "{count}/4 recorded · Electric plate, shore water, drilled copper and drilled iron."
        ),
        done: count == records.len(),
        costs: vec![],
        targets,
    }
}

fn ore_route(f: &Factory, ore: Item) -> (String, Vec<Destination>) {
    let mut targets = stations(f, &[Turbine, Crusher, Hearth]);
    if ore == Item::RawIron {
        targets.retain(|t| *t != Station(Crusher));
    }
    let name = ore.name();
    // The last load can still be on the belt after the seam runs out.
    if let Some(link) = f
        .links
        .iter()
        .find(|l| l.cargo.iter().any(|c| c.item == ore) && f.stations[&l.from].kind == Drill)
    {
        return (
            format!("{name} on a belt · Check the inlet. Keep it belted to a machine."),
            vec![Unit(link.to), Unit(link.from)],
        );
    }
    let drill = f
        .stations
        .values()
        .filter(|s| s.kind == Drill)
        .filter(|s| {
            s.deposit
                .is_some_and(|(i, n)| i == ore && (n > 0 || s.output.get(i) > 0))
        })
        .max_by_key(|s| (s.output.get(ore) > 0, s.running, !s.paused));
    let action = if let Some(s) = drill {
        targets.insert(0, Unit(s.id));
        if s.paused {
            format!("{name} · Press P to resume the LV drill.")
        } else if let Some(link) = f
            .links
            .iter()
            .find(|l| l.kind == LinkKind::Belt && l.from == s.id)
        {
            if s.output.get(ore) > 0 {
                return (
                    format!("{name} ready · Check the receiving inlet for a pause or full buffer."),
                    vec![Unit(link.to), Unit(s.id)],
                );
            }
            format!("{name} · {}. Output belt connected.", f.status(s.id))
        } else if s.output.get(ore) > 0 {
            format!("{name} ready · X at the drill, then E at a hearth to belt it in.")
        } else {
            format!(
                "{name} · {}. Belt the drill output to a hearth.",
                f.status(s.id)
            )
        }
    } else {
        targets.insert(0, Resource(ore));
        format!("{name} · Power a drill on the seam and belt its output to a hearth.")
    };
    (action, targets)
}

fn delivery(f: &Factory, bench: Option<&Machine>) -> Entry {
    let p = &f.progress;
    let mut entry = Entry {
        title: "Deliver six coils",
        action: String::new(),
        detail: "Belt both ingredients into the assembler and belt coils to the bench.".into(),
        done: p.coils == ORDER_SIZE,
        costs: vec![Cost {
            item: Item::Coil,
            have: p.coils,
            need: ORDER_SIZE,
        }],
        targets: stations(f, &[ResearchBench]),
    };
    let action = if entry.done {
        "The research bench has recorded every delivery.".into()
    } else if bench.is_none() {
        "Build a research bench to receive the coils.".into()
    } else if !p.order_active {
        "Start the coil order at the research bench.".into()
    } else if bench.is_some_and(|s| s.paused) {
        "P at the research bench · Resume deliveries.".into()
    } else if let Some(link) = f.links.iter().find(|l| {
        bench.is_some_and(|s| l.to == s.id) && l.cargo.iter().any(|c| c.item == Item::Coil)
    }) {
        entry.targets.push(Unit(link.from));
        "Coil on the final belt · Only accepted deliveries count.".into()
    } else if let Some(s) = f
        .stations
        .values()
        .filter(|s| {
            s.kind == Assembler && (s.recipe == Some(Recipe::Coil) || s.output.get(Item::Coil) > 0)
        })
        .max_by_key(|s| {
            (
                s.running && s.recipe == Some(Recipe::Coil),
                s.output.get(Item::Coil),
                !s.paused,
            )
        })
    {
        entry.targets.insert(0, Unit(s.id));
        if s.recipe == Some(Recipe::Coil) {
            entry
                .costs
                .extend(Recipe::Coil.inputs().iter().map(|&(item, need)| Cost {
                    item,
                    have: s.input.get(item),
                    need,
                }));
        }
        if s.paused {
            "P at the LV assembler · Resume production.".into()
        } else if s.output.get(Item::Coil) > 0 {
            "Check the output belt. Hand-fed batches cannot fill the order.".into()
        } else if s.running {
            format!(
                "Assembling · {:.0}% complete. Keep the output belt clear.",
                s.fraction() * 100.
            )
        } else {
            format!("LV assembler · {}. Check both input belts.", f.status(s.id))
        }
    } else if f.stations.values().any(|s| s.kind == Assembler) {
        entry.targets.insert(0, Station(Assembler));
        "Between batches, use [ ] at the LV assembler to select Instrument coil.".into()
    } else {
        entry.targets = stations(f, &[ResearchBench, Turbine]);
        "Build an LV assembler and power it from an LV turbine.".into()
    };
    entry.action = format!("{}/{ORDER_SIZE} · {action}", p.coils);
    entry
}

#[cfg(test)]
mod tests;
