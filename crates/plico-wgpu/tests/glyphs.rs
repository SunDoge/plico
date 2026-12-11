#![cfg(all(feature = "system-text", target_os = "linux"))]

#[path = "support/render_fixture.rs"]
mod render_fixture;
use kurbo::{Affine, Rect};
use plico_renderer::{PaintCommand, PaintContext, Scene, TextContext};
use plico_wgpu::Renderer;
use render_fixture::{render_full, render_incremental};

#[test]
#[ignore = "requires a working wgpu adapter and system fonts"]
fn clipped_positioned_glyphs_submit_only_intersecting_bitmap_draws() {
    let mut text = TextContext::new();
    let layout = plico_renderer::text::layout_text(
        &mut text,
        &"A\u{301}\u{308} café 中文\n".repeat(96),
        22.,
    );
    let glyphs = text.glyph_scene(&layout);
    let mut clipped = pollster::block_on(Renderer::new()).unwrap();
    let mut reference = pollster::block_on(Renderer::new()).unwrap();
    let size = [200, 128];
    let clip = Rect::new(0., 28., 200., 76.);
    for y in [0., -19.5, -38., 0.] {
        let transform = Affine::translate((5.25, y));
        let mut scene = Scene::new();
        scene.push_clip_layer(Affine::IDENTITY, &clip);
        scene.append_cached_scene((*glyphs).clone(), transform);
        scene.pop_layer();
        let draws = clipped
            .prepare_scene(&scene, size)
            .unwrap()
            .storage_stats()
            .draws;
        assert!((1..=12).contains(&draws), "unexpected draw count {draws}");
        let actual = render_incremental(&mut clipped, &scene, size);
        let mut unclipped = Scene::new();
        unclipped.append_cached_scene((*glyphs).clone(), transform);
        let mut expected = render_full(&mut reference, &unclipped, size);
        let stride = size[0] as usize * 4;
        expected[..stride * 28].fill(0);
        expected[stride * 76..].fill(0);
        assert!(
            expected
                .as_chunks::<4>()
                .0
                .iter()
                .any(|pixel| pixel[3] > 100)
        );
        assert_eq!(actual, expected, "scroll position {y}");
    }
}

#[test]
#[ignore = "manual CPU preparation benchmark requiring wgpu and system fonts"]
fn profile_positioned_glyph_viewport() {
    use std::time::Instant;

    let mut text = TextContext::new();
    let lines: String = (0..110)
        .map(|index| format!("{index} Plico café A\u{301}\u{308} 中文\n"))
        .collect();
    let layout = plico_renderer::text::layout_text(&mut text, &lines, 20.);
    let glyphs = text.glyph_scene(&layout);
    let renderers = &mut [
        pollster::block_on(Renderer::new()).unwrap(),
        pollster::block_on(Renderer::new()).unwrap(),
    ];
    let mut times = [Vec::new(), Vec::new()];
    let mut draws = [0; 2];
    for step in 0..60 {
        let transform = Affine::translate((4. + f64::from(step) / 64., 4.));
        for run in 0..2 {
            let i = (step % 2) as usize ^ run;
            let mut scene = Scene::new();
            let height = [3600., 160.][i];
            scene.push_clip_layer(Affine::IDENTITY, &Rect::new(0., 0., 320., height));
            scene.append_cached_scene((*glyphs).clone(), transform);
            scene.pop_layer();
            let start = Instant::now();
            let frame = renderers[i].prepare_scene(&scene, [320, 3600]).unwrap();
            times[i].push(start.elapsed());
            draws[i] = frame.storage_stats().draws;
        }
    }
    for samples in &mut times {
        samples.sort_unstable();
    }
    assert!(draws[0] > 10 * draws[1]);
    eprintln!(
        "full: {} draws, p50 {:.3?}; viewport: {} draws, p50 {:.3?}",
        draws[0], times[0][30], draws[1], times[1][30]
    );
}

