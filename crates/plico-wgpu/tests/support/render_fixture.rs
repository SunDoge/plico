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
