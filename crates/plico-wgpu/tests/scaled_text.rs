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
    // Exercise the portable fallback as well as native shaping with the same transforms.
    for native in [false, true] {
        let mut tcx = TextContext::new();
        if native {
            renderer.configure_text(&mut tcx, 1.5).unwrap();
        }
        let mut source = TreeSource::new(Label(1.));
        let mut render = |scale, source: &mut TreeSource<Label>| {
            source.update(|view| view.0 = scale);
            let mut scene = Scene::new();
            source
                .render_frame(&mut scene, &mut tcx, (140, 100), 1.5)
                .unwrap();
            let mut text = scene.flattened();
            let before = text.commands.iter().find_map(|command| match command {
                PaintCommand::GlyphRun { hint, .. } if !native => Some(*hint),
                PaintCommand::Paragraph { request, .. } if native => Some(!request.raster_unhinted),
                _ => None,
            });
            assert_eq!(before, Some(scale == 1.));
            let actual = renderer
                .render_scene(&text, [210, 150], [0.; 4], false)
                .unwrap();
            for command in text.commands.iter_mut() {
                match command {
                    PaintCommand::GlyphRun { hint, .. } => *hint = true,
                    PaintCommand::Paragraph { request, .. } => {
                        std::sync::Arc::make_mut(request).raster_unhinted = false
                    }
                    _ => {}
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
        // CoreText draws line bitmaps without a separate hinting mode.
        if !native || !cfg!(target_os = "macos") {
            assert!(small != fitted_small || large != fitted_large);
        }
        assert!(coverage(&large) > coverage(&small));
        let (rest_again, _) = render(1., &mut source);
        assert_eq!(rest, rest_again);
    }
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
        crate::render_fixture::render_full(&mut renderer, &scene, [210, 150])
    };
    assert!(
        [1.02, 1.065]
            .into_iter()
            .any(|scale| draw(scale, true) != draw(scale, false))
    );
}

#[cfg(all(
    feature = "system-text",
    any(target_os = "linux", target_os = "macos", target_os = "windows")
))]
#[test]
#[ignore = "requires a working wgpu adapter and system fonts"]
fn native_digits_and_multiline_strikes_survive_style_changes() {
    struct Label(bool, bool);
    impl TreeView for Label {
        #[component]
        fn show(&mut self, ui: &mut Ui<'_>) {
            let spans = [plico::TextSpan {
                range: 1..8,
                weight: 400,
                italic: false,
                font_size_percent: None,
                strikethrough: self.1,
                color: None,
            }];
            column().size_full().show(ui, |ui| {
                text("0111\n8880")
                    .font_size(24.)
                    .tabular_nums(self.0)
                    .spans(&spans)
                    .show(ui);
                fmt!("{}", 42).tabular_nums(self.0).show(ui);
            });
        }
    }
    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    let mut context = TextContext::new();
    renderer.configure_text(&mut context, 1.).unwrap();
    let mut source = TreeSource::new(Label(false, false));
    let mut frame = |digits, strike| {
        source.update(|view| *view = Label(digits, strike));
        let mut scene = Scene::new();
        source
            .render_frame(&mut scene, &mut context, (240, 128), 1.)
            .unwrap();
        let scene = scene.flattened();
        let mut paragraphs = scene.commands.iter().filter_map(|cmd| match cmd {
            PaintCommand::Paragraph { request, .. } => Some(request),
            _ => None,
        });
        let first = paragraphs.next().expect("native rich text");
        assert_eq!(first.tabular_nums, digits);
        assert_eq!(first.runs[0].strikethrough, strike);
        assert_eq!(
            paragraphs
                .next()
                .expect("native formatted text")
                .tabular_nums,
            digits
        );
        let pixels = renderer
            .render_scene(&scene, [240, 128], [0.; 4], false)
            .unwrap();
        (first.fingerprint(), pixels)
    };
    let plain = frame(false, false);
    let numeric = frame(true, false);
    assert_ne!(plain.0, numeric.0);
    let struck = frame(true, true);
    let mut rows = Vec::new();
    for (y, (before, after)) in numeric
        .1
        .as_chunks::<{ 240 * 4 }>()
        .0
        .iter()
        .zip(struck.1.as_chunks::<{ 240 * 4 }>().0.iter())
        .enumerate()
    {
        if before != after {
            rows.push(y);
        }
    }
    assert!(
        rows.windows(2).any(|pair| pair[1] - pair[0] > 8),
        "expected two distinct strikes, changed rows: {rows:?}"
    );
    assert_eq!(frame(false, false), plain);
}

