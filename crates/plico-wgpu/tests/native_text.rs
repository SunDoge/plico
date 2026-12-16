#![cfg(all(feature = "system-text", target_os = "linux"))]

use crate::key_events;
#[path = "../../../tests/support/wheel.rs"]
mod wheel_events;

use crate::render_fixture::{render_full, render_incremental, render_on_white, renderer_pair};
use crate::scene_fixture::{clip_rect, fill_rect};
use kurbo::{Affine, Circle};
use peniko::Color as PaintColor;
use plico_renderer::{
    FrameSource, PaintCommand, Scene, TextContext, paragraph::request_from_paint, style::Paint,
};
use plico_wgpu::Renderer;
use std::sync::Arc;

fn configured_text(renderer: &mut Renderer, scale: f64) -> TextContext {
    let mut text = TextContext::new();
    renderer.configure_text(&mut text, scale).unwrap();
    text
}

#[test]
#[ignore = "requires a working wgpu adapter"]
fn static_paragraph_reuses_preparation_when_its_clip_changes() {
    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    let mut text = configured_text(&mut renderer, 1.);
    let request = Arc::new(
        request_from_paint(
            &Paint {
                text: Some("Clipped label".into()),
                font_size: 20.,
                ..Default::default()
            },
            None,
        )
        .unwrap(),
    );
    let scene = |width, y| {
        let mut scene = Scene::new();
        clip_rect(&mut scene, [0., 0., width, 32.]);
        scene.commands.push(PaintCommand::Paragraph {
            request: request.clone(),
            transform: Affine::translate((2., y)),
        });
        scene.pop_layer();
        scene
    };
    let size = [160, 32];
    let render = |renderer: &mut Renderer, scene: &Scene| render_full(renderer, scene, size);
    let full = render(&mut renderer, &scene(160., 2.));
    let stats = renderer.paragraph_cache_stats();
    let narrow = scene(40., 2.);
    let clipped = render(&mut renderer, &narrow);
    assert_ne!(full, clipped);
    assert_eq!(renderer.paragraph_cache_stats().hits, stats.hits);
    assert_eq!(renderer.paragraph_cache_stats().misses, stats.misses);

    let moved = scene(40., 7.75);
    let translated = render(&mut renderer, &moved);
    assert_ne!(translated, clipped);
    assert_eq!(renderer.paragraph_cache_stats().hits, stats.hits);
    assert_eq!(renderer.paragraph_cache_stats().misses, stats.misses);

    text.clear_caches();
    assert_eq!(render(&mut renderer, &moved), translated);
    assert_eq!(renderer.paragraph_cache_stats().misses, stats.misses + 1);
}

#[test]
#[ignore = "requires a working wgpu adapter and system fonts"]
fn native_text_respects_nonrectangular_clip_without_whole_layout_rasterization() {
    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    let text = configured_text(&mut renderer, 1.);
    let mut scene = Scene::new();
    scene.push_clip_layer(Affine::IDENTITY, &Circle::new((32., 32.), 16.));
    let request = request_from_paint(
        &Paint {
            text: Some("WWWWWWWW".into()),
            font_size: 24.,
            ..Default::default()
        },
        None,
    )
    .unwrap();
    scene.commands.push(PaintCommand::Paragraph {
        request: Arc::new(request),
        transform: Affine::translate((0., 16.)),
    });
    scene.pop_layer();
    let actual = render_incremental(&mut renderer, &scene, [96, 64]);
    assert!(actual.iter().any(|v| *v > 0));
    for y in 0..64 {
        for x in 0..96 {
            if !(15..49).contains(&x) || !(15..49).contains(&y) {
                assert_eq!(actual[(y * 96 + x) * 4 + 3], 0);
            }
        }
    }
    assert_eq!(text.cache_entries(), (0, 0));
}

