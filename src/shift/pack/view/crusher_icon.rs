//! A cutaway of the crusher with both steel rolls visible between its uprights.
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::{image::ImageSampler, prelude::Image};

pub(super) fn icon() -> Image {
    render(artwork)
}

pub(super) fn render(draw: fn(&mut Canvas)) -> Image {
    let mut c = Canvas(vec![[0; 4]; SIDE * SIDE]);
    draw(&mut c);
    let mut image = Image::new(
        Extent3d {
            width: SIDE as u32,
            height: SIDE as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        c.0.into_flattened(),
        TextureFormat::Rgba8UnormSrgb,
        Default::default(),
    );
    image.sampler = ImageSampler::linear();
    image
}

// Draw at twice the panel size for smooth edges under linear filtering.
const SIDE: usize = 140;
pub(super) struct Canvas(Vec<[u8; 4]>);

impl Canvas {
    fn paint(&mut self, rgb: u32, top: i32, bottom: i32, inside: impl Fn(i32, i32) -> bool) {
        let [_, r, g, b] = rgb.to_be_bytes();
        for y in (2 * top).max(0)..(2 * bottom).min(SIDE as i32) {
            for x in 0..SIDE {
                if inside(x as i32 * 2 + 1, y * 2 + 1) {
                    self.0[y as usize * SIDE + x] = [r, g, b, 255];
                }
            }
        }
    }

    // Clockwise faces in a 70-unit square, sampled at pixel centres.
    pub(super) fn face(&mut self, rgb: u32, [a, b, c, d]: [(i32, i32); 4]) {
        let top = a.1.min(b.1).min(c.1).min(d.1);
        let bottom = a.1.max(b.1).max(c.1).max(d.1);
        self.paint(rgb, top, bottom, |x, y| {
            [(a, b), (b, c), (c, d), (d, a)]
                .into_iter()
                .all(|((u, v), (s, t))| (s - u) * (y - 4 * v) >= (t - v) * (x - 4 * u))
        });
    }

    fn pipe(&mut self, rgb: u32, (x, y): (i32, i32), (s, t): (i32, i32), r: i32) {
        self.paint(rgb, y - r, t + r, |u, v| {
            (u - u.clamp(4 * x, 4 * s)).pow(2) + (v - v.clamp(4 * y, 4 * t)).pow(2)
                <= (4 * r).pow(2)
        });
    }

    pub(super) fn disc(&mut self, rgb: u32, x: i32, y: i32, r: i32) {
        self.pipe(rgb, (x, y), (x, y), r);
    }
}

fn artwork(c: &mut Canvas) {
    // Copper riser and steam.
    for (x, y, r) in [(56, 8, 3), (59, 6, 4), (63, 5, 3)] {
        c.disc(0xb5c6c9, x, y, r);
        c.disc(0xe7ece5, x, y - 1, r - 1);
    }
    for (r, d, color) in [(3, 0, 0x884021), (2, 0, 0xe27a33), (1, 1, 0xffc26b)] {
        c.pipe(color, (44 - d, 18), (44 - d, 30), r);
        c.pipe(color, (44, 18 - d), (56, 18 - d), r);
        c.pipe(color, (56 - d, 11), (56 - d, 18), r);
    }
    c.face(0xffb450, [(52, 10), (60, 10), (60, 13), (52, 13)]);
    c.face(0xac5322, [(48, 14), (51, 14), (51, 21), (48, 21)]);
    c.face(0xffcc71, [(48, 14), (49, 14), (49, 20), (48, 20)]);

    // Plinth, frame and shadow in the roller bay.
    c.face(0x9c9e97, [(3, 55), (49, 50), (67, 55), (20, 61)]);
    c.face(0x747679, [(3, 55), (20, 61), (20, 66), (3, 60)]);
    c.face(0x555f64, [(20, 61), (67, 55), (67, 60), (20, 66)]);
    c.face(0x336a68, [(8, 27), (22, 30), (22, 59), (8, 54)]);
    c.face(0x101921, [(20, 29), (48, 27), (48, 56), (20, 59)]);
    c.face(0x7bd3c1, [(8, 27), (15, 21), (40, 22), (48, 28)]);
    c.face(0x449e94, [(8, 27), (44, 24), (48, 29), (22, 32)]);
    for y in [33, 45] {
        c.face(0x58616a, [(23, y), (43, y - 2), (43, y + 8), (23, y + 10)]);
        c.face(0xb4c3c5, [(23, y), (43, y - 2), (43, y + 4), (23, y + 6)]);
        c.face(
            0xfff4d8,
            [(23, y + 1), (43, y - 1), (43, y + 1), (23, y + 3)],
        );
        for x in [23, 27, 31, 35, 39] {
            let h = y - (x - 23) / 9;
            c.face(
                0x263945,
                [(x, h), (x + 2, h), (x + 5, h + 9), (x + 3, h + 9)],
            );
            c.face(
                0x56636a,
                [(x + 3, h), (x + 4, h), (x + 1, h + 8), (x, h + 8)],
            );
        }
    }
    for x in [18, 42] {
        c.face(0x287470, [(x, 29), (x + 6, 29), (x + 6, 57), (x, 57)]);
        c.face(0x75c4b4, [(x, 29), (x + 2, 29), (x + 2, 56), (x, 56)]);
    }
    c.face(0x47918a, [(18, 56), (48, 53), (48, 57), (18, 60)]);
    for y in [35, 46] {
        c.disc(0x1b3036, 11, y, 5);
        c.disc(0xca7437, 10, y, 4);
        c.disc(0xffd379, 8, y, 3);
        c.disc(0x8e5226, 8, y, 1);
    }
    // Flared feed hopper with a recessed throat.
    c.face(0x478d86, [(5, 8), (16, 14), (22, 25), (14, 22)]);
    c.face(0x286561, [(16, 14), (43, 10), (35, 24), (22, 25)]);
    c.face(0x3c8a81, [(16, 14), (20, 14), (24, 24), (22, 25)]);
    c.face(0xb66a25, [(15, 22), (35, 21), (36, 25), (16, 26)]);
    c.face(0xffc862, [(15, 22), (35, 21), (36, 23), (16, 24)]);
    c.face(0x9be0cf, [(5, 8), (31, 4), (43, 10), (16, 16)]);
    c.face(0x173337, [(10, 9), (31, 6), (38, 10), (17, 13)]);
    c.face(0x0e2028, [(17, 11), (32, 8), (38, 10), (17, 13)]);

    // Pressure gauge and brass flywheel.
    c.face(0xdaa059, [(57, 26), (61, 26), (61, 39), (57, 39)]);
    c.disc(0xd09349, 59, 26, 7);
    c.disc(0x2a3236, 59, 26, 6);
    c.disc(0xffefd0, 59, 26, 5);
    c.face(0xbf401e, [(57, 28), (62, 22), (61, 26), (58, 29)]);
    c.disc(0x101d26, 59, 26, 1);
    c.disc(0x6f4125, 52, 46, 14);
    c.disc(0xf4a943, 54, 46, 13);
    c.disc(0xffda81, 54, 45, 12);
    c.disc(0xb57233, 54, 46, 11);
    c.disc(0x17232b, 54, 46, 10);
    c.face(0x9dafab, [(53, 36), (55, 36), (55, 56), (53, 56)]);
    c.face(0x66747a, [(45, 42), (46, 40), (63, 50), (62, 52)]);
    c.face(0x95a4a7, [(45, 50), (62, 40), (63, 42), (46, 52)]);
    c.disc(0xcb782e, 54, 46, 5);
    c.disc(0xffda81, 54, 45, 3);
    c.disc(0x704121, 54, 45, 1);
}
