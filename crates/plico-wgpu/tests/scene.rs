#![cfg(all(feature = "system-text", target_os = "linux"))]

use crate::render_fixture::{render_full, render_incremental, render_on_white};

use crate::image_fixture::rgba8_image;

use crate::scene_fixture::{clip_rect, fill_rect};
use crate::target_fixture::texture_2d;
use kurbo::{Affine, Circle, Rect, Shape};
use peniko::{Color as PaintColor, Fill};
use plico_renderer::{
    FrameSource, PaintCommand, Scene, TextContext, paragraph::ParagraphRequest, style::Paint,
};
use plico_wgpu::{Error, Renderer};
use std::sync::Arc;
struct View {
    value: i32,
}

#[test]
#[ignore = "requires a working wgpu adapter"]
fn external_gpu_surface_participates_in_scene_composition() {
    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    let gpu = renderer.external_gpu_context();
    let texture = texture_2d(
        &gpu.device,
        "external surface test",
        [8, 8],
        wgpu::TextureFormat::Rgba8Unorm,
        wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
    );
    let resource = Arc::new(plico_wgpu::ExternalTexture::new(texture, [8, 8]));
    let upload = |color: [u8; 4]| {
        let texture = resource.texture();
        gpu.queue.write_texture(
            texture.as_image_copy(),
            &color.repeat(8 * 8),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(8 * 4),
                rows_per_image: Some(8),
            },
            texture.size(),
        );
    };
    let external_scene = |revision| {
        let mut scene = Scene::new();
        scene.draw_external_surface(
            plico_renderer::ExternalSurface::new(7, revision, [8, 8], "wgpu", resource.clone()),
            Affine::translate((8., 8.)) * Affine::scale(2.),
            1.,
        );
        scene
    };
    upload([255; 4]);
    let pixels = renderer
        .render_scene(&external_scene(1), [32, 32], [0., 0., 0., 1.], false)
        .unwrap();
    let center = (16 * 32 + 16) * 4;
    assert_eq!(&pixels[center..center + 4], &[255, 255, 255, 255]);

    let id = plico_renderer::ShaderEffectId::new();
    let source = plico_renderer::ShaderEffectSource::with_backdrop(
        "fn plico_effect(uv: vec2f) -> vec4f { return plico_backdrop_at(uv); }",
        true,
    )
    .unwrap();
    let mut text = TextContext::new();
    let mut paint = plico_renderer::widget::PaintContext::new(8., 8., 1., &mut text);
    paint.draw_shader_effect(id, source, 0., [].into());
    let backdrop = paint.finish();
    for (revision, color) in [(1, [255; 4]), (2, [255, 64, 255, 255])] {
        upload(color);
        let mut frame = external_scene(revision);
        frame.append_scene(backdrop.clone(), Affine::translate((12., 12.)));
        let pixels = renderer
            .render_scene(&frame, [32, 32], [0., 0., 0., 1.], true)
            .unwrap();
        assert_eq!(&pixels[center..center + 4], &color);
        assert_eq!(renderer.batch_stats().backdrop_copies, 1);
    }
}

#[test]
#[ignore = "requires a working wgpu adapter"]
fn copied_external_gpu_surface_participates_in_scene_composition() {
    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    let gpu = renderer.external_gpu_context();
    let make = |label, usage| {
        texture_2d(
            &gpu.device,
            label,
            [640, 360],
            wgpu::TextureFormat::Rgba8Unorm,
            usage,
        )
    };
    let source = make(
        "copied external source",
        wgpu::TextureUsages::COPY_SRC | wgpu::TextureUsages::COPY_DST,
    );
    let target = make(
        "copied external target",
        wgpu::TextureUsages::COPY_DST
            | wgpu::TextureUsages::COPY_SRC
            | wgpu::TextureUsages::TEXTURE_BINDING,
    );
    let pixel = [78, 78, 253, 255];
    gpu.queue.write_texture(
        source.as_image_copy(),
        &pixel.repeat(640 * 360),
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(640 * 4),
            rows_per_image: Some(360),
        },
        source.size(),
    );
    let mut encoder = gpu.device.create_command_encoder(&Default::default());
    encoder.copy_texture_to_texture(
        source.as_image_copy(),
        target.as_image_copy(),
        source.size(),
    );
    gpu.queue.submit([encoder.finish()]);
    let resource = Arc::new(plico_wgpu::ExternalTexture::new(target, [640, 360]));
    let surface = plico_renderer::ExternalSurface::new(8, 1, [640, 360], "wgpu", resource);
    let mut text = plico_renderer::TextContext::new();
    let mut paint = plico_renderer::PaintContext::new(640., 360., 1., &mut text);
    paint.draw_external_surface_in(surface, [0., 0., 640., 360.]);
    let scene = paint.finish();
    let pixels = renderer
        .render_scene(&scene, [640, 360], [0., 0., 0., 1.], false)
        .unwrap();
    let center = (180 * 640 + 320) * 4;
    assert_eq!(&pixels[center..center + 4], &pixel);
}
impl plico_tree::TreeView for View {
    fn show(&mut self, ui: &mut plico_tree::Ui<'_>) {
        use plico_tree::prelude::*;

        column()
            .padding(16.)
            .gap(8.)
            .background(Color::Panel)
            .show(ui, |ui| {
                text(format!("Count: {}", self.value))
                    .font_size(24.)
                    .show(ui);
                button_base("Increment").show_children(ui, |ui| {
                    text("Increment").show(ui);
                });
            });
    }
}
#[test]
#[ignore = "requires a working wgpu adapter and system fonts"]
fn real_source_shared_scene_uses_native_measurement_and_rejects_unsupported_paint() {
    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    let mut text = TextContext::new();
    renderer.configure_text(&mut text, 1.).unwrap();
    let mut source =
        plico_tree::TreeSource::with_clock(View { value: 0 }, plico::VirtualClock::default());
    let mut scene = Scene::new();
    source
        .render_frame(&mut scene, &mut text, (320, 180), 1.)
        .unwrap();
    assert!(text.take_native_paragraph_error().is_none());
    assert_eq!(text.cache_entries(), (0, 0), "Parley fallback was used");
    let flat = scene.flattened();
    assert!(
        flat.commands
            .iter()
            .any(|c| matches!(c, PaintCommand::Paragraph { .. }))
    );
    assert!(
        !flat
            .commands
            .iter()
            .any(|c| matches!(c, PaintCommand::GlyphRun { .. }))
    );
    let prepared = renderer.prepare_scene(&scene, [320, 180]).unwrap();
    let repeated = renderer.prepare_scene(&scene, [320, 180]).unwrap();
    assert!(std::rc::Rc::ptr_eq(&prepared, &repeated));
    assert_eq!(renderer.scene_prepare_stats(), (1, 1));
    let before = renderer
        .render_items(&prepared.draws(), [320, 180], [1.; 4], 0.)
        .unwrap();
    source.update(|v| v.value = 42);
    source
        .render_frame(&mut scene, &mut text, (320, 180), 1.)
        .unwrap();
    let prepared = renderer.prepare_scene(&scene, [320, 180]).unwrap();
    let after = renderer
        .render_items(&prepared.draws(), [320, 180], [1.; 4], 0.)
        .unwrap();
    assert_ne!(before, after);
    let generation = text.cache_generation();
    renderer.configure_text(&mut text, 1.25).unwrap();
    assert_ne!(generation, text.cache_generation());
    source
        .render_frame(&mut scene, &mut text, (320, 180), 1.25)
        .unwrap();
    assert!(text.take_native_paragraph_error().is_none());
    assert!(
        source.tree.last_layout_runs() > 0,
        "DPI change kept stale text geometry"
    );
    let prepared = renderer.prepare_scene(&scene, [400, 225]).unwrap();
    let dpi = renderer
        .render_items(&prepared.draws(), [400, 225], [1.; 4], 0.)
        .unwrap();
    assert_eq!(dpi.len(), 400 * 225 * 4);
    // A supported command followed by an unsupported one must not silently draw half a frame.
    let mut bad = Scene::new();
    fill_rect(&mut bad, PaintColor::WHITE, [0., 0., 10., 10.]);
    bad.push_layer(
        peniko::BlendMode::new(peniko::Mix::Multiply, peniko::Compose::SrcOver),
        1.,
        Affine::IDENTITY,
        &Circle::new((20., 20.), 8.),
        None,
    );
    bad.pop_layer();
    assert!(matches!(
        renderer.prepare_scene(&bad, [320, 180]),
        Err(Error::Unsupported { command: 1, .. })
    ));
    let mut bad = Scene::new();
    bad.commands.push(PaintCommand::PopLayer);
    assert!(renderer.prepare_scene(&bad, [320, 180]).is_err());
    let plain = ParagraphRequest::from_paint(
        &Paint {
            text: Some("tintable".into()),
            ..Default::default()
        },
        None,
    )
    .unwrap();
    let a = text.native_paragraph(Arc::new(plain.clone())).unwrap();
    let mut tinted = plain;
    tinted.color = [255, 0, 0, 255];
    let b = text.native_paragraph(Arc::new(tinted)).unwrap();
    assert!(
        std::rc::Rc::ptr_eq(&a, &b),
        "a tint change reshaped native text"
    );
    let request = Arc::new(
        ParagraphRequest::from_paint(
            &Paint {
                text: Some("unsupported\nparagraph ellipsis".into()),
                text_max_lines: 1,
                text_clip_lines: false,
                ..Default::default()
            },
            None,
        )
        .unwrap(),
    );
    assert!(text.native_paragraph(request).is_none());
    assert!(text.take_native_paragraph_error().is_some());
}
#[test]
#[ignore = "requires a working wgpu adapter"]
fn shared_rect_clip_keeps_fractional_coverage_and_nested_scopes() {
    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    let mut scene = Scene::new();
    clip_rect(&mut scene, [8.25, 0., 24., 32.]);
    clip_rect(&mut scene, [0., 0., 16., 32.]);
    fill_rect(
        &mut scene,
        PaintColor::from_rgb8(255, 0, 0),
        [0., 0., 32., 32.],
    );
    scene.pop_layer();
    scene.pop_layer();
    let prepared = renderer.prepare_scene(&scene, [32, 32]).unwrap();
    let pixels = renderer
        .render_items(&prepared.draws(), [32, 32], [0.; 4], 0.)
        .unwrap();
    let pixel = |x: usize| &pixels[(10 * 32 + x) * 4..(10 * 32 + x) * 4 + 4];
    assert_eq!(pixel(7), [0; 4]);
    assert!(pixel(8)[3].abs_diff(191) <= 1);
    assert_eq!(pixel(10), [255, 0, 0, 255]);
    assert_eq!(pixel(16), [0; 4]);
}