#[test]
#[ignore = "requires a working wgpu adapter and system fonts"]
fn native_input_uses_one_geometry_for_drawing_editing_and_ime_at_multiple_dpi() {
    use plico_renderer::{ImeEvent, Modifiers, SemanticAction, SemanticRole, UiEvent};
    #[derive(Default)]
    struct Form {
        value: String,
    }
    impl plico_tree::TreeView for Form {
        fn show(&mut self, ui: &mut plico_tree::Ui<'_>) {
            plico_tree::widgets::text_input("Native input", &mut self.value).show(ui);
        }
    }
    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    for scale in [1., 1.25, 2.] {
        let mut text = configured_text(&mut renderer, scale);
        let mut source =
            plico_tree::TreeSource::with_clock(Form::default(), plico::VirtualClock::default());
        let mut scene = Scene::new();
        source.prepare_for_event(&mut text).unwrap();
        source
            .render_frame(&mut scene, &mut text, (320, 100), scale)
            .unwrap();
        let size = [(320. * scale) as u32, (100. * scale) as u32];
        render_on_white(&mut renderer, &scene, size, true);
        let id = source
            .semantics()
            .node_by_role(SemanticRole::TextInput, "Native input", None)
            .unwrap()
            .id;
        assert!(source.handle_semantic_action(SemanticAction::Focus { target: id }));
        let value = "你好🙂 e\u{301} العربية";
        assert!(source.handle_event(UiEvent::Paste(value.into())).handled);
        source.prepare_for_event(&mut text).unwrap();
        source
            .render_frame(&mut scene, &mut text, (320, 100), scale)
            .unwrap();
        let mut oracle = pollster::block_on(Renderer::new()).unwrap();
        oracle
            .configure_text(&mut TextContext::new(), scale)
            .unwrap();
        let expected = render_on_white(&mut oracle, &scene, size, false);
        let actual = render_on_white(&mut renderer, &scene, size, true);
        assert_eq!(actual, expected, "input damage left stale pixels");
        assert_eq!(source.view().value, value);
        assert!(scene.flattened().commands.iter().any(|c|matches!(c,PaintCommand::Paragraph { request,.. } if request.text.as_ref()==value)),"committed input not painted");
        assert!(text.take_native_paragraph_error().is_none());
        assert_eq!(text.cache_entries(), (0, 0), "input fell back to Parley");
        assert!(
            !scene
                .flattened()
                .commands
                .iter()
                .any(|c| matches!(c, PaintCommand::GlyphRun { .. }))
        );
        let ime = source.ime_state().unwrap();
        assert_eq!(ime.surrounding_cursor, value.len());
        assert!((ime.cursor_area[2] - ime.cursor_area[0] - 1. / scale).abs() < 0.001);
        let size = [(320. * scale) as u32, (100. * scale) as u32];
        render_on_white(&mut renderer, &scene, size, true);
        source.handle_event(UiEvent::Ime(ImeEvent::Preedit {
            text: "にほん".into(),
            cursor: None,
        }));
        source.prepare_for_event(&mut text).unwrap();
        source
            .render_frame(&mut scene, &mut text, (320, 100), scale)
            .unwrap();
        assert_eq!(source.view().value, value, "preedit became committed text");
        assert!(scene.flattened().commands.iter().any(
            |c| matches!(c,PaintCommand::Paragraph {request,..} if request.text.ends_with("にほん"))
        ));
        render_on_white(&mut renderer, &scene, size, true);
        source.handle_event(UiEvent::Ime(ImeEvent::Commit("日本".into())));
        source.prepare_for_event(&mut text).unwrap();
        source
            .render_frame(&mut scene, &mut text, (320, 100), scale)
            .unwrap();
        assert_eq!(source.view().value, format!("{value}日本"));
        let key = |value: &str| key_events::press(value, Modifiers::CONTROL);
        source.handle_event(key("a"));
        source.prepare_for_event(&mut text).unwrap();
        source
            .render_frame(&mut scene, &mut text, (320, 100), scale)
            .unwrap();
        render_on_white(&mut renderer, &scene, size, true);
        assert!(
            matches!(source.handle_event(key("c")).clipboard,Some(plico_renderer::ClipboardRequest::Write(text)) if text==format!("{value}日本"))
        );
    }
}

