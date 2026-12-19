use kurbo::{Affine, Rect};
use plico_renderer::Scene;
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
    if tolerance == 0 && actual == expected {
        return;
    }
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

/// Compare every byte, returning the incremental frame for pixel-specific assertions.
#[track_caller]
pub fn assert_replay(
    partial: &mut Renderer,
    full: &mut Renderer,
    scene: &Scene,
    size: [u32; 2],
    frame: impl std::fmt::Debug,
) -> Vec<u8> {
    let actual = render_incremental(partial, scene, size);
    let expected = render_full(full, scene, size);
    assert_pixels_within(&actual, &expected, 0, format_args!("frame {frame:?}"));
    actual
}

/// Compare a scrolling 32px viewport with an independently cropped, unclipped render.
#[track_caller]
pub fn assert_scroll_clip(
    partial: &mut Renderer,
    full: &mut Renderer,
    content: &Scene,
    size: [u32; 2],
    scroll: f64,
) -> Vec<u8> {
    const WIDTH: usize = 32;
    let mut scene = Scene::new();
    scene.push_clip(&Rect::new(0., 0., WIDTH as f64, size[1] as f64));
    scene.append_cached_scene(content.clone(), Affine::IDENTITY);
    scene.pop_layer();
    let actual = render_incremental(partial, &scene, size);
    let mut expected = render_full(full, content, size);
    for row in expected.chunks_exact_mut(size[0] as usize * 4) {
        row[WIDTH * 4..].fill(0);
    }
    assert_pixels_within(&actual, &expected, 0, format_args!("scroll={scroll}"));
    actual
}