#[test]
#[ignore = "requires a working wgpu adapter"]
fn shared_gradient_respects_alpha_interpolation_space() {
    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    let mut gradient = peniko::Gradient::new_linear((0., 0.), (0., 32.)).with_stops([
        PaintColor::from_rgba8(255, 0, 0, 0),
        PaintColor::from_rgba8(0, 0, 255, 255),
    ]);
    let mut samples = Vec::new();
    for space in [
        peniko::InterpolationAlphaSpace::Premultiplied,
        peniko::InterpolationAlphaSpace::Unpremultiplied,
    ] {
        gradient.interpolation_alpha_space = space;
        let mut scene = Scene::new();
        fill_rect(&mut scene, &gradient, [0., 0., 32., 32.]);
        let prepared = renderer.prepare_scene(&scene, [32, 32]).unwrap();
        let pixels = renderer
            .render_items(&prepared.draws(), [32, 32], [0.; 4], 0.)
            .unwrap();
        samples.push(pixels[(16 * 32 + 16) * 4..(16 * 32 + 16) * 4 + 4].to_vec());
    }
    assert!(samples[0][0] <= 1);
    assert!(samples[0][2].abs_diff(samples[0][3]) <= 1);
    assert!(samples[1][0] > 32);
    assert!(samples[1][2] < samples[1][3]);
}

#[test]
#[ignore = "requires a working wgpu adapter"]
fn prepared_damage_covers_move_removal_and_retained_snapshot_mutation() {
    use plico_renderer::{DamageRegion, damage::SceneDamageTracker};
    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    let mut tracker = SceneDamageTracker::default();
    tracker.set_multi_rect_damage(true);
    let size = [256, 128];
    let mut scene = Scene::new();
    let append = |scene: &mut Scene, x: f64| {
        fill_rect(
            scene,
            PaintColor::from_rgba8(200, 30, 60, 128),
            [x, 10., x + 20., 30.],
        );
    };
    append(&mut scene, 10.);
    let old = renderer.prepare_scene(&scene, size).unwrap();
    assert_eq!(old.update_damage(&mut tracker, size), DamageRegion::Full);
    assert_eq!(old.update_damage(&mut tracker, size), DamageRegion::Empty);
    // Mutating a Scene while a prepared snapshot is retained must use COW.
    scene.commands.clear();
    append(&mut scene, 100.);
    let moved = renderer.prepare_scene(&scene, size).unwrap();
    assert!(!std::rc::Rc::ptr_eq(&old, &moved));
    let damage = moved.update_damage(&mut tracker, size);
    assert!(damage.intersects(DamageRegion::Rect(Rect::new(10., 10., 30., 30.))));
    assert!(damage.intersects(DamageRegion::Rect(Rect::new(100., 10., 120., 30.))));
    assert!(damage.coverage(size[0], size[1]) < 0.2);
    let empty = renderer.prepare_scene(&Scene::new(), size).unwrap();
    let removed = empty.update_damage(&mut tracker, size);
    assert!(removed.intersects(DamageRegion::Rect(Rect::new(100., 10., 120., 30.))));
    assert_ne!(removed, DamageRegion::Full);
    assert_eq!(empty.update_damage(&mut tracker, size), DamageRegion::Empty);
    tracker.invalidate();
    assert_eq!(empty.update_damage(&mut tracker, size), DamageRegion::Full);
    assert_eq!(
        empty.update_damage(&mut tracker, [512, 128]),
        DamageRegion::Full
    );
}

#[test]
#[ignore = "requires a working wgpu adapter"]
fn implicit_root_quad_order_preserves_partial_replay() {
    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    let mut reference = pollster::block_on(Renderer::new()).unwrap();
    let size = [256, 128];
    let background = [0., 0., 0., 1.];
    let grid = |changed: bool| {
        let mut scene = Scene::new();
        for index in 0..160 {
            let x = f64::from(index % 16) * 8.;
            let y = f64::from(index / 16) * 5. + f64::from(index / 64) * 24.;
            let color = if changed && index == 96 {
                PaintColor::WHITE
            } else {
                PaintColor::from_rgba8(200, 30, 60, 128)
            };
            scene.fill(
                Fill::NonZero,
                Affine::translate((x, y)),
                color,
                None,
                &Rect::new(0., 0., 10., 10.),
            );
        }
        scene
    };
    let static_grid = grid(false);
    let frame = |moving: f64, changed: bool| {
        let mut scene = Scene::new();
        scene.append_cached_scene(
            if changed {
                grid(true)
            } else {
                static_grid.clone()
            },
            Affine::translate((1.25, 0.)),
        );
        scene.fill(
            Fill::NonZero,
            Affine::translate((moving, 24.)),
            PaintColor::from_rgba8(70, 100, 200, 170),
            None,
            &Rect::new(0., 0., 16., 16.),
        );
        scene
    };

    let initial = frame(4., false);
    let prepared = renderer.prepare_scene(&initial, size).unwrap();
    assert_eq!(prepared.draw_iter().len(), 161);
    assert_eq!(prepared.storage_stats().order_bytes, 0);
    let mut previous = renderer
        .render_scene(&initial, size, background, false)
        .unwrap();
    for next in [frame(36., false), frame(72., true)] {
        let partial = renderer
            .render_scene(&next, size, background, true)
            .unwrap();
        let full = reference
            .render_scene(&next.flattened(), size, background, false)
            .unwrap();
        assert_ne!(partial, previous);
        assert_eq!(partial, full);
        previous = full;
    }
}

#[test]
#[ignore = "requires a working wgpu adapter"]
fn disjoint_damage_shares_a_draw_without_repainting_the_gap() {
    let size = [180, 92];
    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    let stage = |offset| {
        let mut scene = Scene::new();
        for rect in [
            Rect::new(18., 24., 29., 36.),
            Rect::new(42., 24., 53., 36.),
            Rect::new(150., 74., 161., 86.),
        ] {
            scene.fill(
                Fill::NonZero,
                Affine::translate((offset, 0.)),
                PaintColor::from_rgba8(40, 120, 240, 140),
                None,
                &rect,
            );
        }
        fill_rect(
            &mut scene,
            PaintColor::from_rgba8(230, 80, 20, 160),
            [34., 16., 37., 48.],
        );
        scene
    };
    let background = [0.1, 0.2, 0.3, 0.5];
    renderer
        .render_scene(&stage(0.), size, background, true)
        .unwrap();
    let updated = stage(1.);
    let partial = renderer
        .render_scene(&updated, size, background, true)
        .unwrap();
    assert_eq!(renderer.batch_stats().clears, 3);
    assert_eq!(renderer.batch_stats().clear_draw_calls, 1);
    assert_eq!(renderer.batch_stats().draw_calls, 1);
    let full = renderer
        .render_scene(&updated, size, background, false)
        .unwrap();
    assert!(partial == full, "partial replay differs from full replay");
}