#[test]
#[ignore = "requires a working wgpu adapter and system fonts"]
fn native_password_input_shapes_only_masked_presentation() {
    use plico_renderer::{SemanticAction, SemanticRole, UiEvent};
    struct Form {
        buffer: plico::TextBuffer,
        reveal: bool,
    }
    impl plico_tree::TreeView for Form {
        fn show(&mut self, ui: &mut plico_tree::Ui<'_>) {
            plico_tree::widgets::password_input("Password", &self.buffer)
                .password_visible(self.reveal)
                .show(ui);
        }
    }
    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    let mut text = configured_text(&mut renderer, 1.);
    let mut source = plico_tree::TreeSource::with_clock(
        Form {
            buffer: plico::TextBuffer::secret(),
            reveal: false,
        },
        plico::VirtualClock::default(),
    );
    let mut scene = Scene::new();
    source
        .render_frame(&mut scene, &mut text, (320, 100), 1.)
        .unwrap();
    let id = source
        .semantics()
        .node_by_role(SemanticRole::TextInput, "Password", None)
        .unwrap()
        .id;
    assert!(source.handle_semantic_action(SemanticAction::Focus { target: id }));
    assert!(
        source
            .handle_event(UiEvent::Paste("private🙂value".into()))
            .handled
    );
    source
        .render_frame(&mut scene, &mut text, (320, 100), 1.)
        .unwrap();
    let flat = scene.flattened();
    let paragraphs: Vec<_> = flat
        .commands
        .iter()
        .filter_map(|command| match command {
            PaintCommand::Paragraph { request, .. } => Some(request),
            _ => None,
        })
        .collect();
    assert!(!paragraphs.is_empty());
    assert!(
        paragraphs
            .iter()
            .all(|request| request.text.as_ref() == "•••••••••••••")
    );
    assert_eq!(source.ime_state().unwrap().surrounding_text, "");
    assert_eq!(text.cache_entries(), (0, 0));
    let masked = render_on_white(&mut renderer, &scene, [320, 100], true);

    source.update(|view| view.reveal = true);
    source
        .render_frame(&mut scene, &mut text, (320, 100), 1.)
        .unwrap();
    assert!(scene.flattened().commands.iter().all(|command| {
        !matches!(
            command,
            PaintCommand::Paragraph { .. } | PaintCommand::MovingParagraph { .. }
        )
    }));
    assert!(source.ime_state().unwrap().surrounding_text.is_empty());
    let revealed = render_on_white(&mut renderer, &scene, [320, 100], true);
    assert_ne!(masked, revealed);
}

#[test]
#[ignore = "requires a working wgpu adapter and system fonts"]
fn native_scroll_matches_full_replay_and_reuses_warm_glyphs_across_dpi() {
    use plico_renderer::{Point, WheelDeltaMode};
    use std::time::Duration;

    use plico_tree::{NodeId, TreeSource, prelude::*};

    #[derive(Default)]
    struct ScrollPage {
        shows: usize,
        first: Option<NodeId>,
    }

    impl TreeView for ScrollPage {
        fn show(&mut self, ui: &mut Ui<'_>) {
            self.shows += 1;
            scroll().size(280., 108.).gap(3.).show(ui, |ui| {
                for id in 0..60_u64 {
                    let label = text("abc S 中文 日本語 0123456789")
                        .key(id)
                        .font_size(14.)
                        .show_id(ui);
                    if id == 0 {
                        self.first = Some(label);
                    }
                }
            });
        }
    }

    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    let mut oracle = pollster::block_on(Renderer::new()).unwrap();
    for scale in [1., 1.25, 1.5, 2., 1.] {
        let mut text = configured_text(&mut renderer, scale);
        oracle
            .configure_text(&mut TextContext::new(), scale)
            .unwrap();
        let clock = plico::VirtualClock::default();
        let mut source = TreeSource::with_clock(ScrollPage::default(), clock.clone());
        let mut scene = Scene::new();
        source
            .render_frame(&mut scene, &mut text, (320, 160), scale)
            .unwrap();
        let size = [(320. * scale) as u32, (160. * scale) as u32];
        render_on_white(&mut renderer, &scene, size, true);
        let position = Point { x: 20., y: 20. };
        let shows = source.view().shows;
        let first = source.view().first.unwrap();
        let initial_y = source.tree.rect_of(first).unwrap().y0;
        let mut warmed = None;
        let mut max_scroll = 0_f64;
        for frame in 0..48 {
            if frame % 12 == 0 {
                source.prepare_for_event(&mut text).unwrap();
                assert!(
                    source
                        .handle_event(wheel_events::scroll(
                            position,
                            [0., if frame % 24 == 0 { 96. } else { -96. }],
                            WheelDeltaMode::Pixel,
                        ))
                        .handled
                );
            }
            clock.advance(Duration::from_millis(16)).unwrap();
            source
                .render_frame(&mut scene, &mut text, (320, 160), scale)
                .unwrap();
            max_scroll = max_scroll.max(initial_y - source.tree.rect_of(first).unwrap().y0);
            let expected = render_on_white(&mut oracle, &scene, size, false);
            let actual = render_on_white(&mut renderer, &scene, size, true);
            assert_eq!(
                actual, expected,
                "scroll damage mismatch: scale={scale} frame={frame}"
            );
            assert!(text.take_native_paragraph_error().is_none());
            if frame == 23 {
                warmed = Some(renderer.text_stats());
            }
        }
        assert!(max_scroll > 20., "fixture did not scroll at scale={scale}");
        let warm = warmed.unwrap();
        let end = renderer.text_stats();
        assert_eq!(
            end.uploaded_bytes, warm.uploaded_bytes,
            "warm scroll uploaded glyphs at scale={scale}"
        );
        assert_eq!(end.recycled_frames, warm.recycled_frames);
        assert_eq!(source.view().shows, shows, "scroll redeclared the page");
        assert_eq!(text.cache_entries(), (0, 0), "Parley fallback was used");
    }
}