#[test]
#[ignore = "requires a working wgpu adapter and system fonts"]
fn identical_runs_at_different_baselines_reuse_the_same_raster() {
    let mut text = TextContext::new();
    let layout = plico_renderer::text::layout_text(&mut text, "Clipped café", 18.);
    let mut glyphs = (*text.glyph_scene(&layout)).clone();
    for command in glyphs.commands.iter_mut() {
        if let PaintCommand::GlyphRun { glyphs, .. } = command {
            for glyph in std::sync::Arc::make_mut(glyphs) {
                // Use exactly representable points so adding an integer in
                // f32 keeps the phase unchanged before rendering.
                glyph.x = (glyph.x * 64.).round() / 64.;
                glyph.y = (glyph.y * 64.).round() / 64.;
            }
        }
    }
    let mut shifted = glyphs.clone();
    for command in shifted.commands.iter_mut() {
        if let PaintCommand::GlyphRun { glyphs, .. } = command {
            for glyph in std::sync::Arc::make_mut(glyphs) {
                glyph.x += 13.;
                glyph.y += 29.;
            }
        }
    }
    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    let transform = Affine::translate((5.25, 13.5));
    let size = [200, 88];
    let mut reference = Scene::new();
    reference.append_cached_scene(glyphs, transform * Affine::translate((13., 29.)));
    let expected = render_full(&mut renderer, &reference, size);
    assert!(
        expected
            .as_chunks::<4>()
            .0
            .iter()
            .any(|pixel| pixel[3] > 100)
    );
    let entries = renderer.positioned_glyph_cache_stats().2;
    let mut scene = Scene::new();
    scene.append_cached_scene(shifted, transform);
    assert_eq!(render_full(&mut renderer, &scene, size), expected);
    assert_eq!(renderer.positioned_glyph_cache_stats().2, entries);
}

#[test]
#[ignore = "requires a working wgpu adapter and system fonts"]
fn retained_widget_text_matches_flattened_pixels_when_scrolling() {
    let mut text = TextContext::new();
    let layout = plico_renderer::text::layout_text(&mut text, "Plico עברית\n第二行 café 🙂", 21.);
    let mut retained = pollster::block_on(Renderer::new()).unwrap();
    let mut reference = pollster::block_on(Renderer::new()).unwrap();
    let mut previous = None;
    for y in [0., -8.25, -17.5, 0.] {
        let scale = 1.5;
        let mut paint = PaintContext::new_clipped(140., 37., 6., scale, &mut text);
        paint.draw_text_layout(&layout, [5.25, y]);
        let mut scene = Scene::new();
        scene.append_cached_scene(
            paint.finish(),
            Affine::scale(scale) * Affine::translate((12.5, 5.)),
        );
        let actual = render_incremental(&mut retained, &scene, [250, 80]);
        let expected = render_full(&mut reference, &scene.flattened(), [250, 80]);
        assert_eq!(actual, expected, "scroll offset {y}");
        assert!(actual.as_chunks::<4>().0.iter().any(|pixel| pixel[3] > 100));
        if let Some(previous) = previous {
            assert_ne!(actual, previous);
        }
        previous = Some(actual);
    }
}

#[test]
#[ignore = "requires a working wgpu adapter and system fonts"]
fn external_shaped_runs_use_native_raster_and_reuse_integer_motion() {
    let mut text = TextContext::new();
    let layout = plico_renderer::text::layout_text(&mut text, "Editor abc 中文", 18.);
    let glyphs = text.glyph_scene(&layout);
    assert!(
        glyphs
            .commands
            .iter()
            .any(|c| matches!(c, PaintCommand::GlyphRun { .. }))
    );
    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    let mut render = |x: f64| {
        let mut scene = Scene::new();
        scene.append_scene((*glyphs).clone(), Affine::translate((x, 4.)));
        render_full(&mut renderer, &scene, [240, 48])
    };
    let first = render(4.);
    assert!(first.as_chunks::<4>().0.iter().any(|p| p[3] > 100));
    let moved = render(14.);
    for y in 0..48 {
        assert_eq!(
            &first[(y * 240) * 4..(y * 240 + 230) * 4],
            &moved[(y * 240 + 10) * 4..((y + 1) * 240) * 4]
        );
    }
    let uploads = renderer.image_cache_stats().2;
    let cache = renderer.positioned_glyph_cache_stats();
    assert!(cache.0 > 0 && cache.2 > 0);
    let mut scene = Scene::new();
    scene.append_scene((*glyphs).clone(), Affine::translate((4., 4.)));
    assert_eq!(first, render_full(&mut renderer, &scene, [240, 48]));
    assert_eq!(
        renderer.image_cache_stats().2,
        uploads,
        "integer motion uploaded a new text bitmap"
    );
    assert_eq!(cache, renderer.positioned_glyph_cache_stats());
    renderer.trim_positioned_glyph_cache();
    assert_eq!(renderer.positioned_glyph_cache_stats(), (0, 0, 0, 0));
    assert_eq!(first, render_full(&mut renderer, &scene, [240, 48]));
}