#[test]
#[ignore = "requires a working wgpu adapter and system fonts"]
fn partial_replay_matches_full_for_transparency_text_motion_clips_and_resize() {
    let mut partial = pollster::block_on(Renderer::new()).unwrap();
    let mut full = pollster::block_on(Renderer::new()).unwrap();
    let mut text = TextContext::new();
    partial.configure_text(&mut text, 1.).unwrap();
    full.configure_text(&mut text, 1.).unwrap();
    for frame in 0..12 {
        let size = if frame < 9 { [256, 128] } else { [280, 140] };
        let background = if frame < 7 {
            [0.; 4]
        } else {
            [0.9, 0.8, 0.7, 0.6]
        };
        let mut scene = Scene::new();
        fill_rect(
            &mut scene,
            PaintColor::from_rgba8(20, 70, 150, 120),
            [0., 0., 256., 128.],
        );
        if frame != 5 {
            let x = 10. + (frame % 4) as f64 * 33.25;
            fill_rect(
                &mut scene,
                PaintColor::from_rgba8(200, 40, 20, 100),
                [x, 10.25, x + 30., 40.5],
            );
        }
        clip_rect(&mut scene, [4.25, 3., 220. - frame as f64, 110.]);
        let request = ParagraphRequest::from_paint(
            &Paint {
                text: Some(format!("Hello 世界 {}", frame / 3).into()),
                ..Default::default()
            },
            Some(220.),
        )
        .unwrap();
        scene.commands.push(PaintCommand::Paragraph {
            request: Arc::new(request),
            transform: Affine::translate((12.25, 50. + (frame % 3) as f64 * 0.25)),
        });
        scene.pop_layer();
        // Unchanged translucent foreground still contributes over moved content.
        fill_rect(
            &mut scene,
            PaintColor::from_rgba8(30, 200, 100, 80),
            [20., 20., 180., 90.],
        );
        let expected = full.render_scene(&scene, size, background, false).unwrap();
        let actual = partial
            .render_scene(&scene, size, background, true)
            .unwrap();
        assert_eq!(actual, expected, "partial mismatch at frame {frame}");
        if ![0, 7, 9].contains(&frame) {
            assert!(
                partial.scene_damage_coverage(size) < 1.,
                "frame {frame} unexpectedly repainted fully"
            );
        }
        assert_eq!(
            partial
                .render_scene(&scene, size, background, true)
                .unwrap(),
            expected,
            "unchanged frame changed pixels"
        );
        assert_eq!(partial.scene_damage_coverage(size), 0.);
        if frame == 6 {
            // A screenshot/raw API may replace the same persistent target.
            // Its next scene frame must be full, even when commands are equal.
            partial
                .render_items(&[], size, [1., 0., 1., 1.], 0.)
                .unwrap();
            assert_eq!(
                partial
                    .render_scene(&scene, size, background, true)
                    .unwrap(),
                expected
            );
            assert!(
                partial
                    .render_scene(&scene, size, [f32::NAN; 4], true)
                    .is_err()
            );
            assert_eq!(
                partial
                    .render_scene(&scene, size, background, true)
                    .unwrap(),
                expected
            );
        }
    }
}

#[test]
#[ignore = "requires a working wgpu adapter"]
fn images_preserve_alpha_channels_painter_order_cache_and_damage() {
    use peniko::{Blob, ImageAlphaType, ImageBrush, ImageData, ImageFormat, ImageQuality};
    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    let mut oracle = pollster::block_on(Renderer::new()).unwrap();
    for (format, alpha_type, red) in [
        (
            ImageFormat::Rgba8,
            ImageAlphaType::Alpha,
            vec![200, 0, 0, 128],
        ),
        (
            ImageFormat::Bgra8,
            ImageAlphaType::Alpha,
            vec![0, 0, 200, 128],
        ),
        (
            ImageFormat::Rgba8,
            ImageAlphaType::AlphaPremultiplied,
            vec![100, 0, 0, 128],
        ),
    ] {
        let mut pixels = red;
        pixels.extend([0, 255, 0, 255]);
        let image = ImageBrush::new(ImageData {
            data: Blob::new(Arc::new(pixels)),
            format,
            alpha_type,
            width: 2,
            height: 1,
        })
        .with_quality(ImageQuality::Low);
        let blue = ImageBrush::new(rgba8_image(
            [1, 1],
            ImageAlphaType::Alpha,
            vec![0, 0, 255, 255],
        ));
        let mut previous_uploads = 0;
        for frame in 0..3 {
            let x = frame as f64 * 8.;
            let mut scene = Scene::new();
            scene.draw_image(
                (&image).into(),
                Affine::translate((x, 0.)) * Affine::scale_non_uniform(16., 24.),
            );
            scene.draw_image(
                (&blue).into(),
                Affine::translate((x + 4., 4.)) * Affine::scale(8.),
            );
            fill_rect(
                &mut scene,
                PaintColor::from_rgba8(0, 255, 0, 255),
                [x + 8., 8., x + 10., 10.],
            );
            let actual = render_incremental(&mut renderer, &scene, [64, 32]);
            let expected = render_full(&mut oracle, &scene, [64, 32]);
            assert_eq!(actual, expected);
            let pixel = |px: usize, py: usize| &actual[(py * 64 + px) * 4..(py * 64 + px) * 4 + 4];
            assert_eq!(pixel(x as usize + 2, 2), [100, 0, 0, 128]);
            assert_eq!(pixel(x as usize + 6, 6), [0, 0, 255, 255]);
            assert_eq!(pixel(x as usize + 9, 9), [0, 255, 0, 255]);
            let (_, _, uploads, _) = renderer.image_cache_stats();
            if frame > 0 {
                assert_eq!(uploads, previous_uploads, "unchanged resources reuploaded");
            }
            previous_uploads = uploads;
        }
        let mut crop = Scene::new();
        crop.fill(
            Fill::NonZero,
            Affine::scale_non_uniform(2., 1.),
            &image,
            Some(Affine::translate((-16., 0.)) * Affine::scale(16.)),
            &Rect::new(0., 0., 16., 16.),
        );
        let pixels = render_incremental(&mut renderer, &crop, [64, 32]);
        assert_eq!(
            &pixels[(5 * 64 + 12) * 4..(5 * 64 + 12) * 4 + 4],
            [0, 255, 0, 255],
            "brush crop or independent image scale was lost"
        );
        let (_, bytes, _, hits) = renderer.image_cache_stats();
        assert!(bytes <= 128 * 1024 * 1024);
        assert!(hits > 0);
    }
}

#[test]
#[ignore = "requires a working wgpu adapter"]
fn svg_fallback_matches_resvg_and_reuses_raster_across_position_changes() {
    use plico_renderer::{SvgDocument, svg::usvg};
    let document = SvgDocument(Arc::new(usvg::Tree::from_str(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="32" height="32">
        <defs><linearGradient id="g"><stop stop-color="#fc0"/><stop offset="1" stop-color="#08f"/></linearGradient>
        <mask id="m"><rect width="32" height="32" fill="white"/><circle cx="16" cy="16" r="4" fill="black"/></mask></defs>
        <circle cx="16" cy="16" r="14" fill="url(#g)" mask="url(#m)"/>
        <path d="M6 16L12 22L26 8" stroke="#222" stroke-width="2" fill="none"/></svg>"##,
        &usvg::Options::default()).unwrap()));
    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    for scale in [1., 1.25, 2.] {
        let side = (32. * scale) as u32;
        let mut scene = Scene::new();
        scene.draw_svg(document.clone(), Affine::scale(scale));
        let actual = render_full(&mut renderer, &scene, [side, side]);
        let mut reference = resvg::tiny_skia::Pixmap::new(side, side).unwrap();
        resvg::render(
            &document.0,
            resvg::tiny_skia::Transform::from_scale(scale as f32, scale as f32),
            &mut reference.as_mut(),
        );
        assert_eq!(actual, reference.data(), "SVG mismatch at scale {scale}");
        let uploads = renderer.image_cache_stats().2;
        let mut moved = Scene::new();
        moved.draw_svg(
            document.clone(),
            Affine::translate((2., 0.)) * Affine::scale(scale),
        );
        render_incremental(&mut renderer, &moved, [side, side]);
        assert_eq!(
            renderer.image_cache_stats().2,
            uploads,
            "translation rerasterized SVG"
        );
    }

    // A small icon at fractional DPI/centering is snapped and rasterized at
    // its exact destination pixel size. The old path rasterized 23×23 then
    // linearly resampled into a 22.5×22.5 quad, visibly softening strokes.
    let mut fractional = Scene::new();
    fractional.draw_svg(
        document.clone(),
        Affine::translate((5.25, 3.5)) * Affine::scale(22.5 / 32.),
    );
    let actual = render_full(&mut renderer, &fractional, [40, 40]);
    let mut reference = resvg::tiny_skia::Pixmap::new(40, 40).unwrap();
    // Rounded destination edges are (5, 4)–(28, 26), hence 23×22.
    resvg::render(
        &document.0,
        resvg::tiny_skia::Transform::from_row(23. / 32., 0., 0., 22. / 32., 5., 4.),
        &mut reference.as_mut(),
    );
    assert_eq!(
        actual,
        reference.data(),
        "fractional SVG placement must match direct rasterization at snapped physical edges"
    );
}

