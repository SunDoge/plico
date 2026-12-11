use plico_renderer::Scene;
use plico_wgpu::Renderer;

#[track_caller]
#[allow(
    dead_code,
    reason = "some test binaries only exercise incremental redraw"
)]
pub fn render_full(renderer: &mut Renderer, scene: &Scene, size: [u32; 2]) -> Vec<u8> {
    renderer.render_scene(scene, size, [0.; 4], false).unwrap()
}

#[track_caller]
#[allow(dead_code, reason = "some test binaries only exercise full redraw")]
pub fn render_incremental(renderer: &mut Renderer, scene: &Scene, size: [u32; 2]) -> Vec<u8> {
    renderer.render_scene(scene, size, [0.; 4], true).unwrap()
}