#[test]
#[ignore = "requires a working wgpu adapter, Fontconfig and a variable font"]
fn variable_weight_changes_pixels_without_poisoning_prior_instances() {
    use std::sync::Arc;
    let list = std::process::Command::new("fc-list")
        .args([":variable=true", "-f", "%{family}\n"])
        .output()
        .unwrap();
    assert!(list.status.success());
    let families = std::str::from_utf8(&list.stdout).unwrap();
    let family: Arc<str> = families
        .lines()
        .next()
        .unwrap()
        .split(',')
        .next()
        .unwrap()
        .into();
    let mut text = TextContext::new();
    let mut build = |weight: f32| {
        let layout = plico_renderer::text::layout_text_styled_with_spacing(
            &mut text,
            Arc::from("S"),
            36.,
            weight,
            false,
            0.,
            None,
            plico_renderer::style::TextAlign::Start,
            [0, 0, 0, 255],
            Arc::from([]),
            Some(&family),
            None,
        );
        (*text.glyph_scene(&layout)).clone()
    };
    let low = build(100.);
    let high = build(900.);
    assert!(high.commands.iter().any(|c|matches!(c,PaintCommand::GlyphRun {normalized_coords,..} if normalized_coords.iter().any(|v|*v!=0))));
    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    let a = render_full(&mut renderer, &low, [128, 64]);
    let source_bytes = renderer.positioned_glyph_cache_stats().1;
    let b = render_full(&mut renderer, &high, [128, 64]);
    let mass = |pixels: &[u8]| {
        pixels
            .as_chunks::<4>()
            .0
            .iter()
            .map(|p| p[3] as u64)
            .sum::<u64>()
    };
    assert!(mass(&b) > mass(&a) * 12 / 10, "variable weight was ignored");
    assert_eq!(a, render_full(&mut renderer, &low, [128, 64]));
    let (faces, _, rasters, _) = renderer.positioned_glyph_cache_stats();
    assert_eq!(
        renderer.positioned_glyph_cache_stats().1,
        source_bytes,
        "variation instances duplicated source accounting"
    );
    assert_eq!(faces, 2);
    assert_eq!(rasters, 2);
}

#[test]
#[ignore = "requires a working wgpu adapter and system fonts"]
fn per_glyph_skew_updates_cache_and_damage_without_moving_layout() {
    let mut text = TextContext::new();
    let layout = plico_renderer::text::layout_text(&mut text, "A A", 24.);
    let base = text.glyph_scene(&layout);
    let mut partial = pollster::block_on(Renderer::new()).unwrap();
    let mut full = pollster::block_on(Renderer::new()).unwrap();
    let transforms = [
        None,
        Some(Affine::skew(0.3, 0.)),
        Some(Affine::translate((2., -3.)) * Affine::skew(0.3, 0.)),
        None,
    ];
    let mut first = Vec::new();
    for (step, transform) in transforms.into_iter().enumerate() {
        let mut scene = (*base).clone();
        for command in scene.commands.iter_mut() {
            if let PaintCommand::GlyphRun {
                glyph_transform, ..
            } = command
            {
                *glyph_transform = transform;
            }
        }
        let actual = render_incremental(&mut partial, &scene, [160, 64]);
        assert_eq!(actual, render_full(&mut full, &scene, [160, 64]));
        if step == 0 {
            first = actual;
        } else if step == 3 {
            assert_eq!(first, actual);
        } else {
            assert_ne!(first, actual, "glyph transform was ignored");
        }
    }
    assert_eq!(partial.positioned_glyph_cache_stats().2, 3);
    assert_eq!(
        render_incremental(&mut partial, &Scene::new(), [160, 64]),
        vec![0; 160 * 64 * 4]
    );
}