#[test]
#[ignore = "requires a working wgpu adapter"]
fn image_cache_eviction_keeps_in_flight_painter_order_resources_alive() {
    use peniko::{ImageAlphaType, ImageBrush, ImageQuality};
    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    let mut scene = Scene::new();
    for x in 0..300_u32 {
        let brush = ImageBrush::new(rgba8_image(
            [1, 1],
            ImageAlphaType::Alpha,
            vec![(x % 251) as u8, 80, 200, 255],
        ))
        .with_quality(ImageQuality::Low);
        scene.draw_image((&brush).into(), Affine::translate((x as f64, 0.)));
    }
    let actual = render_incremental(&mut renderer, &scene, [300, 1]);
    for x in 0..300_usize {
        assert_eq!(&actual[x * 4..x * 4 + 4], [(x % 251) as u8, 80, 200, 255]);
    }
    let (entries, bytes, uploads, _) = renderer.image_cache_stats();
    assert_eq!((entries, bytes, uploads), (256, 1024, 300));
}

#[test]
#[ignore = "requires a working wgpu adapter"]
fn image_filtering_is_premultiplied_and_invalid_resources_are_rejected() {
    use peniko::{ImageAlphaType, ImageBrush, ImageQuality};
    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    let mut brush = ImageBrush::new(rgba8_image(
        [2, 1],
        ImageAlphaType::Alpha,
        vec![200, 0, 0, 128, 0, 255, 0, 0],
    ))
    .with_alpha(0.5);
    let mut scene = Scene::new();
    scene.draw_image((&brush).into(), Affine::scale(16.));
    let pixels = render_full(&mut renderer, &scene, [32, 16]);
    let pixel = |x: usize| &pixels[(8 * 32 + x) * 4..(8 * 32 + x) * 4 + 4];
    assert_eq!(pixel(2), [50, 0, 0, 64]);
    assert_eq!(
        pixel(15)[1],
        0,
        "transparent green contaminated interpolation"
    );
    assert!(pixel(15)[0].abs_diff(27) <= 1);
    assert!(pixel(15)[3].abs_diff(34) <= 1);
    brush.sampler.quality = ImageQuality::High;
    let mut invalid = Scene::new();
    invalid.draw_image((&brush).into(), Affine::IDENTITY);
    let cubic = render_full(&mut renderer, &invalid, [32, 16]);
    assert!(
        cubic.as_chunks::<4>().0.iter().all(|p| p[1] == 0),
        "transparent green contaminated bicubic interpolation"
    );
    brush.sampler.quality = ImageQuality::Medium;
    brush.image.width = 100;
    let mut invalid = Scene::new();
    invalid.draw_image((&brush).into(), Affine::IDENTITY);
    assert!(
        renderer
            .render_scene(&invalid, [32, 16], [0.; 4], true)
            .is_err()
    );
    assert_eq!(render_incremental(&mut renderer, &scene, [32, 16]), pixels);
}

#[test]
#[ignore = "requires a working wgpu adapter"]
fn general_path_coverage_matches_tiny_skia_and_reuses_integer_motion() {
    use resvg::tiny_skia as sk;
    let mut shape = kurbo::BezPath::new();
    shape.move_to((8., 8.));
    shape.line_to((32., 8.));
    shape.quad_to((48., 8.), (48., 24.));
    shape.curve_to((48., 40.), (8., 40.), (8., 24.));
    shape.close_path();
    shape.move_to((16., 16.));
    shape.line_to((24., 16.));
    shape.line_to((24., 24.));
    shape.line_to((16., 24.));
    shape.close_path();
    let mut builder = sk::PathBuilder::new();
    builder.move_to(8., 8.);
    builder.line_to(32., 8.);
    builder.quad_to(48., 8., 48., 24.);
    builder.cubic_to(48., 40., 8., 40., 8., 24.);
    builder.close();
    builder.move_to(16., 16.);
    builder.line_to(24., 16.);
    builder.line_to(24., 24.);
    builder.line_to(16., 24.);
    builder.close();
    let path = builder.finish().unwrap();
    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    let mut paint = sk::Paint::default();
    paint.set_color_rgba8(180, 30, 80, 160);
    for scale in [1., 1.25, 2., 4.] {
        let mut uploads = 0;
        for dx in [7.25, 8.25, 8.5] {
            let mut scene = Scene::new();
            scene.fill(
                Fill::EvenOdd,
                Affine::translate((dx, 4.5)) * Affine::scale(scale),
                PaintColor::from_rgba8(180, 30, 80, 160),
                None,
                &shape,
            );
            let pixels = render_incremental(&mut renderer, &scene, [224, 176]);
            let mut reference = sk::Pixmap::new(224, 176).unwrap();
            reference.fill_path(
                &path,
                &paint,
                sk::FillRule::EvenOdd,
                sk::Transform::from_row(scale as f32, 0., 0., scale as f32, dx as f32, 4.5),
                None,
            );
            assert_eq!(
                pixels,
                reference.data(),
                "path mismatch at scale={scale} dx={dx}"
            );
            if dx == 8.25 {
                assert_eq!(
                    renderer.image_cache_stats().2,
                    uploads,
                    "integer motion rerasterized path"
                );
            }
            uploads = renderer.image_cache_stats().2;
        }
    }
}

#[test]
#[ignore = "requires a working wgpu adapter"]
fn small_fallback_paths_share_one_upload_with_identical_pixels() {
    let mut shape = kurbo::BezPath::new();
    shape.move_to((1., 40.));
    shape.curve_to((1., 2.), (53., 2.), (53., 40.));
    shape.line_to((28., 55.));
    shape.close_path();
    let size = [348, 148];
    let mut scene = Scene::new();
    let mut separate = pollster::block_on(Renderer::new()).unwrap();
    for index in 0..12 {
        let transform = Affine::translate((
            f64::from((index % 6) * 51) + f64::from(index) / 16.,
            f64::from((index / 6) * 50) + 0.5,
        ));
        let color = PaintColor::from_rgba8(50 + index as u8 * 14, 30, 110, 160);
        scene.fill(Fill::NonZero, transform, color, None, &shape);
        let mut single = Scene::new();
        single.fill(Fill::NonZero, transform, color, None, &shape);
        render_incremental(&mut separate, &single, size);
    }
    let add_alias = |scene: &mut Scene, color| {
        scene.fill(
            Fill::NonZero,
            Affine::translate((12.0625, 11.5)),
            color,
            None,
            &shape,
        );
    };
    add_alias(&mut scene, PaintColor::from_rgba8(40, 180, 40, 150));
    let reference = render_incremental(&mut separate, &scene, size);
    assert_eq!(separate.image_cache_stats().2, 12);

    let mut packed = pollster::block_on(Renderer::new()).unwrap();
    assert_eq!(render_incremental(&mut packed, &scene, size), reference);
    assert_eq!(packed.image_cache_stats().2, 1);
    assert_eq!(render_incremental(&mut packed, &scene, size), reference);
    assert_eq!(packed.image_cache_stats().2, 1);

    add_alias(&mut scene, PaintColor::from_rgba8(180, 40, 40, 150));
    let reference = render_incremental(&mut separate, &scene, size);
    assert_eq!(render_incremental(&mut packed, &scene, size), reference);
    assert_eq!(packed.image_cache_stats().2, 1);
    assert_eq!(packed.image_binding_stats(), (1, 1));

    scene.fill(
        Fill::NonZero,
        Affine::translate((287.375, 81.25)),
        PaintColor::from_rgba8(20, 200, 140, 160),
        None,
        &shape,
    );
    let reference = render_full(&mut separate, &scene, size);
    assert_eq!(render_incremental(&mut packed, &scene, size), reference);
    assert_eq!(packed.image_cache_stats().2, 2);
    assert_eq!(packed.image_binding_stats(), (1, 1));
}

