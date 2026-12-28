use super::{Page, Stat};
use solfall_console::{
    Action,
    routing::{self, Command, RouteKey},
};
use solfall_sim::{Factory, Id};

pub(super) fn page(f: &Factory, id: Id, target: Option<Id>) -> Result<Page, String> {
    // The model puts the directed quote before all existing connections.
    let mut panel = routing::panel(f, id, target)?;
    if target.is_some() {
        panel.title = "Proposed route".into();
    }
    let (mut incoming, mut outgoing, mut cargo) = (0, 0, 0);
    for link in &f.links {
        if link.to == id {
            incoming += 1;
        } else if link.from == id {
            outgoing += 1;
        } else {
            continue;
        }
        cargo += link.cargo.len();
    }
    Ok(Page {
        panel,
        stats: [
            Stat::new("Incoming", incoming.to_string()),
            Stat::new("Outgoing", outgoing.to_string()),
            Stat::new("In transit", cargo.to_string()),
        ],
    })
}

/// Use the host's placement check here and again at commit. Its clearance
/// check must include reverse belts occupying the same straight span.
pub(super) fn restrict(page: &mut Page, mut check: impl FnMut(RouteKey) -> Result<(), String>) {
    for button in page.panel.rows.iter_mut().flat_map(|row| &mut row.buttons) {
        if button.disabled.is_none()
            && let Action::Routing(Command::Connect(key)) = button.action
        {
            button.disabled = check(key).err();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use solfall_sim::{HZ, Item, LinkKind, StationKind, Study, Tile};

    fn crates() -> (Factory, Id, Id) {
        let mut f = Factory::default();
        for &item in Item::ALL {
            f.inventory.add(item, 100);
        }
        f.progress.studies.extend(Study::ALL);
        let a = f
            .place(StationKind::IndustrialCrate, Tile::default())
            .unwrap();
        let b = f
            .place(StationKind::IndustrialCrate, Tile::new(3, 0, 0))
            .unwrap();
        (f, a, b)
    }

    #[test]
    fn conveyor_construction_requires_a_tool_but_clearance_never_blocks_removal() {
        let (mut f, a, b) = crates();
        f.connect(a, b, LinkKind::Belt).unwrap();
        f.insert(a, Item::Iron, 1).unwrap();
        for _ in 0..2 * HZ {
            f.tick();
        }
        let mut p = page(&f, b, Some(a)).unwrap();
        assert_eq!(p.stats[0].value, "1");
        assert_eq!(p.stats[1].value, "0");
        assert_eq!(p.stats[2].value, "1");
        restrict(&mut p, |_| panic!("No new belts in the route panel"));
        let mut buttons = p.panel.rows.iter().flat_map(|r| &r.buttons);
        let removal = buttons.next().unwrap();
        assert!(buttons.next().is_none());
        assert!(removal.disabled.is_none());
        let Action::Routing(Command::Disconnect(key)) = removal.action else {
            panic!("expected the existing incoming belt");
        };
        assert_eq!((key.from, key.to), (a, b));
    }

    #[test]
    fn shortage_keeps_its_reason_without_a_geometry_query() {
        let mut f = Factory::default();
        for &item in Item::ALL {
            f.inventory.add(item, 100);
        }
        f.progress.studies.extend(Study::ALL);
        f.place(StationKind::Workbench, Tile::new(-1, 0, 0))
            .unwrap();
        let a = f.place(StationKind::Intake, Tile::default()).unwrap();
        let b = f.place(StationKind::Boiler, Tile::new(3, 0, 0)).unwrap();
        f.inventory.take(Item::Pipe, 99);
        let mut p = page(&f, a, Some(b)).unwrap();
        restrict(&mut p, |_| panic!("unaffordable quote"));
        assert!(
            p.panel.rows[0].buttons[0]
                .disabled
                .as_deref()
                .unwrap()
                .contains("2 short")
        );
    }
}
