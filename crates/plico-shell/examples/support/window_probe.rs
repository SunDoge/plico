use peniko::Color;
use plico_renderer::{FrameSource, Scene, TextContext, WindowOptions};
struct Probe {
    scene: Scene,
    scale: f64,
    background: Color,
    size: (u32, u32),
}
impl FrameSource for Probe {
    fn base_color(&self) -> Color {
        self.background
    }
    fn paint_scene(
        &mut self,
        scene: &mut Scene,
        _: &mut TextContext,
        size: (u32, u32),
        scale: f64,
    ) {
        assert_eq!(self.scale, scale, "fixture and window DPI must match");
        assert_eq!(self.size, size);
        scene.clone_from(&self.scene);
        println!("probe-painted");
    }
}
pub fn show(scene: Scene, width: u32, height: u32, scale: f64, background: Color) {
    let options = WindowOptions::new()
        .title("Plico text surface probe")
        .initial_inner_size(width, height)
        .decorations(false)
        .resizable(false);
    plico_shell::run_window(
        Probe {
            scene,
            scale,
            background,
            size: (width, height),
        },
        options,
    )
    .expect("run probe window");
}
