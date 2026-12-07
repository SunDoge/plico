//! MyGO's Charts gallery, using the retained Plico drawing and mark APIs.
//! Reference: examples/gallery/charts.go at 74c3f26d (crates/plico/third_party/mygo-LICENSE).
use plico::Color;

pub(crate) mod audio;
mod page;
pub(crate) use page::ChartPage;
pub(crate) mod retained;
pub(crate) mod waveforms;

const MONTHS: &[&str] = &[
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];
const COLORS: [Color; 4] = [
    Color::Literal(0x3b82f6),
    Color::Literal(0x10b981),
    Color::Literal(0xf59e0b),
    Color::Literal(0xec4899),
];

const SHARES: [f64; 4] = [46., 31., 14., 9.];
const PLATFORMS: [&str; 4] = ["macOS", "Windows", "Linux", "Browsers"];

const VISITS: [&[f64]; 3] = [
    &[30., 34., 38., 36., 42., 47., 45., 52., 58., 55., 61., 66.],
    &[12., 15., 13., 19., 24., 22., 28., 31., 27., 35., 38., 36.],
    &[20., 19., 22., 21., 23., 22., 25., 24., 27., 26., 28., 30.],
];

fn noise(index: u64) -> f64 {
    let mut bits = index.wrapping_add(0x9e37_79b9_7f4a_7c15);
    bits = (bits ^ (bits >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    bits = (bits ^ (bits >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    ((bits ^ (bits >> 31)) >> 11) as f64 / (1_u64 << 53) as f64
}

fn sample(second: f64) -> f64 {
    (0.52
        + 0.19 * (second * 0.13).sin()
        + 0.14 * (second * 0.49).cos()
        + 0.13 * (noise(second as i64 as u64) - 0.5))
        .clamp(0., 1.)
}