#[test]
#[ignore = "requires a working wgpu adapter and system fonts"]
fn rich_paragraph_colors_typography_and_damage_share_native_geometry() {
    use plico_renderer::text::TextRun;
    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    let mut oracle = pollster::block_on(Renderer::new()).unwrap();
    let paint = Paint {
        text: Some("ABC 日本語 XYZ".into()),
        font_size: 20.,
        ..Paint::default()
    };
    let mut request = request_from_paint(&paint, None).unwrap();
    request.color = [0, 0, 0, 255];
    request.runs = vec![
        TextRun {
            range: 0..3,
            font_size: 20.,
            font_weight: 400.,
            font_italic: false,
            line_height: None,
            strikethrough: false,
            color: [255, 0, 0, 255],
        },
        TextRun {
            range: 4..13,
            font_size: 28.,
            font_weight: 700.,
            font_italic: false,
            line_height: Some((1.5, true)),
            strikethrough: false,
            color: [0, 255, 0, 255],
        },
        TextRun {
            range: 14..17,
            font_size: 20.,
            font_weight: 400.,
            font_italic: true,
            line_height: None,
            strikethrough: false,
            color: [0, 0, 255, 128],
        },
    ]
    .into();
    for scale in [1., 1.25, 2.] {
        let mut text = configured_text(&mut renderer, scale);
        let original = text.native_paragraph(Arc::new(request.clone())).unwrap();
        assert!(original.metrics().height >= 42.);
        let mut enlarged = request.clone();
        Arc::make_mut(&mut enlarged.runs)[0].font_size = 40.;
        let enlarged = text.native_paragraph(Arc::new(enlarged)).unwrap();
        assert!(enlarged.metrics().width > original.metrics().width);
        for byte in [0, 3, 4, 7, 10, 13, 14, 17] {
            let rect = original.caret_rect(byte).unwrap();
            assert!(rect.iter().all(|v| v.is_finite()));
            assert!(
                request
                    .text
                    .is_char_boundary(original.hit_test(rect[0], rect[1]))
            );
        }
        let mut uploads = None;
        for recolor in [false, true, false] {
            let mut current = request.clone();
            if recolor {
                Arc::make_mut(&mut current.runs)[0].color = [255, 0, 255, 255];
            }
            let measured = text.native_paragraph(Arc::new(current.clone())).unwrap();
            assert_eq!(measured.metrics().width, original.metrics().width);
            assert_eq!(measured.metrics().height, original.metrics().height);
            let mut scene = Scene::new();
            scene.commands.push(PaintCommand::Paragraph {
                request: Arc::new(current),
                transform: Affine::scale(scale) * Affine::translate((8., 8.)),
            });
            let size = [(320. * scale) as u32, (100. * scale) as u32];
            let expected = render_full(&mut oracle, &scene, size);
            let actual = render_incremental(&mut renderer, &scene, size);
            assert_eq!(actual, expected, "rich text damage at scale={scale}");
            let has = |channel: usize| {
                actual
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .any(|p| p[channel] > 20 && p[(channel + 1) % 3] == 0)
            };
            assert!(has(0) && has(1) && has(2), "span colors were lost");
            assert!(
                actual
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .filter(|p| p[2] > 0 && p[0] == 0 && p[1] == 0)
                    .all(|p| p[3] <= 128),
                "span alpha was lost"
            );
            let bytes = renderer.text_stats().uploaded_bytes;
            if let Some(warm) = uploads {
                assert_eq!(bytes, warm, "recolor uploaded glyphs");
            }
            uploads = Some(bytes);
        }
        let mut invalid = request.clone();
        Arc::make_mut(&mut invalid.runs)[1].range.start = 5;
        assert!(text.native_paragraph(Arc::new(invalid)).is_none());
        assert!(text.take_native_paragraph_error().is_some());
    }
}

