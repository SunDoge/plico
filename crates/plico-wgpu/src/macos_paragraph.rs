mod gpu_tests {
    use crate::render_fixture::RenderFixture;
    use plico_renderer::TextContext;

    use crate::Renderer;
    use plico_text::ParagraphRequest;
    use std::sync::Arc;
    fn metal_renderer() -> Renderer {
        let renderer = crate::render_fixture::fresh_renderer();
        assert_eq!(renderer.adapter_info().backend, wgpu::Backend::Metal);
        eprintln!("native Metal adapter: {:?}", renderer.adapter_info());
        renderer
    }
    #[test]
    #[ignore = "requires a macOS GPU adapter and installed system fonts"]
    fn scrolling_native_line_reuses_cpu_raster_and_gpu_upload() {
        let mut renderer = metal_renderer();
        let request = Arc::new(ParagraphRequest {
            font_weight: 500.,
            color: [20, 30, 40, 255],
            wrap: false,
            ..ParagraphRequest::new("Scrolling UI", 20.)
        });
        let mut calls = None;
        for offset in 0..8 {
            use plico_renderer::{PaintCommand, PaintShape, Scene};
            let mut scene = Scene::new();
            scene.commands.push(PaintCommand::PushClip {
                transform: kurbo::Affine::IDENTITY,
                clip: PaintShape::record(&kurbo::Rect::new(10., 10., 90., 40.), 0.1),
            });
            scene.draw_paragraph(
                request.clone(),
                kurbo::Affine::translate((12.25, 12. - f64::from(offset))),
            );
            scene.commands.push(PaintCommand::PopLayer);
            let pixels = renderer.render_on_white(&scene, [128, 64], false);
            assert!(pixels.as_chunks::<4>().0.iter().any(|p| p[0] < 200));
            let current = (
                renderer.paragraph_cache_stats().rasterizations,
                renderer.image_uploads(),
            );
            if let Some(first) = calls {
                assert_eq!(
                    current, first,
                    "scrolling should only change draw geometry/clip"
                );
            } else {
                assert!(current.0 > 0 && current.1 > 0);
                calls = Some(current);
            }
        }
    }

    #[test]
    #[ignore = "requires a macOS GPU adapter and installed system fonts"]
    fn fractional_line_limit_matches_an_explicit_clip_of_only_visible_content() {
        let mut renderer = metal_renderer();
        let make = |text: &str, max_lines| {
            Arc::new(ParagraphRequest {
                font_weight: 500.,
                color: [20, 30, 40, 255],
                line_height: Some((7.3, false)),
                width: Some(240.),
                max_lines,
                ..ParagraphRequest::new(text, 20.)
            })
        };
        let transform = kurbo::Affine::new([1.25, 0., 0., 1.25, 20.25, 10.]);
        let mut limited = plico_renderer::Scene::new();
        limited.draw_paragraph(make("SSSS\nhidden", 1), transform);
        let pixels = renderer.render_on_white(&limited, [360, 100], false);
        let mut reference = plico_renderer::Scene::new();
        reference
            .commands
            .push(plico_renderer::PaintCommand::PushClip {
                transform: kurbo::Affine::IDENTITY,
                clip: plico_renderer::PaintShape::record(
                    &kurbo::Rect::new(0., 0., 360., 10. + 7.3 * 1.25),
                    0.1,
                ),
            });
        reference.draw_paragraph(make("SSSS", 0), transform);
        reference
            .commands
            .push(plico_renderer::PaintCommand::PopLayer);
        assert_eq!(
            pixels,
            renderer.render_on_white(&reference, [360, 100], false)
        );
    }
    #[test]
    #[ignore = "requires a macOS GPU adapter and installed system fonts"]
    fn coretext_scene_pixels_survive_reuse_damage_and_cache_trim() {
        let mut renderer = metal_renderer();
        let mut text = TextContext::new();
        renderer.configure_text(&mut text, 1.25).unwrap();
        assert_eq!(text.raster_backend_name(), plico_text::TextSystem::BACKEND);
        let request = Arc::new(ParagraphRequest {
            font_weight: 500.,
            color: [20, 30, 40, 255],
            letter_spacing: 0.25,
            width: Some(240.),
            ..ParagraphRequest::new("CoreText S 中文 日本語🙂", 20.)
        });
        let mut scene = plico_renderer::Scene::new();
        scene.draw_paragraph(
            request,
            kurbo::Affine::new([1.25, 0., 0., 1.25, 20.25, 15.]),
        );
        let first = renderer.render_on_white(&scene, [360, 150], false);
        assert!(
            first
                .as_chunks::<4>()
                .0
                .iter()
                .any(|p| p[0] < 200 && p[1] < 200 && p[2] < 200)
        );
        let calls = renderer.paragraph_cache_stats().rasterizations;
        assert!(calls > 0);
        assert_eq!(renderer.render_on_white(&scene, [360, 150], true), first);
        assert_eq!(renderer.paragraph_cache_stats().rasterizations, calls);
        renderer.trim_text_cache();
        assert_eq!(renderer.paragraph_cache_stats().rasters, 0);
        assert_eq!(renderer.render_on_white(&scene, [360, 150], true), first);
        assert!(renderer.paragraph_cache_stats().rasterizations > calls);
    }
}
