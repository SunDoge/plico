use plico_wgpu::{Draw, Renderer};

#[path = "../../src/render_fixture.rs"]
mod replay;
pub use replay::*;

#[track_caller]
pub fn backdrop_comparison() -> (Renderer, Renderer) {
    let (batched, mut separate) = renderer_pair();
    separate.force_separate_backdrops(true);
    (batched, separate)
}

#[track_caller]
pub fn assert_pixels_within(
    actual: &[u8],
    expected: &[u8],
    tolerance: u8,
    context: std::fmt::Arguments<'_>,
) {
    assert_eq!(actual.len(), expected.len(), "{context}");
    if let Some((byte, (actual, expected))) = actual
        .iter()
        .zip(expected)
        .enumerate()
        .find(|(_, (actual, expected))| actual.abs_diff(**expected) > tolerance)
    {
        panic!(
            "{context}: pixel {}, channel {}: {actual} != {expected} (tolerance {tolerance})",
            byte / 4,
            byte % 4
        );
    }
}
