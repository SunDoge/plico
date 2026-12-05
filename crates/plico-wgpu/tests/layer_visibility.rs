use kurbo::{Affine, Circle, Rect};
use peniko::{BlendMode, Color, Fill};
use plico_renderer::{
    Scene, SvgDocument,
    filter::{BlurEdge, GaussianBlur},
    svg::SvgImage,
};
use plico_wgpu::Renderer;
use std::time::Instant;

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

#[test]
#[ignore = "requires a working wgpu adapter"]
fn clipped_isolated_layers_skip_children_but_keep_visible_blur_halos() {
    let document = icon();
    let size = [128, 48];
    let blur = GaussianBlur {
        sigma: 4.,
        edge: BlurEdge::Transparent,
    };
    for masked in [false, true] {
        let mut partial = pollster::block_on(Renderer::new()).unwrap();
        let mut full = pollster::block_on(Renderer::new()).unwrap();
        for (frame, offset) in [84., 36., 84.].into_iter().enumerate() {
            let mut scene = Scene::new();
            scene.push_clip_layer(Affine::IDENTITY, &Rect::new(0., 0., 48., 48.));
            let transform = Affine::translate((offset, 0.));
            if masked {
                scene.push_layer(
                    BlendMode::default(),
                    0.8,
                    transform,
                    &Circle::new((16., 24.), 16.),
                    Some(blur),
                );
            } else {
                scene.push_layer(
                    BlendMode::default(),
                    0.8,
                    transform,
                    &Rect::new(0., 0., 32., 48.),
                    Some(blur),
                );
            }
            // The source starts to the right of the parent clip when the
            // layer is visible. Its blur must still reach into the viewport.
            scene.draw_svg(document.clone(), Affine::translate((offset + 14., 16.)));
            scene.pop_layer();
            scene.pop_layer();
            let actual = partial.render_scene(&scene, size, [0.; 4], true).unwrap();
            let expected = full.render_scene(&scene, size, [0.; 4], false).unwrap();
            assert_eq!(actual, expected, "masked={masked} frame={frame}");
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

#[test]
#[ignore = "requires a working wgpu adapter"]
fn empty_masked_blur_does_not_clip_the_following_draw() {
    let mut scene = Scene::new();
    scene.push_layer(
        BlendMode::default(),
        0.8,
        Affine::IDENTITY,
        &Circle::new((12., 12.), 8.),
        Some(GaussianBlur {
            sigma: 4.,
            edge: BlurEdge::Transparent,
        }),
    );
    scene.pop_layer();
    scene.fill(
        Fill::NonZero,
        Affine::IDENTITY,
        Color::WHITE,
        None,
        &Rect::new(28., 8., 44., 24.),
    );
    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    let actual = renderer
        .render_scene(&scene, [48, 32], [0.; 4], false)
        .unwrap();
    assert_eq!(&actual[(16 * 48 + 36) * 4..][..4], &[255; 4]);
}

#[test]
#[ignore = "manual cold isolated layer preparation benchmark; requires a working wgpu adapter"]
fn profile_cold_isolated_scroll_layers() {
    let icons: Vec<_> = (0..96).map(|_| icon()).collect();
    let scenes = [4096., 180.].map(|height| {
        let mut scene = Scene::new();
        scene.push_clip_layer(Affine::IDENTITY, &Rect::new(0., 0., 64., height));
        for (i, icon) in icons.iter().enumerate() {
            let y = i as f64 * 40.;
            scene.push_layer(
                BlendMode::default(),
                0.9,
                Affine::translate((0., y)),
                &Rect::new(0., 0., 48., 32.),
                None,
            );
            scene.draw_svg(icon.clone(), Affine::translate((8., y + 3.)));
            scene.pop_layer();
        }
        scene.pop_layer();
        scene
    });
    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    let mut samples = [Vec::new(), Vec::new()];
    for round in 0..40 {
        for step in 0..2 {
            let mode = (round % 2) ^ step;
            renderer.trim_raster_cache();
            let before = renderer.scene_prepare_stats().0;
            let start = Instant::now();
            std::hint::black_box(renderer.prepare_scene(&scenes[mode], [64, 4096]).unwrap());
            samples[mode].push(start.elapsed());
            assert_eq!(renderer.raster_cache_stats()[1].0, [96, 5][mode]);
            assert_eq!(renderer.scene_prepare_stats().0 - before, [97, 6][mode]);
        }
    }
    samples
        .iter_mut()
        .for_each(|samples| samples.sort_unstable());
    eprintln!(
        "96 layers, full clip p50 {:.3?}; five visible, scroll clip p50 {:.3?}",
        samples[0][20], samples[1][20],
    );
}