#[test]
#[ignore = "requires a working wgpu adapter"]
fn solid_path_reuses_coverage_when_color_and_opacity_change() {
    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    let shape = Circle::new((24., 24.), 14.).to_path(0.05);
    let size = [48, 48];
    for (color, pixel) in [
        (PaintColor::from_rgba8(255, 0, 0, 255), [255, 0, 0, 255]),
        (PaintColor::from_rgba8(0, 255, 0, 128), [0, 128, 0, 128]),
    ] {
        let mut scene = Scene::new();
        scene.fill(Fill::NonZero, Affine::IDENTITY, color, None, &shape);
        let pixels = render_incremental(&mut renderer, &scene, size);
        let center = (24 * 48 + 24) * 4;
        assert_eq!(pixels[center..center + 4], pixel);
        assert_eq!(renderer.raster_cache_stats()[0], (1, 32 * 32));
        assert_eq!(renderer.image_cache_stats().2, 1);
    }
}

#[test]
#[ignore = "requires a working wgpu adapter"]
fn clipping_and_painting_share_identical_path_coverage() {
    let size = [224, 224];
    for radius in [24., 82.] {
        let shape = Circle::new((112., 112.), radius).to_path(0.05);
        let transform = Affine::translate((0.25, 0.5));
        let scene = |mask_first, fill_rule| {
            let clipped = |scene: &mut Scene| {
                scene.push_clip_layer(transform, &shape);
                fill_rect(
                    scene,
                    PaintColor::from_rgba8(50, 100, 230, 132),
                    [0., 0., 224., 224.],
                );
                scene.pop_layer();
            };
            let paint = |scene: &mut Scene| {
                scene.fill(
                    fill_rule,
                    transform,
                    PaintColor::from_rgba8(210, 60, 40, 180),
                    None,
                    &shape,
                );
            };
            let mut scene = Scene::new();
            if mask_first {
                clipped(&mut scene);
                paint(&mut scene);
            } else {
                paint(&mut scene);
                clipped(&mut scene);
            }
            scene
        };

        let mut shared = pollster::block_on(Renderer::new()).unwrap();
        let mut separate = pollster::block_on(Renderer::new()).unwrap();
        for mask_first in [true, false] {
            // The circle has the same pixels under both fill rules, but the
            // differing rule keeps the oracle's mask and paint rasters separate.
            let expected = render_full(&mut separate, &scene(mask_first, Fill::EvenOdd), size);
            let actual = render_incremental(&mut shared, &scene(mask_first, Fill::NonZero), size);
            assert_eq!(actual, expected, "radius={radius}, mask_first={mask_first}");
            let (shared_count, shared_bytes) = shared.raster_cache_stats()[0];
            assert_eq!(shared_count, 1);
            assert_eq!(separate.raster_cache_stats()[0], (2, shared_bytes * 2));
            assert_eq!(shared.image_cache_stats().2, 1);
            if radius > 64. {
                assert_eq!(shared.image_cache_stats().1, shared_bytes);
                assert_eq!(separate.image_cache_stats().2, 2);
            }
        }
    }
}

#[test]
#[ignore = "requires a working wgpu adapter"]
fn rigid_path_rotates_without_rasterizing_or_uploading_again() {
    let mut path = kurbo::BezPath::new();
    path.move_to((-4., -3.));
    path.line_to((16., -3.));
    path.quad_to((21., 0.), (16., 3.));
    path.line_to((-4., 3.));
    path.close_path();
    let size = [64, 64];
    let poses = [(0., 255), (0.37, 230), (1.1, 245), (2.35, 235)].map(|(angle, alpha)| {
        (
            Affine::translate((32.25, 31.75)) * Affine::rotate(angle),
            PaintColor::from_rgba8(20, 100, 250, alpha),
        )
    });
    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    let references = poses.map(|(transform, color)| {
        let mut scene = Scene::new();
        scene.fill(Fill::NonZero, transform, color, None, &path);
        render_full(&mut renderer, &scene, size)
    });
    renderer.trim_raster_cache();
    renderer.trim_image_cache();
    let uploads = renderer.image_cache_stats().2;
    for ((transform, color), reference) in poses.into_iter().zip(references) {
        let mut scene = Scene::new();
        scene.fill_reusable_path(transform, path.clone(), color, None);
        let actual = render_incremental(&mut renderer, &scene, size);
        let area = reference
            .iter()
            .skip(3)
            .step_by(4)
            .map(|&a| u32::from(a))
            .sum::<u32>();
        let error = actual
            .iter()
            .zip(&reference)
            .skip(3)
            .step_by(4)
            .map(|(&a, &b)| u32::from(a.abs_diff(b)))
            .sum::<u32>();
        assert!(area > 25_000);
        assert!(
            error * 10 < area,
            "transform {transform:?}: coverage error {error}/{area}"
        );
        assert_eq!(renderer.raster_cache_stats()[0].0, 1);
        assert_eq!(renderer.image_cache_stats().2, uploads + 1);
    }
}

#[test]
#[ignore = "requires a working wgpu adapter"]
fn rotating_sweep_gradient_reuses_a_color_texture_and_preserves_damage() {
    use kurbo::{Arc, BezPath, Point};

    let mut path = BezPath::new();
    path.move_to((-18., 0.));
    Arc::new(
        Point::ZERO,
        (18., 18.),
        std::f64::consts::PI,
        std::f64::consts::PI,
        0.,
    )
    .to_cubic_beziers(0.005, |a, b, c| path.curve_to(a, b, c));
    path.line_to((12., 0.));
    Arc::new(Point::ZERO, (12., 12.), 0., -std::f64::consts::PI, 0.)
        .to_cubic_beziers(0.005, |a, b, c| path.curve_to(a, b, c));
    path.close_path();

    let gradient =
        peniko::Gradient::new_sweep(Point::ZERO, 0., std::f32::consts::TAU).with_stops([
            (0., PaintColor::from_rgba8(220, 40, 30, 0)),
            (0.5, PaintColor::from_rgba8(220, 40, 30, 235)),
            (1., PaintColor::from_rgba8(40, 60, 200, 235)),
        ]);
    let brush_transform = Some(Affine::rotate(std::f64::consts::PI));
    let size = [140, 120];
    let mut cached = pollster::block_on(Renderer::new()).unwrap();
    let poses = [1., 1.75].map(|scale| {
        [0., 0.18, 0.8, 1.4, 2.8].map(|angle| {
            Affine::translate((67.25, 57.75)) * Affine::rotate(angle) * Affine::scale(scale)
        })
    });
    let references = poses.map(|group| {
        group.map(|transform| {
            let mut scene = Scene::new();
            scene.fill(Fill::NonZero, transform, &gradient, brush_transform, &path);
            render_full(&mut cached, &scene, size)
        })
    });
    cached.trim_raster_cache();
    cached.trim_image_cache();
    for (group, references) in poses.into_iter().zip(references) {
        let uploads = cached.image_cache_stats().2;
        let entries = cached.raster_cache_stats()[0].0;
        for (transform, expected) in group.into_iter().zip(references) {
            let mut scene = Scene::new();
            scene.fill_reusable_path(transform, path.clone(), &gradient, brush_transform);
            let partial = render_incremental(&mut cached, &scene, size);
            let full = render_full(&mut cached, &scene, size);
            assert_eq!(partial, full);

            let ink: u32 = expected.iter().map(|&v| u32::from(v)).sum();
            let error: u32 = full
                .iter()
                .zip(expected)
                .map(|(&a, b)| u32::from(a.abs_diff(b)))
                .sum();
            assert!(ink > 20_000);
            assert!(error * 10 < ink, "transform {transform:?}: {error}/{ink}");
            assert_eq!(cached.image_cache_stats().2, uploads + 1);
            assert_eq!(cached.raster_cache_stats()[0].0, entries + 1);
        }
    }
}

#[test]
#[ignore = "requires a working wgpu adapter"]
fn transformed_masks_share_one_atlas_across_rotations() {
    let size = [96, 48];
    let paths = [
        Rect::new(-13., -1.5, 13., 1.5).to_path(0.05),
        Rect::new(-2., -12., 2., 12.).to_path(0.05),
    ];
    let colors = [
        PaintColor::from_rgba8(255, 0, 60, 255),
        PaintColor::from_rgba8(0, 255, 120, 255),
    ];
    let transforms = [0.43, 1.03, 2.1].map(|angle| {
        [
            Affine::translate((24.25, 24.)) * Affine::rotate(angle),
            Affine::translate((71.5, 24.25)) * Affine::rotate(-angle),
        ]
    });
    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    let references = transforms.map(|pair| {
        let layers = std::array::from_fn::<_, 2, _>(|index| {
            let mut scene = Scene::new();
            scene.fill_reusable_path(pair[index], paths[index].clone(), colors[index], None);
            render_full(&mut renderer, &scene, size)
        });
        // The shapes are disjoint in the viewport. The two standalone
        // textures must produce the same coverage as adjacent atlas tiles.
        layers[0]
            .iter()
            .zip(&layers[1])
            .map(|(&a, &b)| a.max(b))
            .collect::<Vec<_>>()
    });
    renderer.trim_raster_cache();
    renderer.trim_image_cache();
    let uploads = renderer.image_cache_stats().2;
    for (frame, (pair, reference)) in transforms.into_iter().zip(references).enumerate() {
        renderer.force_general_pipelines(frame == 1);
        let mut scene = Scene::new();
        let order = if frame == 1 { [1, 0] } else { [0, 1] };
        for index in order {
            scene.fill_reusable_path(pair[index], paths[index].clone(), colors[index], None);
        }
        let actual = render_incremental(&mut renderer, &scene, size);
        assert!(
            actual
                .iter()
                .zip(reference)
                .all(|(&a, b)| a.abs_diff(b) <= 1)
        );
        assert_eq!(renderer.image_cache_stats().2, uploads + 1);
    }
}

