use plico_renderer::Scene;
use plico_wgpu::Renderer;

#[track_caller]
pub fn render_full(renderer: &mut Renderer, scene: &Scene, size: [u32; 2]) -> Vec<u8> {
    renderer.render_scene(scene, size, [0.; 4], false).unwrap()
}

#[track_caller]
pub fn render_incremental(renderer: &mut Renderer, scene: &Scene, size: [u32; 2]) -> Vec<u8> {
    renderer.render_scene(scene, size, [0.; 4], true).unwrap()
}

#[track_caller]
pub fn render_on_white(
    renderer: &mut Renderer,
    scene: &Scene,
    size: [u32; 2],
    incremental: bool,
) -> Vec<u8> {
    renderer
        .render_scene(scene, size, [1.; 4], incremental)
        .unwrap()
}

#[track_caller]
pub fn renderer_pair() -> (Renderer, Renderer) {
    (
        pollster::block_on(Renderer::new()).unwrap(),
        pollster::block_on(Renderer::new()).unwrap(),
    )
}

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