#[test]
#[ignore = "requires a working wgpu adapter and system fonts"]
fn application_font_registered_before_or_after_provider_survives_dpi_changes() {
    use plico_renderer::text::FontAsset;
    let asset = FontAsset::from_static(include_bytes!(
        "../../../backend/examples/web-preview/public/DejaVuSans.ttf"
    ))
    .with_family("Plico Wgpu Private Fixture");
    let paint = Paint {
        text: Some("Private font Wi 中文".into()),
        font_family: Some("Plico Wgpu Private Fixture".into()),
        font_size: 20.,
        ..Paint::default()
    };
    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    let mut first_metrics = None;
    for before in [true, false] {
        let mut text = TextContext::new();
        if before {
            assert!(text.register_font(&asset));
        }
        renderer.configure_text(&mut text, 1.).unwrap();
        if !before {
            assert!(text.register_font(&asset));
        }
        for scale in [1., 1.25, 1.5, 2., 1.] {
            renderer.configure_text(&mut text, scale).unwrap();
            let request = Arc::new(text.paragraph_request(&paint, None).unwrap());
            let paragraph = text.native_paragraph(request.clone()).unwrap();
            if scale == 1. {
                let width = paragraph.metrics().width;
                if let Some(first) = first_metrics {
                    assert_eq!(width, first);
                }
                first_metrics = Some(width);
            }
            let mut scene = Scene::new();
            scene.commands.push(PaintCommand::Paragraph {
                request,
                transform: Affine::scale(scale) * Affine::translate((8., 8.)),
            });
            let size = [(300. * scale) as u32, (80. * scale) as u32];
            let full = render_full(&mut renderer, &scene, size);
            let partial = render_incremental(&mut renderer, &scene, size);
            assert_eq!(partial, full);
            let uploads = renderer.text_stats().uploaded_bytes;
            assert!(renderer.paragraph_cache_stats().layouts > 0);
            renderer.trim_text_cache();
            assert_eq!(renderer.paragraph_cache_stats().layouts, 0);
            assert_eq!(renderer.paragraph_cache_stats().rust_payload_bytes, 0);
            assert_eq!(renderer.paragraph_cache_stats().fonts, 1);
            assert_eq!(
                renderer.paragraph_cache_stats().font_bytes,
                asset.bytes().len()
            );
            assert_eq!(renderer.text_stats().cached_glyphs, 0);
            assert_eq!(renderer.text_stats().atlas_cpu_bytes, 0);
            assert_eq!(renderer.text_stats().atlas_gpu_bytes, 4);
            assert!(paragraph.caret_rect(1).is_some());
            let restored = render_incremental(&mut renderer, &scene, size);
            assert_eq!(restored, full, "trim broke a retained scene/font");
            assert!(renderer.text_stats().uploaded_bytes > uploads);
            assert!(partial.as_chunks::<4>().0.iter().any(|p| p[3] > 0));
            assert!(text.take_native_paragraph_error().is_none());
        }
    }
}