#[cfg(all(
    feature = "system-text",
    any(target_os = "linux", target_os = "windows", target_os = "macos")
))]
#[test]
fn native_control_labels_use_the_shared_headless_system() {
    struct Labels(bool);
    impl TreeView for Labels {
        #[component]
        fn show(&mut self, ui: &mut Ui<'_>) {
            column().size_full().show(ui, |ui| {
                button("Apply").show(ui);
                checkbox("Include", &mut self.0).show(ui);
                switch("Enable", &mut self.0).show(ui);
                numeric_text("2048", false).show(ui);
                form().show(ui, |ui| {
                    field("Field").show(ui, |ui| {
                        text("Content").show(ui);
                    });
                });
            });
        }
    }
    let mut context = TextContext::new();
    let system = plico_text::TextSystem::new().unwrap();
    context.set_paragraph_engine(Box::new(system.clone()));
    let mut source = TreeSource::new(Labels(false));
    let mut scene = Scene::new();
    source
        .render_frame(&mut scene, &mut context, (480, 400), 1.)
        .unwrap();
    assert_eq!(context.take_native_paragraph_error(), None);
    let scene = scene.flattened();
    let labels: Vec<_> = scene
        .commands
        .iter()
        .filter_map(|cmd| match cmd {
            PaintCommand::Paragraph { request, .. } => Some(request.text.as_ref()),
            _ => None,
        })
        .collect();
    for expected in ["Apply", "Include", "Enable", "2048", "Field", "Content"] {
        assert!(
            labels.contains(&expected),
            "{expected} missing in {labels:?}"
        );
    }
    assert!(system.cache_stats().layouts >= labels.len());
    assert_eq!(context.cache_entries(), (0, 0));
    let stats = context.take_text_stats();
    assert_eq!(stats.fallbacks(), 0);
    assert_eq!(stats.native, stats.native_hits + stats.native_misses);
    assert!(stats.native_misses > 0);
    for _ in 0..2 {
        context.layout_label("Repeated".into(), 14., 400., [0; 4], None, false);
    }
    let repeat = context.take_text_stats();
    assert_eq!((repeat.native_hits, repeat.native_misses), (1, 1));
    assert_eq!(repeat.hit_rate(), Some(0.5));
    context.layout_label("one\ntwo".into(), 14., 400., [0; 4], Some(100.), true);
    let multiline = context.take_text_stats();
    assert_eq!(multiline.multiline, 1);
    assert_eq!(multiline.fallbacks(), 1);
}

#[cfg(all(
    feature = "system-text",
    any(target_os = "linux", target_os = "windows", target_os = "macos")
))]
#[test]
#[ignore = "requires a working wgpu adapter and fonts"]
fn rejected_native_layout_falls_back_per_paragraph_and_renders() {
    use plico_text::{
        FontAsset, NativeParagraph, ParagraphEngine, ParagraphError, ParagraphRequest, TextSystem,
    };
    use std::{rc::Rc, sync::Arc};
    struct RejectOne(TextSystem);
    impl ParagraphEngine for RejectOne {
        fn supports_editing(&self) -> bool {
            true
        }
        fn name(&self) -> &'static str {
            "reject-one"
        }
        fn layout(
            &mut self,
            request: Arc<ParagraphRequest>,
        ) -> Result<Rc<dyn NativeParagraph>, ParagraphError> {
            if request.text.as_ref() == "Portable" {
                return Err(ParagraphError {
                    message: "test rejection".into(),
                });
            }
            self.0.layout(request)
        }
        fn register_font(&mut self, asset: &FontAsset) {
            self.0.register_font(asset).unwrap();
        }
        fn clear(&mut self) {
            self.0.clear();
        }
    }
    struct Mixed;
    impl TreeView for Mixed {
        #[component]
        fn show(&mut self, ui: &mut Ui<'_>) {
            column().size_full().show(ui, |ui| {
                text("Portable").font_size(24.).show(ui);
                text("Native").font_size(24.).show(ui);
            });
        }
    }
    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    let mut context = TextContext::new();
    renderer.configure_text(&mut context, 1.).unwrap();
    context.set_paragraph_engine(Box::new(RejectOne(TextSystem::new().unwrap())));
    let mut scene = Scene::new();
    TreeSource::new(Mixed)
        .render_frame(&mut scene, &mut context, (320, 120), 1.)
        .unwrap();
    assert!(
        context
            .take_native_paragraph_error()
            .unwrap()
            .contains("test rejection")
    );
    let stats = context.take_text_stats();
    assert!(stats.native > 0 && stats.rejected > 0);
    assert_eq!(stats.fallbacks(), stats.rejected);
    let mut request = ParagraphRequest::new("123", 14.);
    request.tabular_nums = true;
    context.shape_paragraph(request.clone());
    context.portable_paragraph(request);
    let other = context.take_text_stats();
    assert_eq!(
        (other.unsupported, other.explicit, other.fallbacks()),
        (1, 1, 1)
    );
    let scene = scene.flattened();
    assert!(
        scene
            .commands
            .iter()
            .any(|cmd| matches!(cmd, PaintCommand::GlyphRun { .. }))
    );
    let mut labels = Vec::new();
    for cmd in &scene.commands {
        if let PaintCommand::Paragraph { request, .. } = cmd {
            labels.push(request.text.as_ref());
        }
    }
    assert_eq!(labels, ["Native"]);
    let pixels = renderer
        .render_scene(&scene, [320, 120], [0.; 4], false)
        .unwrap();
    assert!(pixels.as_chunks::<4>().0.iter().any(|px| px[3] != 0));
}
