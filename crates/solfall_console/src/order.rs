//! First Shift instrument order. Deliveries and production evidence live in the factory.
use crate::{Button, Panel, Row, bench};
use solfall_sim::{Factory, Id, Item, ORDER_SIZE, Recipe, Study};
use std::fmt::Write;

const FIELD_NOTE: &str =
    "I need six matching coils. If I walk out of the workshop, will another one arrive?";

/// Second opt-in hint. The panel's coil row carries the first clue.
pub const DIAGRAM: &str = "Copper drill → LV furnace → wire assembler\n\
    Iron drill → LV iron and steel furnaces → bender\n\
    Belt wire and plates → coil assembler → research bench";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    StartOrder(Id),
    ReadTrace(Id),
}

pub fn apply(factory: &mut Factory, command: Command) -> Result<(), String> {
    match command {
        Command::StartOrder(id) => factory.start_order(id),
        Command::ReadTrace(id) => factory.read_trace(id),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Reading {
    pub number: u32,
    /// Evenly spaced needle positions on the dial (0–100), in display units.
    pub needle: &'static [u8],
    pub journal: &'static str,
}

/// Reopening an existing reading does not take another measurement.
pub fn reading(factory: &Factory) -> Option<Reading> {
    factory.progress.complete.then_some(Reading {
        number: factory.progress.readings,
        needle: &[78, 78, 78, 71, 44, 69, 78, 78, 72, 49, 70, 78, 78],
        journal: "The line held steady. The light outside didn't.",
    })
}

fn coil_hint() -> String {
    let mut hint = String::with_capacity(144);
    for &(item, n) in Recipe::Coil.inputs() {
        if !hint.is_empty() {
            hint.push_str(" · ");
        }
        write!(hint, "{n} × {}", item.name()).expect("writing to a String cannot fail");
    }
    hint.push_str(" per coil. Belts feed both ingredients into the assembler and carry each coil to the bench.");
    hint
}

pub fn panel(factory: &Factory, id: Id) -> Result<Panel, String> {
    if factory.is_demo() {
        return Err(solfall_sim::DEMO_LIMIT.into());
    }
    let station = bench(factory, id)?;
    let p = &factory.progress;
    let evidence = [
        (
            "Automatic copper delivery",
            p.automatic_copper,
            "A belt carries drilled copper ore into a production machine.",
        ),
        (
            "Automatic iron delivery",
            p.automatic_iron,
            "A belt carries drilled iron ore into a production machine.",
        ),
        (
            "Shore intake supply",
            p.shore_water,
            "A boiler draws water from a shore intake.",
        ),
        (
            "Electric plate",
            p.electric_plates > 0,
            "An LV bender presses a steel ingot into a plate.",
        ),
    ];
    let last = reading(factory);
    let mut view = match last {
        Some(trace) => Panel::new("First Shift complete", trace.journal),
        None => Panel::new("The First Shift", FIELD_NOTE),
    };
    let action = if !p.order_active {
        let study = Study::AutomatedAssembly;
        Button::new(
            "Start order",
            Command::StartOrder(id),
            p.researched(study)
                .then_some(())
                .ok_or_else(|| format!("Requires {}", study.name())),
        )
    } else {
        let label = if p.complete {
            "Read again"
        } else {
            "Read trace"
        };
        let available = if p.ready_to_read() {
            Ok(())
        } else if p.coils < ORDER_SIZE && station.paused {
            Err("Delivery paused".into())
        } else if p.coils < ORDER_SIZE {
            Err(format!(
                "Waiting for coil {} of {ORDER_SIZE} by belt",
                p.coils + 1
            ))
        } else {
            let missing = evidence
                .iter()
                .find_map(|&(label, earned, _)| (!earned).then_some(label))
                .unwrap_or("Reading");
            Err(format!("{missing} pending"))
        };
        Button::new(label, Command::ReadTrace(id), available)
    };

    let mut delivery = format!("{} / {ORDER_SIZE} received", p.coils);
    if p.order_active && p.coils < ORDER_SIZE && station.paused {
        delivery.push_str(" · Bench paused");
    }
    view.rows.push(
        Row::new("Instrument coils", delivery)
            .item(Item::Coil)
            .progress(p.coils as f32 / ORDER_SIZE as f32)
            .button(action)
            .hint(coil_hint()),
    );
    for (label, earned, hint) in evidence {
        let row = if earned {
            Row::new(label, "Recorded")
        } else {
            Row::new(label, "Pending").hint(hint)
        };
        view.rows.push(row);
    }
    if let Some(trace) = last {
        view.rows.push(Row::new(
            format!("Solar reading {}", trace.number),
            "The needle dipped twice and returned to baseline.",
        ));
    }
    Ok(view)
}

#[cfg(test)]
mod tests {
    use super::*;
    use solfall_sim::{StationKind, Tile};

    fn workshop() -> (Factory, Id) {
        let mut f = Factory::default();
        let mut place = |kind: StationKind, x| {
            for &(item, count) in kind.cost() {
                f.inventory.add(item, count);
            }
            f.place(kind, Tile::new(x, 0, 0)).unwrap()
        };
        place(StationKind::Workbench, 0);
        let id = place(StationKind::ResearchBench, 1);
        (f, id)
    }

    #[test]
    fn clues_stay_optional_and_a_removed_bench_cannot_start_an_order() {
        let (mut f, id) = workshop();
        let locked = panel(&f, id).unwrap();
        let delivery = &locked.rows[0];
        assert!(delivery.buttons[0].disabled.is_some());
        assert!(delivery.costs.is_empty());
        assert!(!delivery.detail.contains("Copper wire"));
        assert!(
            delivery
                .hint
                .as_deref()
                .unwrap()
                .contains("4 × Copper wire")
        );
        assert!(apply(&mut f, Command::StartOrder(id)).is_err());
        f.progress.studies.insert(Study::AutomatedAssembly);
        assert!(panel(&f, id).unwrap().rows[0].buttons[0].disabled.is_none());
        f.dismantle(id).unwrap();
        assert!(panel(&f, id).is_err());
        assert!(apply(&mut f, Command::StartOrder(id)).is_err());
        assert!(!f.progress.order_active);
    }

    #[test]
    fn six_coils_still_need_proofs_and_replaying_can_never_spend_more() {
        let (mut f, id) = workshop();
        f.progress.studies.extend(Study::ALL);
        f.progress.electric_plates = 1;
        f.progress.automatic_copper = true;
        f.progress.automatic_iron = true;
        apply(&mut f, Command::StartOrder(id)).unwrap();
        f.progress.coils = ORDER_SIZE - 1;
        let almost = panel(&f, id).unwrap();
        assert_eq!(almost.rows[0].progress, Some(5. / 6.));
        f.progress.coils = ORDER_SIZE;
        let missing = panel(&f, id).unwrap();
        assert_eq!(
            missing.rows[0].buttons[0].disabled.as_deref(),
            Some("Shore intake supply pending")
        );
        let shore = missing
            .rows
            .iter()
            .find(|row| row.label == "Shore intake supply")
            .unwrap();
        assert_eq!(shore.detail, "Pending");
        assert!(shore.hint.as_deref().unwrap().contains("boiler"));
        assert!(apply(&mut f, Command::ReadTrace(id)).is_err());
        f.progress.shore_water = true;
        assert!(reading(&f).is_none());
        assert!(panel(&f, id).unwrap().rows[0].buttons[0].disabled.is_none());
        apply(&mut f, Command::ReadTrace(id)).unwrap();
        let first = reading(&f).unwrap();
        assert_eq!(first.number, 1);
        assert_eq!(
            first
                .needle
                .windows(3)
                .filter(|p| p[0] > p[1] && p[1] < p[2])
                .count(),
            2
        );
        let finished = panel(&f, id).unwrap();
        assert_eq!(finished.title, "First Shift complete");
        assert_eq!(finished.subtitle, first.journal);
        assert_eq!(finished.rows[0].buttons[0].label, "Read again");
        assert_eq!(reading(&f), Some(first));
        apply(&mut f, Command::ReadTrace(id)).unwrap();
        assert_eq!(reading(&f).unwrap().number, 2);
        assert_eq!(f.progress.coils, ORDER_SIZE);
    }
}
