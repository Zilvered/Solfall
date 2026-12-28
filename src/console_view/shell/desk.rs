//! A stable study list alongside the available sample wells.
use super::*;
use crate::console_view::research::{next, ready};
use solfall_sim::Study;

fn action(s: &Screen, row: usize, column: usize, rect: [f32; 4]) -> Cell {
    let b = &s.rows()[row].buttons[column];
    let focused = (s.row, s.column) == (row, column);
    let mut cell = button(rect, &b.label, Control::Press(row, column), focused);
    if b.disabled.is_some() {
        cell.fill = DARK;
        cell.color = if focused { GOLD } else { PALE };
    }
    cell
}

pub(super) fn draw(s: &Screen, put: &mut impl FnMut(Cell)) {
    let selected = s.study.expect("Research tab has a study selection");
    let recommended = next(s.rows());
    put(text(
        [36., 143., 305., 25.],
        "CHOOSE A STUDY",
        16.,
        PALE,
        true,
    ));
    put(text([338., 143., 118., 25.], "STATUS", 16., PALE, true));
    for (index, study) in s.studies.iter().enumerate() {
        let r = s.first_study() + index;
        let row = &s.rows()[r];
        let y = 176. + 64. * index as f32;
        let chosen = selected == r;
        let (status, color) = if row.buttons.is_empty() {
            ("Complete", rgb(0x95dace))
        } else if row.progress.is_some() {
            (s.page.stats[0].value.as_str(), GOLD)
        } else if ready(row) {
            ("Ready", GOLD)
        } else if Some(r) == recommended {
            ("Next", GOLD)
        } else {
            ("Pending", PALE)
        };
        let fill = if chosen { rgb(0x32494b) } else { FAINT };
        put(Cell::new([24., y, 439., 59.], fill).hit(Control::Focus(r, 0)));
        if chosen {
            put(Cell::new([24., y, 4., 59.], GOLD));
        }
        put(text([40., y, 285., 57.], study.name(), 21., IVORY, chosen));
        put(text([338., y, 120., 57.], status, 18., color, true));
        if let Some(progress) = row.progress {
            put(Cell::new([32., y + 54., 423., 4.], DARK));
            put(Cell::new([32., y + 54., 423. * progress, 4.], GOLD));
        }
    }
    if !s.tabs().contains(&Tab::Order) {
        let goal = &s.page.stats[2];
        put(Cell::new([24., 444., 439., 175.], FAINT).layer(-1));
        put(text([40., 454., 407., 24.], "DEMO GOAL", 16., PALE, true));
        put(text([40., 482., 407., 34.], &goal.label, 23., GOLD, true));
        put(text([40., 520., 407., 87.], &goal.value, 19., IVORY, false));
    }
    detail(s, selected, put);
    samples(s, selected, put);
    let study = &s.rows()[selected];
    if study.hint.is_some() {
        let label = if s.hint == 0 {
            "H    Show hint"
        } else {
            "H    Hide hint"
        };
        put(button([24., 656., 172., 42.], label, Control::Hint, false));
    }
    put(text(
        [211., 639., 368., 72.],
        "↑ ↓  Row     ← →  Action     Enter  Confirm",
        17.,
        PALE,
        true,
    ));
    let message = if s.hint != 0 {
        study.hint.as_deref().unwrap_or_default()
    } else {
        &s.notice
    };
    put(text(
        [590., 632., 546., 86.],
        message,
        18.,
        if s.hint == 0 { GOLD } else { IVORY },
        false,
    ));
}