#[test]
#[ignore = "requires a working wgpu adapter"]
fn fractional_ring_stays_analytic_and_preserves_its_hole() {
    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    let mut scene = Scene::new();
    scene.stroke_fractional_rounded_rect(
        Affine::translate((23.5, 22.5)),
        Rect::new(-10.5, -10.5, 10.5, 10.5).to_rounded_rect(10.5),
        PaintColor::from_rgba8(20, 100, 250, 255),
        2.5,
    );
    let size = [48, 48];
    let pixels = render_full(&mut renderer, &scene, size);
    let alpha = |x, y| pixels[(y * size[0] as usize + x) * 4 + 3];
    assert_eq!(alpha(23, 22), 0);
    assert_eq!(alpha(34, 22), 255);
    assert_eq!(alpha(35, 22), 64);
    assert_eq!(alpha(37, 22), 0);
    assert_eq!(renderer.raster_cache_stats()[0].0, 0);
    assert_eq!(renderer.image_cache_stats().2, 0);
}

#[test]
#[ignore = "requires a working wgpu adapter"]
fn circular_arc_strokes_preserve_caps_and_damage_without_a_mask() {
    let size = [88, 76];
    let color = PaintColor::from_rgba8(65, 100, 220, 230);
    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    let cases = [
        (0.29, 0.35, 1.0, kurbo::Cap::Butt),
        (0.31, 1.45, 1.25, kurbo::Cap::Butt),
        (-0.47, 4.7, 1.0, kurbo::Cap::Butt),
        (-0.1, 0.19, 1.0, kurbo::Cap::Round),
        (0.49, -2.25, 1.75, kurbo::Cap::Round),
        (1.9, 5.9, 1.0, kurbo::Cap::Round),
    ]
    .map(|(angle, sweep, scale, cap)| {
        let arc = kurbo::Arc::new((0., 0.), (15., 15.), 0.43, sweep, -0.12);
        let transform =
            Affine::translate((43.25, 38.75)) * Affine::rotate(angle) * Affine::scale(scale);
        (arc, transform, cap)
    });
    let references = cases.map(|(arc, transform, cap)| {
        let outline = kurbo::stroke(
            arc.to_path(0.025),
            &kurbo::Stroke::new(3.5).with_caps(cap),
            &Default::default(),
            0.025,
        );
        let mut scene = Scene::new();
        scene.fill(Fill::NonZero, transform, color, None, &outline);
        render_full(&mut renderer, &scene, size)
    });
    renderer.trim_raster_cache();
    renderer.trim_image_cache();
    let uploads = renderer.image_cache_stats().2;
    for ((arc, transform, cap), reference) in cases.into_iter().zip(references) {
        let mut scene = Scene::new();
        scene.stroke_circular_arc(transform, arc, color, 3.5, cap);
        let partial = render_incremental(&mut renderer, &scene, size);
        let full = render_full(&mut renderer, &scene, size);
        assert_eq!(partial, full);
        let ink = reference
            .iter()
            .skip(3)
            .step_by(4)
            .map(|&v| u32::from(v))
            .sum::<u32>();
        let error = full
            .iter()
            .zip(&reference)
            .skip(3)
            .step_by(4)
            .map(|(&a, &b)| u32::from(a.abs_diff(b)))
            .sum::<u32>();
        assert!(
            ink > 1000 && error * 8 < ink,
            "{arc:?}, {cap:?}: {error}/{ink}"
        );
        assert_eq!(renderer.raster_cache_stats()[0].0, 0);
        assert_eq!(renderer.image_cache_stats().2, uploads);
    }
}

#[test]
#[ignore = "requires a working wgpu adapter"]
fn tilted_circular_strokes_keep_elliptical_coverage_without_uploads() {
    let centerline = Rect::new(-19., -19., 19., 19.).to_rounded_rect(19.);
    let mut outline = Circle::new((0., 0.), 20.).to_path(0.005);
    outline.extend(Circle::new((0., 0.), 18.).to_path(0.005).reverse_subpaths());
    let poses = [
        (0.8, 0.64),
        (-0.5, 1.047),
        (0.12, 2.094),
        (0.02, 0.),
        (0.005, 0.),
    ]
    .map(|(x, angle)| {
        Affine::translate((32.5, 30.7)) * Affine::rotate(angle) * Affine::scale_non_uniform(x, 1.)
    });
    let size = [64, 64];
    let color = PaintColor::from_rgba8(40, 100, 230, 190);
    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    let expected = poses[..3]
        .iter()
        .map(|transform| {
            let mut scene = Scene::new();
            scene.fill(Fill::NonZero, *transform, color, None, &outline);
            render_full(&mut renderer, &scene, size)
        })
        .collect::<Vec<_>>();
    renderer.trim_raster_cache();
    renderer.trim_image_cache();
    let uploads = renderer.image_cache_stats().2;
    let mut totals = Vec::new();
    for (index, transform) in poses.into_iter().enumerate() {
        let mut scene = Scene::new();
        scene.stroke_fractional_rounded_rect(transform, centerline, color, 2.);
        let pixels = render_incremental(&mut renderer, &scene, size);
        let full = render_full(&mut renderer, &scene, size);
        assert_eq!(pixels, full);
        let alpha = |image: &[u8]| {
            image
                .iter()
                .skip(3)
                .step_by(4)
                .map(|&v| u32::from(v))
                .sum::<u32>()
        };
        if let Some(reference) = expected.get(index) {
            let error = pixels
                .iter()
                .zip(reference)
                .skip(3)
                .step_by(4)
                .map(|(&a, &b)| u32::from(a.abs_diff(b)))
                .sum::<u32>();
            let ink = alpha(reference);
            assert!(
                error * 6 < ink,
                "transform {transform:?}: error {error}/{ink}"
            );
        }
        totals.push(alpha(&pixels));
        assert_eq!(renderer.raster_cache_stats()[0].0, 0);
        assert_eq!(renderer.image_cache_stats().2, uploads);
    }
    assert!(totals[4] > 0 && totals[4] * 2 < totals[3], "{totals:?}");
}

#[test]
#[ignore = "requires a working wgpu adapter"]
fn rotated_capsule_keeps_analytic_coverage_and_updates_damage() {
    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    let capsule = Rect::new(-21., -4., 21., 4.).to_rounded_rect(4.);
    let path = capsule.to_path(0.025);
    let clip = Rect::new(15.25, 14.75, 49.25, 50.25).to_rounded_rect(6.);
    let color = PaintColor::from_rgba8(80, 180, 240, 220);
    let size = [64, 64];
    let poses = [0.2, 0.88, 1.52, 2.26]
        .map(|angle| Affine::translate((31.25, 32.75)) * Affine::rotate(angle));
    let refs = poses.map(|transform| {
        let mut scene = Scene::new();
        scene.push_clip_layer(Affine::IDENTITY, &clip);
        scene.fill(Fill::NonZero, transform, color, None, &path);
        scene.pop_layer();
        render_full(&mut renderer, &scene, size)
    });
    renderer.trim_raster_cache();
    renderer.trim_image_cache();
    let uploads = renderer.image_cache_stats().2;
    for (index, (transform, reference)) in poses.into_iter().zip(refs).enumerate() {
        renderer.force_general_pipelines(index % 2 == 1);
        let mut scene = Scene::new();
        scene.push_clip_layer(Affine::IDENTITY, &clip);
        scene.fill_fractional_rounded_rect(transform, capsule, color);
        scene.pop_layer();
        let actual = render_incremental(&mut renderer, &scene, size);
        let (mut area, mut error) = (0, 0);
        for (&a, &b) in actual.iter().zip(&reference).skip(3).step_by(4) {
            area += u32::from(b);
            error += u32::from(a.abs_diff(b));
        }
        assert!(area > 44_000);
        assert!(error * 15 < area, "coverage error {error}/{area}");
        assert_eq!(renderer.raster_cache_stats()[0].0, 0);
        assert_eq!(renderer.image_cache_stats().2, uploads);
    }
}

