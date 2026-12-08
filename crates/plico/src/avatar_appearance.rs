//! Name-derived avatar appearance shared by both declaration paths.

use crate::Color;

// MyGO ui/indicators.go, revision 74c3f26d (MIT). Capitalize the first
// letter or digit of the first and last words using a single code point.
pub fn avatar_initials(name: &str) -> String {
    use unicode_general_category::{GeneralCategory::*, get_general_category};
    let mut words = name
        .split(|c| {
            !matches!(
                get_general_category(c),
                UppercaseLetter
                    | LowercaseLetter
                    | TitlecaseLetter
                    | ModifierLetter
                    | OtherLetter
                    | DecimalNumber
            )
        })
        .filter_map(|word| word.chars().next())
        .map(|c| {
            let mut upper = c.to_uppercase();
            let first = upper.next().unwrap_or(c);
            if upper.next().is_some() { c } else { first }
        });
    words.next().into_iter().chain(words.next_back()).collect()
}

/// MyGO indicators.go: FNV-1a name hue, HSL saturation .45 / lightness .55.
pub fn avatar_color(name: &str) -> Color {
    let hash = name.bytes().fold(2166136261_u32, |hash, byte| {
        (hash ^ u32::from(byte)).wrapping_mul(16777619)
    });
    let hue = f64::from(hash % 360);
    let lightness = 0.55_f64;
    let c = (1. - (2. * lightness - 1.).abs()) * 0.45;
    let x = c * (1. - ((hue / 60.) % 2. - 1.).abs());
    let rgb = match (hue / 60.) as u32 {
        0 => [c, x, 0.],
        1 => [x, c, 0.],
        2 => [0., c, x],
        3 => [0., x, c],
        4 => [x, 0., c],
        _ => [c, 0., x],
    }
    .map(|channel| ((channel + lightness - c / 2.) * 255.) as u32);
    Color::Literal((rgb[0] << 16) | (rgb[1] << 8) | rgb[2])
}
