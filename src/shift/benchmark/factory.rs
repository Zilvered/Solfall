use solfall_sim::{Factory, HZ, Item::*, LinkKind, Recipe, StationKind::*, Study, Tile};

pub(super) fn powered(count: u32) -> Factory {
    let mut f = Factory::default();
    f.progress.copper_trial = true;
    f.progress.electric_plates = 1;
    f.progress.studies.extend(Study::ALL);
    for &item in solfall_sim::Item::ALL {
        f.inventory.add(item, 500000);
    }
    f.place(Workbench, Tile::new(-130, 0, -130)).unwrap();
    let mut boilers = vec![];
    let columns = match count {
        50 => 5,
        250 => 10,
        1000 => 20,
        5000 => 40,
        _ => unreachable!(),
    };
    let rows = count as i32 / 5 / columns;
    for i in 0..count as i32 / 5 {
        let x = (i % columns) * 6 - columns * 3 + 1;
        let z = (i / columns) * 6 - rows * 3 + 1;
        let mut b = vec![];
        for j in 0..3 {
            let id = f.place(Boiler, Tile::new(x + j, 0, z)).unwrap();
            f.insert(id, Water, 4).unwrap();
            f.insert(id, Coal, 4).unwrap();
            b.push(id);
        }
        boilers.push((x, z, b));
    }
    for _ in 0..120 * HZ {
        f.tick();
    }
    for (x, z, b) in boilers {
        let mut p = |k, dx, dz| f.place(k, Tile::new(x + dx, 0, z + dz)).unwrap();
        let t = p(Turbine, 1, 1);
        let u = p(Turbine, 2, 1);
        let h = p(Hearth, 0, 2);
        let w = p(Wiremill, 1, 2);
        let s = p(FirebrickFurnace, 0, 3);
        let d = p(Bender, 1, 3);
        let a = p(Assembler, 2, 2);
        let c = p(Crate, 3, 2);
        for (id, r) in [
            (h, Recipe::Copper),
            (w, Recipe::CopperWire),
            (s, Recipe::Steel),
            (d, Recipe::PressPlate),
            (a, Recipe::Coil),
        ] {
            f.select(id, r).unwrap();
        }
        for (id, item, n) in [
            (h, RawCopper, 20),
            (h, Coal, 4),
            (w, Copper, 1),
            (s, Iron, 4),
            (s, Charcoal, 4),
            (d, Steel, 6),
            (a, CopperWire, 18),
            (a, SteelPlate, 2),
        ] {
            f.insert(id, item, n).unwrap();
        }
        for (l, r) in [(b[0], w), (b[1], t), (b[2], u)] {
            f.connect(l, r, LinkKind::Steam).unwrap();
        }
        for (l, r) in [(t, d), (u, a)] {
            f.connect(l, r, LinkKind::Power).unwrap();
        }
        for (l, r) in [(h, w), (w, a), (s, d), (d, a), (a, c)] {
            f.connect(l, r, LinkKind::Belt).unwrap();
        }
    }
    // The first steel delivery must reach a belt even in the shortest stage.
    for _ in 0..110 {
        f.tick();
    }
    f.validate().unwrap();
    f
}