#[test]
#[ignore = "requires a working wgpu adapter"]
fn small_path_set_packs_into_a_narrower_atlas() {
    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    let mut scene = Scene::new();
    for i in 0..2 {
        let path = Rect::new(0., 0., 16. + f64::from(i), 17.).to_path(0.05);
        scene.fill(
            Fill::NonZero,
            Affine::translate((12. + f64::from(i) * 24., 6.)),
            PaintColor::from_rgba8(20, 100, 250, 255),
            None,
            &path,
        );
    }
    let size = [112, 32];
    let pixels = render_full(&mut renderer, &scene, size);
    for i in 0..2 {
        let at = (10 * size[0] as usize + 16 + i * 24) * 4;
        assert_eq!(&pixels[at..at + 4], &[20, 100, 250, 255]);
    }
    assert_eq!(renderer.raster_cache_stats()[0].0, 2);
    assert_eq!(renderer.image_cache_stats().2, 1);
}

#[test]
#[ignore = "requires a working wgpu adapter"]
fn curved_dashed_stroke_matches_cpu_reference_under_rotation() {
    use resvg::tiny_skia as sk;
    let mut shape = kurbo::BezPath::new();
    shape.move_to((4., 8.));
    shape.curve_to((20., 0.), (30., 32.), (48., 8.));
    let style = kurbo::Stroke::new(3.)
        .with_caps(kurbo::Cap::Round)
        .with_dashes(1., [4., 2.]);
    let transform = Affine::translate((30.25, 15.5)) * Affine::rotate(0.4);
    let mut scene = Scene::new();
    scene.stroke(
        &style,
        transform,
        PaintColor::from_rgba8(40, 80, 220, 180),
        None,
        &shape,
    );
    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    let actual = render_incremental(&mut renderer, &scene, [128, 96]);
    let mut path = sk::PathBuilder::new();
    path.move_to(4., 8.);
    path.cubic_to(20., 0., 30., 32., 48., 8.);
    let mut paint = sk::Paint::default();
    paint.set_color_rgba8(40, 80, 220, 180);
    let stroke = sk::Stroke {
        width: 3.,
        line_cap: sk::LineCap::Round,
        dash: sk::StrokeDash::new(vec![4., 2.], 1.),
        ..Default::default()
    };
    let [a, b, c, d, e, f] = transform.as_coeffs();
    let mut reference = sk::Pixmap::new(128, 96).unwrap();
    reference.stroke_path(
        &path.finish().unwrap(),
        &paint,
        &stroke,
        sk::Transform::from_row(a as f32, b as f32, c as f32, d as f32, e as f32, f as f32),
        None,
    );
    assert!(
        actual
            .iter()
            .zip(reference.data())
            .all(|(a, b)| a.abs_diff(*b) <= 1)
    );
    assert!(actual.iter().any(|v| *v > 0));
}

#[test]
#[ignore = "requires a working wgpu adapter"]
fn nested_path_clip_masks_match_cpu_intersection_and_damage() {
    use resvg::tiny_skia as sk;
    let mut outer = kurbo::BezPath::new();
    outer.move_to((12., 8.));
    outer.line_to((60., 8.));
    outer.quad_to((72., 8.), (72., 20.));
    outer.line_to((72., 60.));
    outer.quad_to((72., 72.), (60., 72.));
    outer.line_to((12., 72.));
    outer.quad_to((0., 72.), (0., 60.));
    outer.line_to((0., 20.));
    outer.quad_to((0., 8.), (12., 8.));
    outer.close_path();
    let mut op = sk::PathBuilder::new();
    op.move_to(12., 8.);
    op.line_to(60., 8.);
    op.quad_to(72., 8., 72., 20.);
    op.line_to(72., 60.);
    op.quad_to(72., 72., 60., 72.);
    op.line_to(12., 72.);
    op.quad_to(0., 72., 0., 60.);
    op.line_to(0., 20.);
    op.quad_to(0., 8., 12., 8.);
    op.close();
    let op = op.finish().unwrap();
    let mut inner = kurbo::BezPath::new();
    inner.move_to((10., 10.));
    inner.line_to((75., 25.));
    inner.line_to((20., 75.));
    inner.close_path();
    let mut ip = sk::PathBuilder::new();
    ip.move_to(10., 10.);
    ip.line_to(75., 25.);
    ip.line_to(20., 75.);
    ip.close();
    let ip = ip.finish().unwrap();
    let mut partial = pollster::block_on(Renderer::new()).unwrap();
    let mut full = pollster::block_on(Renderer::new()).unwrap();
    for frame in 0..4 {
        let dx = frame as f64 + 4.25;
        let mut scene = Scene::new();
        scene.push_clip_layer(Affine::translate((dx, 0.5)), &outer);
        fill_rect(
            &mut scene,
            PaintColor::from_rgba8(200, 30, 50, 255),
            [0., 0., 96., 96.],
        );
        scene.push_clip_layer(Affine::translate((0., frame as f64 * 0.25)), &inner);
        fill_rect(
            &mut scene,
            PaintColor::from_rgba8(20, 80, 220, 255),
            [0., 0., 96., 96.],
        );
        scene.pop_layer();
        fill_rect(
            &mut scene,
            PaintColor::from_rgba8(0, 255, 0, 255),
            [2., 2., 8., 8.],
        );
        scene.pop_layer();
        fill_rect(
            &mut scene,
            PaintColor::from_rgba8(255, 0, 200, 255),
            [0., 0., 3., 3.],
        );
        let actual = render_incremental(&mut partial, &scene, [96, 96]);
        assert_eq!(actual, render_full(&mut full, &scene, [96, 96]));
        let mut mask = sk::Mask::new(96, 96).unwrap();
        mask.fill_path(
            &op,
            sk::FillRule::Winding,
            true,
            sk::Transform::from_translate(dx as f32, 0.5),
        );
        let mut both = mask.clone();
        both.intersect_path(
            &ip,
            sk::FillRule::Winding,
            true,
            sk::Transform::from_translate(0., frame as f32 * 0.25),
        );
        let mut expected = sk::Pixmap::new(96, 96).unwrap();
        let mut paint = sk::Paint::default();
        paint.set_color_rgba8(200, 30, 50, 255);
        let rect = sk::Rect::from_xywh(0., 0., 96., 96.).unwrap();
        expected.fill_rect(rect, &paint, sk::Transform::identity(), Some(&mask));
        paint.set_color_rgba8(20, 80, 220, 255);
        expected.fill_rect(rect, &paint, sk::Transform::identity(), Some(&both));
        paint.set_color_rgba8(0, 255, 0, 255);
        expected.fill_rect(
            sk::Rect::from_xywh(2., 2., 6., 6.).unwrap(),
            &paint,
            sk::Transform::identity(),
            Some(&mask),
        );
        paint.set_color_rgba8(255, 0, 200, 255);
        expected.fill_rect(
            sk::Rect::from_xywh(0., 0., 3., 3.).unwrap(),
            &paint,
            sk::Transform::identity(),
            None,
        );
        // tiny-skia uses integer source-over while the GPU blends float color
        // into UNORM after each draw. Separate coverage from color quantization.
        for (index, (actual, expected)) in actual.iter().zip(expected.data()).enumerate() {
            let tolerance = if index % 4 == 3 { 1 } else { 2 };
            assert!(
                actual.abs_diff(*expected) <= tolerance,
                "clip oracle mismatch frame={frame} byte={index}: {actual} != {expected}"
            );
        }
    }
}

#[test]
#[ignore = "requires a working wgpu adapter"]
fn large_nested_clip_and_isolated_group_use_the_visible_ancestor_extent() {
    let root = Rect::new(0., 0., 2400., 1500.);
    let bounds = Rect::new(1000.25, 500.5, 1240.75, 660.25);
    let inner = kurbo::Ellipse::new((2100., 580.), (1040., 710.), 0.1);
    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    let size = [2400, 1500];
    for isolated in [false, true] {
        renderer.trim_raster_cache();
        let mut scene = Scene::new();
        scene.push_clip_layer(Affine::IDENTITY, &bounds);
        if isolated {
            scene.push_layer(
                peniko::Compose::SrcOver,
                0.5,
                Affine::IDENTITY,
                &inner,
                None,
            );
        } else {
            scene.push_clip_layer(Affine::IDENTITY, &inner);
        }
        scene.fill(
            Fill::NonZero,
            Affine::IDENTITY,
            PaintColor::WHITE,
            None,
            &root,
        );
        scene.pop_layer();
        scene.pop_layer();

        let pixels = render_full(&mut renderer, &scene, size);
        let alpha = |x: usize, y: usize| pixels[(y * size[0] as usize + x) * 4 + 3];
        assert_eq!(alpha(1200, 580), if isolated { 128 } else { 255 });
        assert_eq!(alpha(1020, 580), 0, "outside the inner ellipse");
        assert_eq!(alpha(1250, 580), 0, "outside the ancestor scissor");
        let [(_, path_bytes), _, (_, mask_bytes)] = renderer.raster_cache_stats();
        assert!(
            (1..=42_000).contains(&(path_bytes + mask_bytes)),
            "isolated={isolated}, path={path_bytes}, mask={mask_bytes}",
        );
    }
}

