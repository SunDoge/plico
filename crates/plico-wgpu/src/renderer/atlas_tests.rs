use super::*;
use crate::{
    Draw,
    render_fixture::RenderFixture,
    text::{GlyphLayout, TextRequest, TextRun},
};

/// Pin the first ink pixel even for glyphs larger than the test viewport.
fn ink_origin(layout: &GlyphLayout, x: f64) -> [f64; 2] {
    let glyph = &layout.glyphs()[0];
    [
        x - glyph.x - glyph.ink_bounds[0],
        8. - glyph.y - glyph.ink_bounds[1],
    ]
}

fn layout_at(renderer: &mut Renderer, text: &str, size: f64) -> GlyphLayout {
    let mut request = TextRequest::new(text);
    request.size = size;
    renderer.layout_text(&request).unwrap()
}

/// Simulate another document filling the fixed storage while the positioned
/// layout itself stays alive, optionally preserving one parent glyph.
fn exhaust_atlas(renderer: &mut Renderer, parent: Option<&GlyphLayout>) {
    let fill = layout_at(renderer, "MNABCDEFGH", 1000.);
    let atlas = renderer.atlas.as_mut().unwrap();
    atlas.clear();
    if let Some(parent) = parent {
        atlas.get(&parent.glyphs()[0], 0).unwrap();
    }
    for glyph in fill.glyphs() {
        for phase in 0..4 {
            match atlas.get(glyph, phase) {
                Ok(_) => {}
                Err(plico_text::text::Error::AtlasFull) => return,
                Err(error) => panic!("{error}"),
            }
        }
    }
    panic!("fixture did not exhaust the atlas");
}

#[test]
#[ignore = "requires system fonts and a working wgpu adapter"]
fn child_layer_cannot_recycle_parent_glyph_uvs() {
    use kurbo::{Affine, Rect};
    use plico_renderer::{Scene, testing::plain_paragraph};
    use std::sync::Arc;
    let mut renderer = crate::render_fixture::fresh_renderer();
    let request = |text: &str, color| {
        let mut request = plain_paragraph(text, 1000., None);
        request.color = color;
        Arc::new(request)
    };
    let first = request("W", [200, 0, 0, 255]);
    let second = request("Z", [0, 0, 200, 255]);
    let w = renderer.paragraph_layout(first.clone(), 1.).unwrap();
    let z = renderer.paragraph_layout(second.clone(), 1.).unwrap();
    let origin = |layout: &GlyphLayout, x: f64| {
        let [x, y] = ink_origin(layout, x);
        Affine::translate((x, y))
    };
    let mut scene = Scene::new();
    scene.draw_paragraph(first, origin(&w, 8.));
    scene.push_clipped_layer(0.5, &Rect::new(0., 0., 256., 64.));
    scene.draw_paragraph(second, origin(&z, 64.));
    scene.pop_layer();
    let expected = renderer.render_on_white(&scene, [256, 64], false);
    exhaust_atlas(&mut renderer, Some(&w));
    let recycled = renderer.text_stats().recycled_frames;
    let retained = renderer.render_on_white(&scene, [256, 64], false);
    assert_eq!(retained, expected);
    assert_eq!(renderer.text_stats().recycled_frames, recycled);

    // Only a child that needs drawing should force glyph atlas recycling.
    renderer.force_layer_repaint = true;
    let actual = renderer.render_on_white(&scene, [256, 64], false);
    assert_eq!(
        actual, expected,
        "child layer invalidated already prepared parent UVs"
    );
    assert_eq!(renderer.text_stats().recycled_frames, recycled + 1);
}

#[test]
#[ignore = "requires system fonts and a working wgpu adapter"]
fn full_atlas_recycles_before_draw_without_stale_uvs() {
    let mut renderer = crate::render_fixture::fresh_renderer();
    let layout = layout_at(&mut renderer, "W", 1000.);
    let origin = ink_origin(&layout, 8.);
    let draws = [Draw::Text(TextRun::new(&layout, origin, [0., 0., 0., 1.]))];
    let expected = renderer.render_draws(&draws, [256, 64], [1.; 4]);
    exhaust_atlas(&mut renderer, None);
    let pixels = renderer.render_draws(&draws, [256, 64], [1.; 4]);
    assert_eq!(
        pixels, expected,
        "cache recycling used stale glyph rectangles"
    );
    let stats = renderer.text_stats();
    assert_eq!(stats.recycled_frames, 1);
    assert_eq!(stats.atlas_cpu_bytes, 16 * 1024 * 1024);
    assert_eq!(stats.atlas_gpu_bytes, 16 * 1024 * 1024);
}

#[test]
#[ignore = "requires system fonts and a working wgpu adapter"]
fn growing_native_atlas_preserves_warm_glyphs_in_the_same_batch() {
    let mut renderer = crate::render_fixture::fresh_renderer();
    let small = renderer.layout_text(&TextRequest::new("Atlas")).unwrap();
    let large = layout_at(&mut renderer, "M", 320.);
    let origin = ink_origin(&large, 128.);
    let ink = [0., 0., 0., 1.];
    let draws = [
        Draw::Text(TextRun::new(&small, [4., 4.], ink)),
        Draw::Text(TextRun::new(&large, origin, ink)),
    ];
    let mut draw = |count| {
        let frame = renderer.render_draws(&draws[..count], [512, 320], [1.; 4]);
        (frame, renderer.text_stats())
    };
    let (before, initial) = draw(1);
    assert_eq!(initial.atlas_cpu_bytes, 1024 * 1024);
    assert_eq!(initial.atlas_gpu_bytes, initial.atlas_cpu_bytes);
    let (grown, after) = draw(2);
    assert!(after.atlas_gpu_bytes > initial.atlas_gpu_bytes);
    assert_eq!(after.atlas_cpu_bytes, after.atlas_gpu_bytes);
    assert_ne!(before, grown);
    assert!(before.iter().any(|&v| v < 128));
    for (old, new) in before
        .as_chunks::<{ 512 * 4 }>()
        .0
        .iter()
        .zip(grown.as_chunks::<{ 512 * 4 }>().0)
    {
        assert_eq!(&old[..112 * 4], &new[..112 * 4]);
    }
    let (warm, stats) = draw(2);
    assert_eq!(warm, grown);
    assert_eq!(stats.uploaded_bytes, after.uploaded_bytes);
}
