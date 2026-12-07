// Palette, proportions and reveal timing adapted from Graphite Mines (MIT).
mod retained;
use super::{Mines, Status};
use plico::{BoxShadow, Color, SvgAsset};
const PAGE: Color = Color::Literal(0xf3f1ec);
const PANEL: Color = Color::Literal(0xfbfaf7);
const LINE: Color = Color::Literal(0xe2ded6);
const INK: Color = Color::Literal(0x3b3f3d);
const MUTED: Color = Color::Literal(0x8e918c);
const ACCENT: Color = Color::Literal(0x6f9d8d);
const HIDDEN: Color = Color::Literal(0xcbd1c8);
const TINTS: [u32; 9] = [
    0xeceae4, 0xe1eed8, 0xeeeacf, 0xf3e0ce, 0xf0d8db, 0xe4deef, 0xd8eaea, 0xe2e2df, 0xe6e4de,
];
const INKS: [u32; 9] = [
    0x3b3f3d, 0x4e7f4a, 0x86733a, 0xaa6540, 0xa24c62, 0x6d58a0, 0x3e7d80, 0x4c4c4c, 0x7a7a78,
];
static FLAG: SvgAsset = SvgAsset::new(
    r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="M6 21V3m0 1h12l-3 5 3 5H6" fill="none" stroke="#db7461" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"/></svg>"##,
);
static MINE: SvgAsset = SvgAsset::new(
    r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><g stroke="#434a48" stroke-width="2" stroke-linecap="round"><path d="M12 2v20M2 12h20M5 5l14 14M5 19L19 5"/><circle cx="12" cy="12" r="6" fill="#434a48"/></g><circle cx="10" cy="10" r="1.5" fill="#fbfaf7"/></svg>"##,
);
static CLOCK: SvgAsset = SvgAsset::new(
    r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><g fill="none" stroke="#8e918c" stroke-width="1.8" stroke-linecap="round"><circle cx="12" cy="12" r="8.5"/><path d="M12 6v6l4 2"/></g></svg>"##,
);
fn shadow(y: f32, blur: f32, opacity: f32) -> BoxShadow {
    BoxShadow {
        offset_x: 0.,
        offset_y: y,
        blur,
        spread: 0.,
        color: Color::Literal(0x6b6455),
        opacity,
    }
}
fn stamp(seconds: u64) -> String {
    format!("{:02}:{:02}", seconds / 60, seconds % 60)
}
fn ease(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    1. - (1. - t).powi(3)
}