#[test]
#[ignore = "requires a working wgpu adapter and system fonts"]
fn affine_runs_match_transformed_positions_and_outline_matrices() {
    let mut text = TextContext::new();
    let layout = plico_renderer::text::layout_text(&mut text, "A B", 24.);
    let base = text.glyph_scene(&layout);
    let mut partial = pollster::block_on(Renderer::new()).unwrap();
    let mut full = pollster::block_on(Renderer::new()).unwrap();
    let mut reference = pollster::block_on(Renderer::new()).unwrap();
    for run in [
        Affine::translate((12., 10.)) * Affine::skew(-0.18, 0.),
        Affine::translate((20., 8.)) * Affine::scale_non_uniform(1.2, 0.8),
        Affine::translate((30., 16.)) * Affine::rotate(0.2),
        Affine::translate((90., 16.)) * Affine::scale_non_uniform(-1., 1.),
    ] {
        let mut scene = (*base).clone();
        for command in scene.commands.iter_mut() {
            if let PaintCommand::GlyphRun {
                transform,
                glyph_transform,
                ..
            } = command
            {
                *transform = run * *transform;
                *glyph_transform = Some(Affine::translate((2., -3.)) * Affine::skew(0.2, 0.));
            }
        }
        let mut expanded = scene.clone();
        for command in expanded.commands.iter_mut() {
            if let PaintCommand::GlyphRun {
                transform,
                glyph_transform,
                glyphs,
                ..
            } = command
            {
                let [a, b, c, d, _, _] = transform.as_coeffs();
                for glyph in std::sync::Arc::make_mut(glyphs) {
                    let point = *transform * kurbo::Point::new(glyph.x as f64, glyph.y as f64);
                    glyph.x = point.x as f32;
                    glyph.y = point.y as f32;
                }
                *glyph_transform = Some(
                    Affine::new([a, b, c, d, 0., 0.]) * glyph_transform.unwrap_or(Affine::IDENTITY),
                );
                *transform = Affine::IDENTITY;
            }
        }
        let actual = render_incremental(&mut partial, &scene, [160, 96]);
        assert_eq!(actual, render_full(&mut full, &scene, [160, 96]));
        let expected = render_full(&mut reference, &expanded, [160, 96]);
        for (i, (a, b)) in actual.iter().zip(&expected).enumerate() {
            assert!(a.abs_diff(*b) <= 1, "run={run:?} byte={i}: {a}/{b}");
        }
    }
    assert_eq!(
        render_incremental(&mut partial, &Scene::new(), [160, 96]),
        vec![0; 160 * 96 * 4]
    );
}