#[test]
#[ignore = "requires a working wgpu adapter"]
fn disjoint_clip_masks_are_empty_and_pop_restores_the_parent() {
    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    let mut scene = Scene::new();
    scene.push_clip_layer(Affine::IDENTITY, &Circle::new((16., 16.), 8.));
    scene.push_clip_layer(Affine::IDENTITY, &Circle::new((70., 16.), 8.));
    fill_rect(&mut scene, PaintColor::WHITE, [0., 0., 96., 32.]);
    scene.pop_layer();
    fill_rect(
        &mut scene,
        PaintColor::from_rgba8(255, 0, 0, 255),
        [0., 0., 96., 32.],
    );
    scene.pop_layer();
    let pixels = render_incremental(&mut renderer, &scene, [96, 32]);
    assert_eq!(
        &pixels[(16 * 96 + 16) * 4..(16 * 96 + 16) * 4 + 4],
        [255, 0, 0, 255]
    );
    assert_eq!(
        &pixels[(16 * 96 + 70) * 4..(16 * 96 + 70) * 4 + 4],
        [0, 0, 0, 0]
    );
}

#[test]
#[ignore = "requires a working wgpu adapter and system fonts"]
fn raster_trim_releases_local_snapshots_and_rebuilds_identical_pixels() {
    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    let svg = plico_renderer::svg::SvgImage::parse(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24"><circle cx="12" cy="12" r="10" fill="#2590cc"/></svg>"##,
    ).unwrap();
    let mut scene = Scene::new();
    scene.push_clip_layer(Affine::IDENTITY, &Circle::new((25., 25.), 22.));
    scene.push_clip_layer(Affine::IDENTITY, &Circle::new((30., 25.), 20.));
    scene.fill(
        Fill::NonZero,
        Affine::IDENTITY,
        PaintColor::from_rgb8(220, 30, 60),
        None,
        &Circle::new((26., 26.), 18.),
    );
    scene.draw_svg(svg.document().clone(), Affine::translate((12., 12.)));
    scene.pop_layer();
    scene.pop_layer();
    let original = render_on_white(&mut renderer, &scene, [64, 64], true);
    assert!(
        renderer
            .raster_cache_stats()
            .iter()
            .all(|&(entries, bytes)| entries > 0 && bytes > 0)
    );
    let prepared = renderer.scene_prepare_stats().0;
    renderer.trim_raster_cache();
    renderer.trim_image_cache();
    assert_eq!(renderer.raster_cache_stats(), [(0, 0); 3]);
    let actual = render_on_white(&mut renderer, &scene, [64, 64], true);
    assert_eq!(actual, original);
    assert_eq!(renderer.scene_prepare_stats().0, prepared + 1);
    assert!(
        renderer
            .raster_cache_stats()
            .iter()
            .all(|&(entries, bytes)| entries > 0 && bytes > 0)
    );
    renderer.invalidate_scene_damage();
    assert_eq!(
        render_on_white(&mut renderer, &scene, [64, 64], true),
        original
    );
}

#[test]
#[ignore = "requires a working wgpu adapter"]
fn retired_page_image_sources_are_released_after_resize_and_removal() {
    use peniko::{Blob, ImageAlphaType, ImageBrush, ImageData, ImageFormat};
    use std::sync::atomic::{AtomicUsize, Ordering};
    struct Pixels {
        data: Vec<u8>,
        live: Arc<AtomicUsize>,
    }
    impl AsRef<[u8]> for Pixels {
        fn as_ref(&self) -> &[u8] {
            &self.data
        }
    }
    impl Drop for Pixels {
        fn drop(&mut self) {
            self.live.fetch_sub(1, Ordering::SeqCst);
        }
    }
    let live = Arc::new(AtomicUsize::new(0));
    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    for frame in 0..12 {
        live.fetch_add(1, Ordering::SeqCst);
        let pixels = Arc::new(Pixels {
            data: vec![255; (8 + frame) * 4 * 4],
            live: live.clone(),
        });
        let image = ImageBrush::new(ImageData {
            data: Blob::new(pixels),
            format: ImageFormat::Rgba8,
            alpha_type: ImageAlphaType::AlphaPremultiplied,
            width: (8 + frame) as u32,
            height: 4,
        });
        let mut scene = Scene::new();
        scene.draw_image((&image).into(), Affine::IDENTITY);
        render_incremental(&mut renderer, &scene, [64 + frame as u32, 48]);
        assert_eq!(
            live.load(Ordering::SeqCst),
            1,
            "historical CPU image retained at frame {frame}"
        );
        assert_eq!(renderer.image_cache_stats().0, 1);
    }
    render_incremental(&mut renderer, &Scene::new(), [80, 48]);
    assert_eq!(renderer.image_cache_stats().0, 0);
    assert_eq!(live.load(Ordering::SeqCst), 0);
}

#[test]
#[ignore = "requires a working wgpu adapter"]
fn matched_flight_paints_outside_its_parent_clip_and_respects_overlay_order() {
    use plico_tree::prelude::TreeView;
    use plico_tree::{prelude as tree, widgets::SharedImage};

    struct Flight {
        destination: bool,
        overlay: bool,
        shared: SharedImage,
        image: plico::ImageAsset,
    }

    impl TreeView for Flight {
        fn theme(&self) -> tree::Theme {
            tree::Theme::dark()
        }

        fn show(&mut self, ui: &mut tree::Ui<'_>) {
            let (x, width) = if self.destination {
                (240., 120.)
            } else {
                (16., 72.)
            };
            tree::column().size_full().show(ui, |ui| {
                tree::column()
                    .key(self.destination)
                    .absolute(x, 30.)
                    .size(width, 50.)
                    .clip(true)
                    .show(ui, |ui| {
                        tree::image(&self.image)
                            .size_full()
                            .cover(true)
                            .shared_element(&self.shared)
                            .show(ui);
                    });
            });
            tree::modal("Modal above the matched element", self.overlay).show(ui, |_| {});
        }
    }

    let mut png = Vec::new();
    image::ImageEncoder::write_image(
        image::codecs::png::PngEncoder::new(&mut png),
        &[239, 25, 42, 255],
        1,
        1,
        image::ExtendedColorType::Rgba8,
    )
    .unwrap();
    let size = (400, 180);
    let clock = plico::VirtualClock::default();
    let mut source = tree::TreeSource::with_clock(
        Flight {
            destination: false,
            overlay: false,
            shared: SharedImage::default(),
            image: plico::ImageAsset::from_bytes(&png),
        },
        clock.clone(),
    );
    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    let mut text = TextContext::new();
    renderer.configure_text(&mut text, 1.).unwrap();
    let mut scene = Scene::new();
    let mut pixels = |source: &mut tree::TreeSource<Flight>| {
        source
            .render_frame(&mut scene, &mut text, size, 1.)
            .unwrap();
        renderer
            .render_scene(&scene, [size.0, size.1], [0., 0., 0., 1.], false)
            .unwrap()
    };
    let sample = |rgba: &[u8], x: usize| rgba[(55 * size.0 as usize + x) * 4];
    let origin = pixels(&mut source);
    assert!(sample(&origin, 40) > 220);
    source.update(|view| {
        view.shared.retarget(plico::SpringOptions::SMOOTH);
        view.destination = true;
    });
    let handoff = pixels(&mut source);
    assert!(sample(&handoff, 40) > 220);
    assert!(sample(&handoff, 265) < 100);
    assert!(
        sample(&handoff, 98) < 100,
        "temporary crop must cut the wider destination"
    );
    clock.advance(std::time::Duration::from_millis(80)).unwrap();
    let flying = pixels(&mut source);
    let at = (88..230).find(|&x| sample(&flying, x) > 220).unwrap();
    source.update(|view| view.overlay = true);
    let covered = pixels(&mut source);
    assert!(sample(&covered, at) < 180);

    clock.advance(std::time::Duration::from_secs(2)).unwrap();
    source.update(|view| view.overlay = false);
    let landed = pixels(&mut source);
    assert!(sample(&landed, 265) > 220);
    assert!(sample(&landed, 40) < 100);
}
