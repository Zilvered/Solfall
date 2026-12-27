//! Panel cutaways of the wiremill and LV bender.
use super::crusher_icon::{self, Canvas, render};
use bevy::prelude::Image;
use solfall_sim::StationKind;

pub(super) fn icon(kind: StationKind) -> Image {
    match kind {
        StationKind::Crusher => crusher_icon::icon(),
        StationKind::Wiremill => render(wiremill),
        StationKind::Bender => render(bender),
        _ => unreachable!("station has no pack panel"),
    }
}

fn plinth(c: &mut Canvas) {
    c.face(0x9c9e97, [(3, 52), (53, 47), (67, 53), (17, 59)]);
    c.face(0x336a68, [(3, 52), (17, 59), (17, 66), (3, 59)]);
    c.face(0x287470, [(17, 59), (67, 53), (67, 60), (17, 66)]);
    c.face(0x75c4b4, [(17, 59), (67, 53), (67, 55), (17, 61)]);
}

fn dial(c: &mut Canvas, x: i32, y: i32) {
    c.disc(0xd09349, x, y, 7);
    c.disc(0x1b3036, x, y, 6);
    c.disc(0xffefd0, x, y, 5);
    c.face(
        0xbf401e,
        [(x - 2, y + 2), (x + 3, y - 4), (x + 2, y), (x - 1, y + 3)],
    );
    c.disc(0x101921, x, y, 1);
}

fn wiremill(c: &mut Canvas) {
    plinth(c);
    c.face(0x336a68, [(4, 16), (13, 20), (13, 56), (4, 52)]);
    c.face(0x286561, [(13, 20), (62, 15), (62, 51), (13, 56)]);
    c.face(0x7bd3c1, [(4, 16), (53, 11), (62, 15), (13, 20)]);
    dial(c, 34, 11);

    // Copper windings and the strand passing through the drawing die.
    for (x, y, r) in [(20, 38, 15), (51, 34, 13)] {
        c.disc(0x101921, x - 2, y - 1, r + 1);
        c.disc(0x99512a, x, y, r);
        for radius in (7..r).rev().step_by(3) {
            c.disc(0xffc26b, x, y - 1, radius);
            c.disc(0xca7437, x, y, radius - 1);
        }
        c.disc(0x263945, x, y, 6);
        c.disc(0xb4c3c5, x, y, 4);
        c.disc(0x17232b, x, y, 2);
    }
    c.face(0xffc26b, [(20, 23), (51, 21), (51, 23), (20, 25)]);
    c.face(0x263945, [(32, 20), (40, 19), (40, 27), (32, 28)]);
    c.face(0xb4c3c5, [(32, 20), (40, 19), (40, 22), (32, 23)]);
}

fn bender(c: &mut Canvas) {
    plinth(c);
    for x in [9, 52] {
        c.face(0x286561, [(x, 14), (x + 10, 14), (x + 10, 51), (x, 52)]);
        c.face(0x75c4b4, [(x, 14), (x + 3, 14), (x + 3, 51), (x, 52)]);
        c.disc(0xb4c3c5, x + 5, 25, 2);
    }
    // Crosshead and steel ram over the roller bed.
    c.face(0x7bd3c1, [(5, 9), (54, 4), (64, 9), (15, 14)]);
    c.face(0x336a68, [(5, 9), (15, 14), (15, 23), (5, 18)]);
    c.face(0x449e94, [(15, 14), (64, 9), (64, 18), (15, 23)]);
    dial(c, 51, 14);
    c.face(0x58616a, [(26, 22), (44, 20), (44, 31), (26, 33)]);
    c.face(0xb4c3c5, [(31, 22), (44, 20), (44, 31), (31, 32)]);
    c.face(0xfff4d8, [(33, 22), (36, 22), (36, 31), (33, 32)]);
    c.face(0x9dafab, [(26, 33), (44, 31), (40, 36), (34, 37)]);
    for (x, y) in [(28, 50), (46, 48)] {
        c.disc(0xb4c3c5, x, y, 7);
        c.disc(0x263945, x, y, 5);
        c.disc(0x9dafab, x, y, 2);
    }
    c.face(0xffc26b, [(17, 41), (49, 37), (63, 43), (31, 47)]);
    c.face(0xac5322, [(17, 41), (31, 47), (31, 50), (17, 44)]);
    c.face(0xe27a33, [(31, 47), (63, 43), (63, 46), (31, 50)]);
}
