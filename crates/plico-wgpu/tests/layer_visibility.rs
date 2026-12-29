use crate::prelude::*;
use kurbo::Circle;
use plico_renderer::{SvgDocument, filter::GaussianBlur, svg::SvgImage};

fn icon() -> SvgDocument {
    SvgImage::parse(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16">
            <path d="M0 0h16v16H0z" fill="#2590cc"/>
        </svg>"##,
    )
    .unwrap()
    .document()
    .clone()
}

#[plico_test::gpu]
fn clipped_isolated_layers_skip_children_but_keep_visible_blur_halos() {
    let document = icon();
    let size = [128, 48];
    let blur = GaussianBlur::new(4.);
    for masked in [false, true] {
        let (mut partial, mut full) = renderer_pair();
        for (frame, offset) in [84., 36., 84.].into_iter().enumerate() {
            let mut scene = Scene::new();
            scene.clip_rect([0., 0., 48., 48.]);
            let layer = Layer::new(0.8)
                .transform(Affine::translate((offset, 0.)))
                .blur(blur);
            if masked {
                scene.push_clipped_layer(layer, &Circle::new((16., 24.), 16.));
            } else {
                scene.push_clipped_layer(layer, &Rect::new(0., 0., 32., 48.));
            }
            // The source starts to the right of the parent clip when the
            // layer is visible. Its blur must still reach into the viewport.
            scene.draw_svg(document.clone(), Affine::translate((offset + 14., 16.)));
            scene.pop_layer();
            scene.pop_layer();
            let actual = partial.assert_replay(&mut full, &scene, size, [0.; 4], (masked, frame));
            assert_eq!(partial.raster_cache_stats()[1].0, usize::from(frame > 0));
            if frame == 1 {
                assert_ne!(actual[(24 * 128 + 47) * 4 + 3], 0, "visible halo");
                assert_eq!(actual[(24 * 128 + 48) * 4 + 3], 0, "parent clip");
            } else {
                assert!(actual.iter().all(|&byte| byte == 0));
            }
        }
    }
}

#[plico_test::gpu]
fn empty_masked_blur_does_not_clip_the_following_draw(mut renderer: Renderer) {
    let mut scene = Scene::new();
    scene.push_clipped_layer(
        Layer::new(0.8).blur(GaussianBlur::new(4.)),
        &Circle::new((12., 12.), 8.),
    );
    scene.pop_layer();
    scene.fill_rect(Color::WHITE, [28., 8., 44., 24.]);
    let actual = renderer.render_full(&scene, [48, 32]);
    assert_eq!(pixel_at(&actual, 48, 36, 16), [255; 4]);
}

#[plico_test::gpu]
fn only_visible_scroll_layers_prepare_children(mut renderer: Renderer) {
    let icons: Vec<_> = (0..96).map(|_| icon()).collect();
    let scenes = [4096., 180.].map(|height| {
        let mut scene = Scene::new();
        scene.clip_rect([0., 0., 64., height]);
        for (i, icon) in icons.iter().enumerate() {
            let y = i as f64 * 40.;
            scene.push_clipped_layer(
                Layer::new(0.9).transform(Affine::translate((0., y))),
                &Rect::new(0., 0., 48., 32.),
            );
            scene.draw_svg(icon.clone(), Affine::translate((8., y + 3.)));
            scene.pop_layer();
        }
        scene.pop_layer();
        scene
    });
    for (mode, scene) in scenes.iter().enumerate() {
        renderer.trim_raster_cache();
        let before = renderer.scene_prepare_stats().0;
        renderer.prepare_scene(scene, [64, 4096]).unwrap();
        assert_eq!(renderer.raster_cache_stats()[1].0, [96, 5][mode]);
        assert_eq!(renderer.scene_prepare_stats().0 - before, [97, 6][mode]);
    }
}
