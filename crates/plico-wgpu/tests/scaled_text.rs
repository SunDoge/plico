use plico_renderer::{FrameSource, PaintCommand, Scene, TextContext};
use plico_tree::prelude::*;
use plico_wgpu::Renderer;

#[test]
#[ignore = "requires a working wgpu adapter"]
fn scaling_text_distinguishes_device_dpi_and_uses_unfitted_glyphs() {
    struct Label(f32);
    impl TreeView for Label {
        fn show(&mut self, ui: &mut Ui<'_>) {
            column().size_full().show(ui, |ui| {
                column()
                    .size(140., 100.)
                    .padding(24.)
                    .scale(self.0)
                    .show(ui, |ui| {
                        text("HHHH").font_size(35.).show(ui);
                    });
            });
        }
    }
    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    let mut tcx = TextContext::new();
    renderer.configure_text(&mut tcx, 1.5).unwrap();
    let mut source = TreeSource::new(Label(1.));
    let mut render = |scale, source: &mut TreeSource<Label>| {
        source.update(|view| view.0 = scale);
        let mut scene = Scene::new();
        source
            .render_frame(&mut scene, &mut tcx, (140, 100), 1.5)
            .unwrap();
        let mut text = scene.flattened();
        let before = text.commands.iter().find_map(|command| match command {
            PaintCommand::GlyphRun { hint, .. } => Some(*hint),
            _ => None,
        });
        assert_eq!(before, Some(scale == 1.));
        let actual = renderer
            .render_scene(&text, [210, 150], [0.; 4], false)
            .unwrap();
        for command in text.commands.iter_mut() {
            if let PaintCommand::GlyphRun { hint, .. } = command {
                *hint = true;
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

#[cfg(all(
    feature = "system-text",
    any(target_os = "linux", target_os = "windows")
))]
#[test]
#[ignore = "requires a working wgpu adapter and system fonts"]
fn native_paragraph_renderer_honors_the_unhinted_raster_request() {
    use kurbo::Affine;
    use plico_renderer::style::Paint;
    use std::sync::Arc;

    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    let mut text = TextContext::new();
    renderer.configure_text(&mut text, 1.5).unwrap();
    let mut request = text
        .paragraph_request(
            &Paint {
                text: Some("HHHH".into()),
                font_size: 35.,
                ..Default::default()
            },
            None,
        )
        .unwrap();
    let mut draw = |scale: f64, raster_unhinted| {
        request.raster_unhinted = raster_unhinted;
        let mut scene = Scene::new();
        let transform = Affine::translate((36., 36.)) * Affine::scale(1.5 * scale);
        scene.draw_paragraph(Arc::new(request.clone()), transform);
        renderer
            .render_scene(&scene, [210, 150], [0.; 4], false)
            .unwrap()
    };
    assert!(
        [1.02, 1.065]
            .into_iter()
            .any(|scale| draw(scale, true) != draw(scale, false))
    );
}
