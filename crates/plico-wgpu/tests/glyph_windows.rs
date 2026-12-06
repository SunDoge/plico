#![cfg(all(feature = "system-text", target_os = "linux"))]

use kurbo::Affine;
use plico_renderer::{PaintCommand, PaintContext, Scene, TextContext};
use plico_wgpu::Renderer;
use std::sync::Arc;

#[test]
#[ignore = "requires a working wgpu adapter and system fonts"]
fn glyph_windows_preserve_mixed_text_and_fractional_clip_edges() {
    use plico_renderer::text::{TextRun, layout_text_styled_with_spacing};

    let mut windowed = pollster::block_on(Renderer::new()).unwrap();
    let mut reference = pollster::block_on(Renderer::new()).unwrap();
    let mut text = TextContext::new();
    let scale = 1.5;
    windowed.configure_text(&mut text, scale).unwrap();
    let sample = "Plico café A\u{301}\u{308}\u{302}\u{308} עברית 漢字 🙂 ";
    let content = sample.repeat(3200);
    let layout = layout_text_styled_with_spacing(
        &mut text,
        content.into(),
        16.,
        400.,
        false,
        0.,
        None,
        plico_renderer::style::TextAlign::Start,
        [200, 40, 30, 255],
        Arc::from([TextRun {
            range: 0..sample.len() * 36,
            font_size: 29.,
            font_weight: 550.,
            font_italic: true,
            line_height: Some((0.85, true)),
            strikethrough: true,
            color: [30, 40, 200, 255],
        }]),
        None,
        Some(256.),
    );
    assert!(layout.len() >= 1024);
    let line_y = f64::from(layout.get(63).unwrap().metrics().baseline);
    let lower_line_y = f64::from(layout.get(layout.len() - 7).unwrap().metrics().baseline);
    let size = [440, 160];
    let parent = Affine::translate((6.25, 4.5));
    for offset in [
        0.,
        -line_y + 10.125,
        -line_y - 0.125,
        -line_y - 3.375,
        -lower_line_y + 10.125,
        0.,
    ] {
        let mut scenes = Vec::new();
        for window in [true, false] {
            let mut paint =
                PaintContext::new_clipped_at(266., 94., 6., scale, parent.as_coeffs(), &mut text);
            if window {
                paint.draw_text_layout_in_viewport(&layout, [3.25, offset]);
            } else {
                paint.draw_text_layout(&layout, [3.25, offset]);
            }
            let mut window = Scene::new();
            window.append_cached_scene(paint.finish(), Affine::scale(scale) * parent);
            scenes.push(window);
        }
        assert!(glyph_count(&scenes[0]) * 3 < glyph_count(&scenes[1]));
        let actual = windowed
            .render_scene(&scenes[0], size, [0.; 4], true)
            .unwrap();
        let expected = reference
            .render_scene(&scenes[1], size, [0.; 4], false)
            .unwrap();
        assert!(
            expected
                .as_chunks::<4>()
                .0
                .iter()
                .any(|pixel| pixel[3] > 100)
        );
        assert_eq!(actual, expected, "scroll offset {offset}");
    }
}

fn glyph_count(scene: &Scene) -> usize {
    scene
        .flattened()
        .commands
        .iter()
        .filter(|command| matches!(command, PaintCommand::GlyphRun { .. }))
        .count()
}

#[test]
#[ignore = "manual CPU benchmark requiring wgpu and system fonts"]
fn profile_glyph_window_scene_expansion() {
    use plico_renderer::text::layout_text_styled_with_spacing;
    use std::{hint::black_box, time::Instant};

    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    let mut text = TextContext::new();
    renderer.configure_text(&mut text, 1.).unwrap();
    let layout = layout_text_styled_with_spacing(
        &mut text,
        "Plico café 漢字 🙂 ".repeat(25_000).into(),
        13.,
        400.,
        false,
        0.,
        None,
        plico_renderer::style::TextAlign::Start,
        [200, 40, 30, 255],
        Arc::from([]),
        None,
        Some(408.),
    );
    let mut draw = |windowed, y| {
        let mut paint = PaintContext::new_clipped(440., 240., 0., 1., &mut text);
        if windowed {
            paint.draw_text_layout_in_viewport(&layout, [16., y]);
        } else {
            paint.draw_text_layout(&layout, [16., y]);
        }
        paint.finish().flattened()
    };
    let mut counts = [0; 2];
    for (mode, label) in [(0, "full"), (1, "windowed")] {
        let start = Instant::now();
        let scene = draw(mode == 1, 0.);
        let cold = start.elapsed();
        counts[mode] = glyph_count(&scene);
        eprintln!(
            "{label}: {} glyph runs, first encoding and expansion {cold:.3?}",
            counts[mode]
        );
    }
    let mut samples = [Vec::new(), Vec::new()];
    for step in 0..120 {
        let offset = -11.5 * f64::from(step);
        for trial in 0..2 {
            let mode = (step % 2) as usize ^ trial;
            let start = Instant::now();
            black_box(draw(mode == 1, offset));
            samples[mode].push(start.elapsed());
        }
    }
    for timings in &mut samples {
        timings.sort_unstable();
    }
    assert!(counts[0] > 100 * counts[1]);
    eprintln!(
        "full frame p50 {:.3?}; windowed frame p50 {:.3?}",
        samples[0][60], samples[1][60]
    );
}