#[test]
#[ignore = "requires a working wgpu adapter and system fonts"]
fn emboldened_positioned_runs_render_wider_and_darker_than_plain() {
    let mut text = TextContext::new();
    let layout = plico_renderer::text::layout_text(&mut text, "Bold text bold 中文", 20.);
    let plain = text.glyph_scene(&layout);
    assert!(
        plain
            .commands
            .iter()
            .any(|c| matches!(c, PaintCommand::GlyphRun { .. })),
        "expected a positioned glyph run"
    );
    // Synthetic bold: the classic FreeType strength of about 1/24 em.
    let mut bold = plain.commands.clone();
    for command in bold.iter_mut() {
        if let PaintCommand::GlyphRun { embolden, .. } = command {
            *embolden = kurbo::Vec2::new(20. / 24., 20. / 24.);
        }
    }
    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    let mut scene = Scene::new();
    scene.commands = plain.commands.clone();
    let plain_pixels = renderer
        .render_scene(&scene, [260, 64], [0.; 4], false)
        .expect("plain run renders");
    let mut scene = Scene::new();
    scene.commands = bold;
    let bold_pixels = renderer
        .render_scene(&scene, [260, 64], [0.; 4], false)
        .expect("emboldened run must render instead of being rejected");
    let ink = |pixels: &[u8]| pixels.iter().map(|p| u32::from(*p)).sum::<u32>();
    let plain_ink = ink(&plain_pixels);
    let bold_ink = ink(&bold_pixels);
    assert!(
        bold_ink > plain_ink,
        "emboldening must add ink: {bold_ink} vs {plain_ink}"
    );
    // The widened strokes must reach further right than the plain coverage.
    let rightmost = |pixels: &[u8]| {
        (0..64)
            .rev()
            .flat_map(|y| (0..260).rev().map(move |x| (y, x)))
            .find(|&(y, x)| pixels[(y * 260 + x) * 4 + 3] > 40)
            .map(|(_, x)| x)
            .unwrap_or(0)
    };
    assert!(
        rightmost(&bold_pixels) >= rightmost(&plain_pixels),
        "emboldened coverage must not shrink"
    );
    // A second identical emboldened frame must hit the raster cache: the
    // embolden vector is part of the cache key, so this exercises reuse.
    let mut scene = Scene::new();
    let mut commands = plain.commands.clone();
    for command in commands.iter_mut() {
        if let PaintCommand::GlyphRun { embolden, .. } = command {
            *embolden = kurbo::Vec2::new(20. / 24., 20. / 24.);
        }
    }
    scene.commands = commands;
    let again = render_full(&mut renderer, &scene, [260, 64]);
    assert_eq!(bold_pixels, again);
}

#[test]
#[ignore = "requires a working wgpu adapter and system fonts"]
fn native_bitmaps_survive_the_gpu_image_path_without_dark_alpha_fringes() {
    use peniko::{Color, ImageQuality};
    use plico_native::text::{SystemText, TextRequest};
    use plico_renderer::image::RasterImage;

    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    let mut system = SystemText::new(1024 * 1024).unwrap();
    for scale in [1., 1.5, 2.] {
        let mut request = TextRequest::new("SsS fi 中文");
        request.scale = scale;
        request.color = [255, 0, 0, 180];
        let bitmap = system.rasterize(&request).unwrap();
        let raster = RasterImage::from_rgba(
            image::RgbaImage::from_raw(bitmap.pixels[0], bitmap.pixels[1], bitmap.rgba.clone())
                .unwrap(),
        )
        .with_quality(ImageQuality::Low);
        let mut scene = Scene::new();
        scene.draw_image(raster.brush().into(), Affine::translate((3., 5.)));
        // The opaque clear means premultiplied and straight-alpha output are identical.
        let size = [bitmap.pixels[0] + 6, bitmap.pixels[1] + 10];
        let output = renderer
            .render_scene(&scene, size, Color::WHITE.components, false)
            .unwrap();
        for y in 0..bitmap.pixels[1] {
            for x in 0..bitmap.pixels[0] {
                let i = (y as usize * bitmap.pixels[0] as usize + x as usize) * 4;
                let src = &bitmap.rgba[i..i + 4];
                let index = ((y + 5) * size[0] + x + 3) as usize * 4;
                let actual = &output[index..index + 4];
                for channel in 0..3 {
                    let expected = ((u32::from(src[channel]) * u32::from(src[3])
                        + 255 * (255 - u32::from(src[3]))
                        + 127)
                        / 255) as u8;
                    assert!(
                        actual[channel].abs_diff(expected) <= 1,
                        "{scale}x pixel {x},{y}: {actual:?}, expected {expected}"
                    );
                }
                assert_eq!(actual[3], 255);
            }
        }
    }
}
