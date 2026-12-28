//! Display identity only. Never derive save paths or format IDs from a title.
pub(super) const NAME: &str = "Solfall";
pub(super) const TAGLINE: Option<&str> = None;

// Allow a longer working title to occupy the same space as the internal name.
pub(super) fn size(title: &str, width: f32, max: f32) -> f32 {
    let ems: f32 = title
        .chars()
        .map(|c| match c {
            'I' | ' ' => 0.35,
            'M' | 'W' => 1.,
            _ => 0.78,
        })
        .sum();
    max.min(width / ems.max(1.))
}

// A cutout of a sawtooth workshop and two stacks against the setting sun.
// Coordinates are in design pixels. The stamp is sampled once at double size.
pub(super) fn mark(u: f32, v: f32) -> [u8; 4] {
    let (x, y) = (u * 108., v * 84.);
    let column = (x - 54.).abs();
    let sky = column.hypot(y - 50.) <= 47. && y < 57.;
    let roof = (10. ..58.).contains(&x) && y >= 50. - (x - 10.) % 16. * 0.62;
    let stacks = (58. ..94.).contains(&x) && y >= 46.
        || (62. ..70.).contains(&x) && y >= 21.
        || (76. ..82.).contains(&x) && y >= 31.;
    let horizon = (60. ..65.).contains(&y)
        || (69. ..73.).contains(&y) && column < 38.
        || (77. ..81.).contains(&y) && column < 20.;
    let visible = sky && !roof && !stacks || horizon;
    [
        255,
        (213. - 1.25 * y) as u8,
        (123. - 0.9 * y) as u8,
        if visible { 255 } else { 0 },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_public_title_fits_the_same_menu() {
        assert_eq!(size("SOLFALL", 394., 66.), 66.);
        let scaled = size("LAST LIGHT INDUSTRIES", 394., 66.);
        assert!((24. ..32.).contains(&scaled));
    }
}