#[test]
#[ignore = "requires a working wgpu adapter and system fonts"]
fn clipped_native_lines_keep_full_layout_pixels_and_damage_when_limit_changes() {
    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    let mut oracle = pollster::block_on(Renderer::new()).unwrap();
    let paint = Paint {
        text: Some("First paragraph with wrapping words 日本語.\n\nSecond paragraph with more content and 中文文字.\nThird paragraph.".into()),
        font_size: 18., ..Paint::default()
    };
    let base = request_from_paint(&paint, Some(130.)).unwrap();
    for scale in [1., 1.25, 2.] {
        let mut text = configured_text(&mut renderer, scale);
        let size = [(240. * scale) as u32, (260. * scale) as u32];
        let transform = Affine::scale(scale) * Affine::translate((8., 8.));
        let mut complete = Scene::new();
        complete.commands.push(PaintCommand::Paragraph {
            request: Arc::new(base.clone()),
            transform,
        });
        let complete_pixels = render_full(&mut oracle, &complete, size);
        for limit in [1, 2, 3, 1, 0, 2] {
            let mut request = base.clone();
            request.max_lines = limit;
            request.ellipsis = false;
            let paragraph = text.native_paragraph(Arc::new(request.clone())).unwrap();
            let height = paragraph.metrics().height;
            let mut scene = Scene::new();
            scene.commands.push(PaintCommand::Paragraph {
                request: Arc::new(request),
                transform,
            });
            let expected = render_full(&mut oracle, &scene, size);
            let actual = render_incremental(&mut renderer, &scene, size);
            assert_eq!(
                actual, expected,
                "line-limit damage: scale={scale}, limit={limit}"
            );
            let stride = size[0] as usize * 4;
            let prefix_rows =
                (((8. + f64::from(height)) * scale).floor() as usize).min(size[1] as usize);
            assert_eq!(
                &actual[..prefix_rows * stride],
                &complete_pixels[..prefix_rows * stride],
                "visible lines were reshaped"
            );
            if limit > 0 {
                let hidden_rows =
                    (((8. + f64::from(height)) * scale).ceil() as usize + 4).min(size[1] as usize);
                assert!(
                    actual[hidden_rows * stride..].iter().all(|v| *v == 0),
                    "hidden lines painted"
                );
            }
            assert!(text.take_native_paragraph_error().is_none());
        }
    }
}

#[test]
#[ignore = "requires a working wgpu adapter and system fonts"]
fn fractional_text_damage_matches_full_replay_at_phase_and_clip_boundaries() {
    let (mut partial, mut full) = renderer_pair();
    let request = Arc::new(
        request_from_paint(
            &Paint {
                text: Some("Sss 中文 日本語".into()),
                font_size: 15.,
                ..Default::default()
            },
            None,
        )
        .unwrap(),
    );
    let size = [360, 150];
    for scale in [1., 1.25, 1.5, 2.] {
        let mut text = configured_text(&mut partial, scale);
        full.configure_text(&mut TextContext::new(), scale).unwrap();
        let mut saw_partial = false;
        for (frame, offset) in [0., 0.12, 0.13, 0.37, 0.38, 0.49, 0.5, -0.13, -30., 0.]
            .into_iter()
            .enumerate()
        {
            let mut scene = Scene::new();
            clip_rect(&mut scene, [12.25, 20.5, 310.75, 94.25]);
            // The penultimate frame removes the text; the last restores it.
            if frame != 8 {
                scene.commands.push(PaintCommand::Paragraph {
                    request: request.clone(),
                    transform: Affine::new([scale, 0., 0., scale, 18. + offset, 31. + offset]),
                });
            }
            scene.pop_layer();
            // Replay must preserve painter order where translucent content overlaps text.
            fill_rect(
                &mut scene,
                PaintColor::from_rgba8(30, 90, 180, 90),
                [64., 15., 98., 110.],
            );
            let expected = render_on_white(&mut full, &scene, size, false);
            let actual = render_on_white(&mut partial, &scene, size, true);
            assert_eq!(
                actual, expected,
                "scale={scale}, frame={frame}, offset={offset}"
            );
            if frame > 0 && partial.scene_damage_coverage(size) < 1. {
                saw_partial = true;
            }
            assert!(text.take_native_paragraph_error().is_none());
        }
        assert!(
            saw_partial,
            "fixture only exercised full redraw at scale={scale}"
        );
    }
}

