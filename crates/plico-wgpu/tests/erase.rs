use crate::render_fixture::{render_full, render_incremental};
use crate::scene_fixture::fill_rect;
use kurbo::{Affine, Circle, Rect, RoundedRect};
use peniko::Color;
use plico_renderer::Scene;
use plico_wgpu::Renderer;

fn pixel(frame: &[u8], width: usize, x: usize, y: usize) -> [u8; 4] {
    frame[(width * y + x) * 4..][..4].try_into().unwrap()
}

#[test]
#[ignore = "requires a working wgpu adapter"]
fn rounded_erase_preserves_paint_order_and_tracks_retained_damage() {
    const SIZE: [u32; 2] = [96, 60];
    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    let mut direct = pollster::block_on(Renderer::new()).unwrap();
    let frame = |offset: f64| {
        let mut scene = Scene::new();
        fill_rect(
            &mut scene,
            Color::from_rgba8(255, 0, 0, 255),
            [0., 0., 96., 60.],
        );
        let mut hole = Scene::new();
        hole.erase(
            Affine::IDENTITY,
            &RoundedRect::new(0., 0., 30., 32., 8.),
            1.,
        );
        scene.append_cached_scene(hole, Affine::translate((offset, 8.)));
        scene.erase(Affine::IDENTITY, &Rect::new(68., 8., 85., 40.), 0.5);
        fill_rect(
            &mut scene,
            Color::from_rgba8(0, 0, 255, 255),
            [32., 16., 40., 24.],
        );
        scene
    };
    let pixels = render_incremental(&mut renderer, &frame(12.), SIZE);
    assert_eq!(pixel(&pixels, 96, 23, 20), [0, 0, 0, 0]);
    assert_eq!(pixel(&pixels, 96, 12, 8), [255, 0, 0, 255]);
    assert_eq!(pixel(&pixels, 96, 34, 20), [0, 0, 255, 255]);
    let partial = pixel(&pixels, 96, 75, 20);
    assert!((127..=128).contains(&partial[3]));
    assert_eq!(partial, [partial[3], 0, 0, partial[3]]);
    let moved = frame(24.);
    let pixels = render_incremental(&mut renderer, &moved, SIZE);
    assert_eq!(pixel(&pixels, 96, 23, 20), [255, 0, 0, 255]);
    assert_eq!(pixel(&pixels, 96, 45, 20), [0, 0, 0, 0]);
    assert!(renderer.scene_damage_coverage(SIZE) < 0.5);
    assert_eq!(pixels, render_full(&mut direct, &moved, SIZE));
}

#[test]
#[ignore = "requires a working wgpu adapter"]
fn path_erase_respects_rounded_ancestor_clip_and_restores_it() {
    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    let mut scene = Scene::new();
    let red = Color::from_rgba8(255, 0, 0, 255);
    let blue = Color::from_rgba8(0, 0, 255, 255);
    fill_rect(&mut scene, red, [0., 0., 64., 64.]);
    scene.push_clip_layer(Affine::IDENTITY, &RoundedRect::new(16., 16., 48., 48., 8.));
    scene.erase(Affine::IDENTITY, &Circle::new((27., 27.), 17.), 1.);
    fill_rect(&mut scene, blue, [39., 39., 52., 52.]);
    scene.pop_layer();
    let pixels = render_incremental(&mut renderer, &scene, [64, 64]);
    assert_eq!(pixel(&pixels, 64, 12, 27), [255, 0, 0, 255]);
    assert_eq!(pixel(&pixels, 64, 16, 16), [255, 0, 0, 255]);
    assert_eq!(pixel(&pixels, 64, 27, 27), [0, 0, 0, 0]);
    assert_eq!(pixel(&pixels, 64, 41, 41), [0, 0, 255, 255]);
    assert_eq!(pixel(&pixels, 64, 51, 51), [255, 0, 0, 255]);
}

#[test]
#[ignore = "requires a working wgpu adapter"]
fn mounted_native_underlay_opens_at_the_layout_slot_before_its_badge() {
    use plico_renderer::{FrameSource, TextContext};
    use plico_tree::prelude::*;

    struct Preview(plico::EmbeddedViewKey);
    impl TreeView for Preview {
        fn show(&mut self, ui: &mut Ui<'_>) {
            column().size_full().show(ui, |ui| {
                web_view(self.0)
                    .absolute(10., 8.)
                    .width(60.)
                    .height(40.)
                    .radius(10.)
                    .padding(4.)
                    .background(Color::Literal(0x0000ff))
                    .show(ui, |ui| {
                        box_()
                            .absolute(24., 16.)
                            .width(10.)
                            .height(8.)
                            .background(Color::Literal(0x00ff00))
                            .show(ui);
                    });
            });
        }
    }

    const SIZE: [u32; 2] = [96, 60];
    let key = plico::EmbeddedViewKey::from_parts(1, 1).unwrap();
    let mut source =
        TreeSource::new(Preview(key)).with_background(peniko::Color::from_rgba8(255, 0, 0, 255));
    let mut text = TextContext::new();
    let mut scene = Scene::new();
    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    let pixels = |source: &mut TreeSource<Preview>,
                  text: &mut TextContext,
                  scene: &mut Scene,
                  renderer: &mut Renderer| {
        source
            .render_frame(scene, text, (SIZE[0], SIZE[1]), 1.)
            .unwrap();
        renderer
            .render_scene(scene, SIZE, source.base_color().components, true)
            .unwrap()
    };

    let fallback = pixels(&mut source, &mut text, &mut scene, &mut renderer);
    assert_eq!(pixel(&fallback, 96, 40, 39), [0, 0, 255, 255]);
    source.set_embedded_view_underlays(&[key]);
    let active = pixels(&mut source, &mut text, &mut scene, &mut renderer);
    assert_eq!(
        source.composited_embedded_views()[0].frame,
        [14., 12., 66., 44.]
    );
    assert_eq!(pixel(&active, 96, 40, 39), [0, 0, 0, 0]);
    assert_eq!(pixel(&active, 96, 14, 12), pixel(&fallback, 96, 14, 12));
    assert_eq!(pixel(&active, 96, 40, 27), [0, 255, 0, 255]);
    assert_eq!(pixel(&active, 96, 40, 9), [0, 0, 255, 255]);
    assert_eq!(pixel(&active, 96, 90, 54), [255, 0, 0, 255]);

    // Wayland offscreen pages replace the opening without disturbing its
    // clipping, child order or the cached frame on either side of it.
    for color in [[255, 255, 0, 255], [0, 255, 255, 255]] {
        source.set_embedded_view_image(
            key,
            peniko::ImageData {
                data: peniko::Blob::new(std::sync::Arc::new(color.to_vec())),
                format: peniko::ImageFormat::Rgba8,
                alpha_type: peniko::ImageAlphaType::Alpha,
                width: 1,
                height: 1,
            },
        );
        let page = pixels(&mut source, &mut text, &mut scene, &mut renderer);
        assert_eq!(pixel(&page, 96, 40, 39), color);
        assert_eq!(pixel(&page, 96, 14, 12), pixel(&fallback, 96, 14, 12));
        assert_eq!(pixel(&page, 96, 40, 27), [0, 255, 0, 255]);
    }
    source.set_embedded_view_underlays(&[]);
    assert_eq!(
        pixels(&mut source, &mut text, &mut scene, &mut renderer),
        fallback
    );
    assert!(source.composited_embedded_views().is_empty());
    source.set_embedded_view_underlays(&[key]);
    assert_eq!(
        pixels(&mut source, &mut text, &mut scene, &mut renderer),
        active
    );
}
