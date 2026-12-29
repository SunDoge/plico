#![cfg(native_text)]

use crate::prelude::*;
use plico_renderer::PaintContext;
use std::sync::Arc;

#[plico_test::gpu("requires a working wgpu adapter and system fonts")]
fn glyph_windows_preserve_mixed_text_and_fractional_clip_edges() {
    use plico_renderer::text::{ParagraphRequest, TextRun};

    let (mut windowed, mut reference) = renderer_pair();
    let mut text = TextContext::new();
    let scale = 1.5;
    windowed.configure_text(&mut text, scale).unwrap();
    let sample = "Plico café A\u{301}\u{308}\u{302}\u{308} עברית 漢字 🙂 ";
    let content = sample.repeat(3200);
    let layout = text.layout_portable(ParagraphRequest {
        color: [200, 40, 30, 255],
        runs: Arc::from([TextRun {
            range: 0..sample.len() * 36,
            font_size: 29.,
            font_weight: 550.,
            font_italic: true,
            line_height: Some((0.85, true)),
            strikethrough: true,
            color: [30, 40, 200, 255],
        }]),
        width: Some(256.),
        ..text.text_request(content.into(), 16.)
    });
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
            let mut paint = PaintContext::new(266., 94., scale, &mut text)
                .clipped(6.)
                .local_to_window(parent);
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
        let actual = windowed.render_incremental(&scenes[0], size);
        let expected = reference.render_full(&scenes[1], size);
        assert!(
            expected
                .as_chunks::<4>()
                .0
                .iter()
                .any(|pixel| pixel[3] > 100)
        );
        assert_pixels!(actual, expected, 0, "scroll offset {offset}");
    }
}

fn glyph_count(scene: &Scene) -> usize {
    scene.count_commands(|command| matches!(command, PaintCommand::GlyphRun { .. }))
}

#[plico_test::gpu("requires a working wgpu adapter and system fonts")]
fn long_text_expands_only_visible_glyph_runs(mut renderer: Renderer) {
    let mut text = TextContext::new();
    renderer.configure_text(&mut text, 1.).unwrap();
    let (full, visible) = crate::render_fixture::glyph_window_counts(&mut text, glyph_count);
    assert!(visible > 0 && full > 100 * visible);
}