#[test]
#[ignore = "requires a working wgpu adapter"]
fn nested_translation_reuses_resting_text_atlas_at_fractional_device_scale() {
    use plico_tree::{TreeSource, prelude::*};
    use std::time::Duration;

    struct MotionView {
        moving: bool,
        shows: usize,
    }
    impl TreeView for MotionView {
        fn show(&mut self, ui: &mut Ui<'_>) {
            self.shows += 1;
            let motion = Animation::tween(Duration::from_millis(200), Easing::Linear);
            column()
                .absolute(18., 9.)
                .translate(0.3, 0.6)
                .show(ui, |ui| {
                    column()
                        .translate(if self.moving { 17.5 } else { 0. }, 0.)
                        .show_animated(ui, motion, |ui| {
                            column()
                                .translate(0., if self.moving { 21.25 } else { 0. })
                                .show_animated(ui, motion, |ui| {
                                    text("Resting glyph phase").show(ui);
                                });
                        });
                });
        }
    }

    let scale = 1.25;
    let logical = (240, 96);
    let device = [300, 120];
    let clock = plico::VirtualClock::default();
    let mut source = TreeSource::with_clock(
        MotionView {
            moving: false,
            shows: 0,
        },
        clock.clone(),
    );
    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    let mut text = configured_text(&mut renderer, scale);
    let mut scene = Scene::new();
    let sample = |source: &mut TreeSource<MotionView>,
                  renderer: &mut Renderer,
                  scene: &mut Scene,
                  text: &mut TextContext| {
        source.render_frame(scene, text, logical, scale).unwrap();
        renderer
            .render_scene(scene, device, [0., 0., 0., 1.], false)
            .unwrap()
    };

    let original = sample(&mut source, &mut renderer, &mut scene, &mut text);
    let layout_origin = scene
        .flattened()
        .commands
        .iter()
        .find_map(|command| {
            if let PaintCommand::Paragraph { request, transform } = command
                && request.text.as_ref() == "Resting glyph phase"
            {
                let [_, _, _, _, x, y] = transform.as_coeffs();
                Some([x, y])
            } else {
                None
            }
        })
        .unwrap();
    source.update(|view| view.moving = true);
    let mut previous = sample(&mut source, &mut renderer, &mut scene, &mut text);
    let glyphs = renderer.text_stats().cached_glyphs;
    let shows = source.view().shows;

    for ms in [29, 61, 107, 153, 199] {
        clock.set(Duration::from_millis(ms)).unwrap();
        let pixels = sample(&mut source, &mut renderer, &mut scene, &mut text);
        let resting = scene
            .flattened()
            .commands
            .iter()
            .find_map(|command| {
                if let PaintCommand::MovingParagraph {
                    transform, offset, ..
                } = command
                {
                    let [_, _, _, _, x, y] = transform.as_coeffs();
                    Some([x - offset[0], y - offset[1]])
                } else {
                    None
                }
            })
            .unwrap();
        assert!(
            resting
                .iter()
                .zip(layout_origin)
                .all(|(x, y)| (x - y).abs() < 1e-8)
        );
        assert_eq!(renderer.text_stats().cached_glyphs, glyphs);
        assert_eq!(source.view().shows, shows);
        assert_eq!(source.tree.last_layout_runs(), 0);
        assert_ne!(pixels, previous);
        previous = pixels;
    }

    assert!(source.has_anim());
    source.update(|view| view.moving = false);
    sample(&mut source, &mut renderer, &mut scene, &mut text);
    clock.set(Duration::from_millis(400)).unwrap();
    let returned = sample(&mut source, &mut renderer, &mut scene, &mut text);
    assert!(!source.has_anim());
    assert!(scene.flattened().commands.iter().any(|command| {
        matches!(command, PaintCommand::Paragraph { request, .. }
            if request.text.as_ref() == "Resting glyph phase")
    }));
    assert_eq!(returned, original);
    assert_eq!(renderer.text_stats().cached_glyphs, glyphs);
}

#[path = "native_text/fractional.rs"]
mod fractional;