fn detail(s: &Screen, selected: usize, put: &mut impl FnMut(Cell)) {
    let study = s.studies[selected - s.first_study()];
    let row = &s.rows()[selected];
    put(Cell::new([478., 144., 658., 232.], FAINT).layer(-1));
    put(text(
        [496., 152., 480., 40.],
        study.name(),
        27.,
        IVORY,
        true,
    ));
    put(text(
        [987., 154., 135., 34.],
        format!("{} seconds", study.seconds()),
        19.,
        GOLD,
        true,
    ));
    put(text(
        [496., 194., 627., 32.],
        format!("Unlocks    {}", study.unlocks()),
        18.,
        IVORY,
        false,
    ));
    let requirement = match study.requires() {
        [] => "Double copper".into(),
        [one] if study == Study::MaterialHandling => {
            format!("{} + first electric plate", one.name())
        }
        [one] => one.name().to_owned(),
        [a, b, ..] => format!("{} + {}", a.name(), b.name()),
    };
    put(text(
        [496., 226., 627., 31.],
        format!("Requires   {requirement}"),
        18.,
        PALE,
        false,
    ));
    let Some(begin) = row.buttons.first() else {
        put(text(
            [496., 279., 627., 52.],
            "Study complete · Unlocked permanently",
            20.,
            IVORY,
            true,
        ));
        return;
    };
    if row.progress.is_some() {
        let clock = &s.page.stats[0];
        put(text(
            [496., 259., 627., 34.],
            format!(
                "{}    {}    ·    Samples spent on completion",
                clock.label, clock.value
            ),
            19.,
            GOLD,
            true,
        ));
        // Start and Cancel have separate hit areas, even on a rapid second click.
        put(action(s, selected, 0, [496., 307., 221., 48.]));
        put(text(
            [737., 302., 382., 57.],
            "Cancelling resets progress and returns all samples to your pack.",
            17.,
            WARN,
            false,
        ));
    } else {
        let reason = begin.disabled.as_deref().unwrap_or("Samples ready");
        put(text(
            [496., 274., 414., 85.],
            reason,
            19.,
            if begin.disabled.is_some() { WARN } else { GOLD },
            true,
        ));
        put(action(s, selected, 0, [927., 296., 190., 54.]));
    }
}

fn samples(s: &Screen, selected: usize, put: &mut impl FnMut(Cell)) {
    put(Cell::new([478., 389., 658., 230.], FAINT).layer(-1));
    for (x, label) in [
        (496., "SAMPLE"),
        (662., "IN WELL"),
        (766., "NEED"),
        (843., "IN PACK"),
    ] {
        put(text([x, 397., 101., 28.], label, 15., PALE, true));
    }
    for (i, well) in s.rows()[..s.wells].iter().enumerate() {
        let y = 428. + 59. * i as f32;
        let (label, color) = if i == 0 {
            ("Mechanical", rgb(0xffa198))
        } else {
            ("Electrical", rgb(0x95dace))
        };
        put(Cell::new([492., y, 628., 52.], INK).layer(0));
        put(Cell::new([492., y, 6., 52.], color));
        put(text([512., y, 144., 52.], label, 19., color, true));
        put(text(
            [662., y, 99., 52.],
            &s.page.stats[i + 1].value,
            18.,
            IVORY,
            true,
        ));
        let cost = s.rows()[selected]
            .costs
            .iter()
            .find(|c| Some(c.item) == well.item);
        let needed = cost.map_or_else(|| "—".into(), |c| c.need.to_string());
        let short = cost.is_some_and(|c| c.have < c.need);
        put(text(
            [766., y, 66., 52.],
            needed,
            19.,
            if short { GOLD } else { PALE },
            true,
        ));
        put(text([843., y, 142., 52.], &well.detail, 17., IVORY, false));
        put(action(s, i, 0, [991., y + 5., 123., 42.]));
    }
    if s.wells == 1 {
        let guidance = if s.rows()[s.first_study()..]
            .iter()
            .all(|r| r.buttons.is_empty())
        {
            "No more samples needed. Use Return all for any spares."
        } else {
            "Craft mechanical samples at a workbench."
        };
        put(text([496., 487., 620., 52.], guidance, 18., PALE, false));
    }
    for column in 0..s.rows()[s.wells].buttons.len() {
        put(action(
            s,
            s.wells,
            column,
            [492. + column as f32 * 213., 555., 202., 48.],
        ));
    }
}

