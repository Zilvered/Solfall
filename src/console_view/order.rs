//! The First Shift order and its replayable instrument trace.
use super::{Page, Stat};
use solfall_console::{Row, order};
use solfall_sim::{Factory, Id, Item, LinkKind, ORDER_SIZE};

pub(super) fn page(f: &Factory, id: Id) -> Result<Page, String> {
    let mut panel = order::panel(f, id)?;
    let p = &f.progress;
    let status = if p.complete {
        // Keep the reading and replay control together on the first page.
        panel.rows[1..].rotate_right(1);
        "Recorded"
    } else if p.ready_to_read() {
        "Ready to read"
    } else if !p.order_active {
        "Not started"
    } else if p.coils == ORDER_SIZE {
        "Awaiting records"
    } else if f.stations[&id].paused {
        "Paused"
    } else {
        "Awaiting coils"
    };
    let records = [
        p.automatic_copper,
        p.automatic_iron,
        p.shore_water,
        p.electric_plates > 0,
    ];
    let earned = records.iter().filter(|&&recorded| recorded).count();
    let incoming = f
        .links
        .iter()
        .filter(|link| link.kind == LinkKind::Belt && link.to == id)
        .flat_map(|link| &link.cargo)
        .filter(|cargo| cargo.item == Item::Coil)
        .count();
    Ok(Page {
        panel,
        stats: [
            Stat::new("Order", status),
            Stat::new("Line records", format!("{earned} / {}", records.len())),
            Stat::new("Coils in transit", incoming.to_string()),
        ],
    })
}

/// Only for an explicit second hint on the instrument order.
pub(super) fn diagram(row: &Row) -> Option<&'static str> {
    (row.item == Some(Item::Coil)).then_some(order::DIAGRAM)
}

/// Shape-preserving cubic interpolation keeps the dial moving through intermediate
/// samples and brings it to rest at each turnaround. Elapsed time is in seconds.
pub(super) fn needle(reading: order::Reading, elapsed: f32) -> f32 {
    let samples = reading.needle;
    let Some(last) = samples.len().checked_sub(1) else {
        return 0.;
    };
    let at = |i: usize| f32::from(samples[i].min(100)) / 100.;
    if last == 0 || elapsed.is_nan() {
        return at(0);
    }
    let cursor = elapsed.clamp(0., 4.) * last as f32 / 4.;
    let i = (cursor as usize).min(last - 1);
    let t = cursor - i as f32;
    let (a, b) = (at(i), at(i + 1));
    let slope = b - a;
    let tangent = |neighbor: f32| {
        if slope * neighbor > 0. {
            slope.signum() * slope.abs().min(neighbor.abs())
        } else {
            0.
        }
    };
    let start = tangent(a - at(i.saturating_sub(1)));
    let end = tangent(at((i + 2).min(last)) - b);
    let eased = t * t * (3. - 2. * t);
    let adjustment = t * (1. - t) * ((1. - t) * start - t * end);
    (a + eased * slope + adjustment).clamp(0., 1.)
}

#[cfg(test)]
mod tests {
    use super::*;
    use solfall_sim::{StationKind, Study, Tile};

    #[test]
    fn order_keeps_the_diagram_optional_and_the_trace_behind_the_first_read() {
        let mut f = Factory::default();
        let mut build = |kind: StationKind, x| {
            for &(item, count) in kind.cost() {
                f.inventory.add(item, count);
            }
            f.place(kind, Tile::new(x, 0, 0)).unwrap()
        };
        build(StationKind::Workbench, 0);
        let id = build(StationKind::ResearchBench, 1);
        f.progress.studies.extend(Study::ALL);
        f.start_order(id).unwrap();
        f.progress.coils = ORDER_SIZE;
        f.progress.automatic_copper = true;
        f.progress.automatic_iron = true;
        f.progress.electric_plates = 1;
        let pending = page(&f, id).unwrap();
        assert_eq!(pending.stats[0].value, "Awaiting records");
        assert_eq!(pending.stats[1].value, "3 / 4");
        let rows = &pending.panel.rows;
        assert_eq!(diagram(&rows[0]), Some(order::DIAGRAM));
        assert!(rows[1..].iter().all(|row| diagram(row).is_none()));
        assert!(rows.iter().all(|row| !row.detail.contains("drill")));
        f.progress.shore_water = true;
        let ready = page(&f, id).unwrap();
        assert_eq!(ready.stats[0].value, "Ready to read");
        assert!(order::reading(&f).is_none());
        f.read_trace(id).unwrap();
        let done = page(&f, id).unwrap();
        assert_eq!(done.panel.rows[0].buttons[0].label, "Read again");
        assert_eq!(done.panel.rows[1].label, "Solar reading 1");
        assert_eq!(f.progress.readings, 1);
    }

    #[test]
    fn four_second_sweep_interpolates_twice_without_overshoot() {
        let mut f = Factory::default();
        f.progress.complete = true;
        f.progress.readings = 1;
        let trace = order::reading(&f).unwrap();
        let points = trace.needle;
        assert_eq!(needle(trace, -1.), needle(trace, 0.));
        assert_eq!(needle(trace, 5.), needle(trace, 4.));
        let mut sweep = Vec::new();
        for (i, pair) in points.windows(2).enumerate() {
            let [a, b] = [pair[0], pair[1]].map(|v| f32::from(v) / 100.);
            for step in 0..40 {
                let time = (i as f32 + step as f32 / 40.) * 4. / (points.len() - 1) as f32;
                let v = needle(trace, time);
                if step == 0 {
                    assert!((v - a).abs() < 1e-5);
                }
                assert!((a.min(b) - 1e-5..=a.max(b) + 1e-5).contains(&v));
                sweep.push(v);
            }
        }
        let dips = sweep
            .windows(3)
            .filter(|p| p[0] > p[1] && p[1] < p[2])
            .count();
        assert_eq!(dips, 2);
    }
}
