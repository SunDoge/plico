#![cfg(all(
    feature = "system-text",
    any(target_os = "linux", target_os = "windows")
))]

use plico::prelude::*;
use plico_renderer::{PaintCommand, Scene, TextContext};
use plico_runtime::{HostView, Source};
use plico_wgpu::Renderer;

#[test]
#[ignore = "requires a working wgpu adapter and system fonts"]
fn scaling_text_distinguishes_device_dpi_and_uses_unfitted_glyphs() {
    struct Label(f32);
    impl HostView for Label {
        #[component]
        fn show(&mut self, cx: &mut UiContext) {
            column(cx)
                .width(140.)
                .height(100.)
                .padding(24.)
                .scale(self.0, self.0)
                + |cx| {
                    text(cx, "HHHH").font_size(35);
                };
        }
    }
    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    let mut tcx = TextContext::new();
    renderer.configure_text(&mut tcx, 1.5).unwrap();
    let mut source = Source::new(Label(1.));
    let mut render = |scale, source: &mut Source<Label>| {
        source.update(|view| view.0 = scale);
        let mut scene = Scene::new();
        source
            .render_frame(&mut scene, &mut tcx, (140, 100), 1.5)
            .unwrap();
        let mut text = scene.flattened();
        let before = text.commands.iter().find_map(|command| match command {
            PaintCommand::Paragraph { request, .. } => Some(request.raster_unhinted),
            _ => None,
        });
        assert_eq!(before, Some(scale != 1.));
        let actual = renderer
            .render_scene(&text, [210, 150], [0.; 4], false)
            .unwrap();
        for command in text.commands.iter_mut() {
            if let PaintCommand::Paragraph { request, .. } = command {
                std::sync::Arc::make_mut(request).raster_unhinted = false;
            }
        }
        let fitted = renderer
            .render_scene(&text, [210, 150], [0.; 4], false)
            .unwrap();
        (actual, fitted)
    };
    let (rest, fitted_rest) = render(1., &mut source);
    assert_eq!(rest, fitted_rest);
    let (small, fitted_small) = render(1.02, &mut source);
    let (large, fitted_large) = render(1.065, &mut source);
    let coverage = |pixels: &[u8]| {
        pixels
            .as_chunks::<4>()
            .0
            .iter()
            .map(|p| u64::from(p[0].abs_diff(pixels[0])))
            .sum::<u64>()
    };
    assert_ne!(small, large);
    assert!(small != fitted_small || large != fitted_large);
    assert!(coverage(&large) > coverage(&small));
    let (rest_again, _) = render(1., &mut source);
    assert_eq!(rest, rest_again);
}