#[cfg(test)]
fn research_screen(mut f: Factory) -> (Factory, Id, ConsoleView) {
    use solfall_sim::{Item, Tile};
    for (x, kind) in [StationKind::Workbench, StationKind::ResearchBench]
        .into_iter()
        .enumerate()
    {
        for &(item, count) in kind.cost() {
            f.inventory.add(item, count);
        }
        f.place(kind, Tile::new(x as i32, 0, 0)).unwrap();
    }
    let id = f.station_at(Tile::new(1, 0, 0)).unwrap();
    f.progress.copper_trial = true;
    f.inventory.add(Item::RedSample, 4);
    f.auto_feed(id).unwrap();
    let mut view = ConsoleView::default();
    view.open(&f, id).unwrap();
    view.screen.as_mut().unwrap().pointer = Some(Control::Tab(Tab::Research));
    view.input(&f, &ButtonInput::default());
    (f, id, view)
}

#[test]
fn demo_draws_four_studies_and_a_live_plate_goal_instead_of_late_controls() {
    let (mut f, _, mut view) = research_screen(Factory::first_plate_demo());
    let render = |view: &ConsoleView| {
        let mut labels = Vec::new();
        let mut cards = Vec::new();
        super::draw(view.screen.as_ref().unwrap(), |cell| {
            assert_ne!(cell.control, Some(Control::Tab(Tab::Order)));
            if let Some(Control::Focus(row, _)) = cell.control {
                cards.push(row);
            }
            labels.push(cell.text);
        });
        assert_eq!(cards, [2, 3, 4, 5]);
        assert!(
            !labels
                .iter()
                .any(|text| text == "Electrical" || text.contains("Order"))
        );
        assert!(labels.iter().any(|text| text == "Fill well"));
        labels
    };
    let start = render(&view);
    assert!(start.iter().any(|text| text.contains("LV bender")));
    assert!(start.iter().any(|text| text.contains("Craft mechanical")));
    f.progress.studies.extend(f.studies());
    f.progress.electric_plates = 1;
    view.screen.as_mut().unwrap().refresh(&f).unwrap();
    let complete = render(&view);
    assert!(complete.iter().any(|text| text.contains("Keep building")));
    assert!(complete.iter().any(|text| text.contains("No more samples")));
    assert!(
        !complete
            .iter()
            .any(|text| text.contains("Craft mechanical"))
    );
    assert!(
        complete
            .iter()
            .any(|text| text.contains("4/4 studies complete"))
    );
}

#[test]
fn all_studies_are_clickable_and_the_start_hit_area_never_becomes_cancel() {
    use crate::console_view::research::FIRST;
    let (mut f, id, mut view) = research_screen(Factory::default());
    let targets = |view: &ConsoleView| {
        let mut cards = Vec::new();
        let mut primary = None;
        let mut cells = Vec::new();
        draw(view.screen.as_ref().unwrap(), &mut |cell| cells.push(cell));
        for cell in &cells {
            let [x, y, w, h] = cell.rect;
            assert!(x >= 0. && y >= 0. && x + w <= 1160. && y + h <= 730.);
            match cell.control {
                Some(Control::Focus(i, _)) => cards.push(i),
                Some(Control::Press(FIRST, 0)) => primary = Some((cell.text.clone(), x, x + w)),
                _ => {}
            }
            // An opaque panel can hide a working button while passing clicks through.
            if matches!(cell.control, Some(Control::Press(..))) {
                for bg in cells
                    .iter()
                    .filter(|c| c.control.is_none() && c.fill != Color::NONE)
                {
                    let [left, top, width, height] = bg.rect;
                    if x < left + width && x + w > left && y < top + height && y + h > top {
                        assert!(
                            bg.layer < cell.layer,
                            "{} is covered by {:?}",
                            cell.text,
                            bg.rect
                        );
                    }
                }
            }
        }
        assert_eq!(cards, (FIRST..FIRST + Study::ALL.len()).collect::<Vec<_>>());
        primary.unwrap()
    };
    let start = targets(&view);
    assert_eq!(start.0, "Start");
    f.study(id, Study::BasicMechanics).unwrap();
    view.screen.as_mut().unwrap().refresh(&f).unwrap();
    let cancel = targets(&view);
    assert_eq!(cancel.0, "Cancel & return all");
    assert!(cancel.2 < start.1);
}
