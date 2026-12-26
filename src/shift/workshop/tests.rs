use super::*;
use solfall_sim::{HZ, Tile};

fn input(key: KeyCode) -> ButtonInput<KeyCode> {
    let mut keys = ButtonInput::default();
    keys.press(key);
    keys
}

#[test]
fn placement_keeps_reset_clear_and_never_spends_on_rejection() {
    let mut valley = Valley::new(0);
    let mut field = Field::default();
    let mut player = Player::in_valley();
    player.motion.feet = Vec3::X * 4.;
    field.works.factory.inventory.add(Item::Wood, 4);
    let area = Area {
        feet: player.motion.feet,
        ground: &ground,
        blocked: &blocks_spawn,
    };
    let mut plant = Plant::default();
    field.workshop.placing = true;
    let confirm = input(KeyCode::KeyE);
    field.build_station(&confirm, valley::SPAWN, &mut valley, area, &mut plant);
    assert!(field.works.factory.stations.is_empty());
    assert_eq!(field.works.factory.inventory.get(Item::Wood), 4);
    assert!(field.message.contains("blocks"));
    field.build_station(&confirm, Vec3::X * 2., &mut valley, area, &mut plant);
    assert_eq!(field.works.factory.stations.len(), 1);
    let reset = Area {
        feet: valley::SPAWN,
        ..area
    };
    field.works.validate(&mut valley, reset).unwrap();
}

#[test]
fn studying_assembly_first_still_allows_extraction_before_the_order() {
    let mut field = Field::default();
    let f = &mut field.works.factory;
    for kind in [Kind::Workbench, Kind::ResearchBench] {
        for &(item, n) in kind.cost() {
            f.inventory.add(item, n);
        }
    }
    f.place(Kind::Workbench, Tile::new(1, 0, 1)).unwrap();
    let id = f.place(Kind::ResearchBench, Tile::new(2, 0, 1)).unwrap();
    let study = Study::PoweredExtraction;
    f.progress.copper_trial = true;
    f.progress.electric_plates = 1;
    f.progress
        .studies
        .extend(Study::ALL.iter().copied().filter(|s| *s != study));
    for &(item, n) in study.cost() {
        f.inventory.add(item, n);
        f.insert(id, item, n).unwrap();
    }
    let previous = input(KeyCode::BracketLeft);
    field.operate(id, &previous).unwrap();
    field.operate(id, &previous).unwrap();
    let begin = input(KeyCode::KeyV);
    field.operate(id, &begin).unwrap();
    let f = &mut field.works.factory;
    assert!(!f.progress.order_active);
    assert_eq!(f.stations[&id].study, Some(study));
    for _ in 0..study.seconds() * HZ {
        f.tick();
    }
    assert!(f.progress.researched(study));
    field.operate(id, &begin).unwrap();
    assert!(field.works.factory.progress.order_active);
}
