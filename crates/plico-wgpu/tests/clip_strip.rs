use kurbo::{Affine, Circle, Rect};
use peniko::{Color, Fill};
use plico_renderer::{Scene, svg::SvgImage};
use plico_wgpu::Renderer;

#[test]
#[ignore = "requires a working wgpu adapter"]
fn resizing_a_rect_clip_repaints_the_edge_and_keeps_overlap_pixels() {
    let icon = SvgImage::parse(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24">
            <path d="M0 0h24v24H0z" fill="#544fca"/>
        </svg>"##,
    )
    .unwrap();
    let size = [256, 192];
    let mut partial = pollster::block_on(Renderer::new()).unwrap();
    let mut full = pollster::block_on(Renderer::new()).unwrap();
    for (i, bounds) in [
        Rect::new(16.25, 12.5, 248.25, 162.25),
        Rect::new(16.25, 12.5, 248.25, 174.75),
        Rect::new(24.25, 12.5, 248.25, 174.75),
        Rect::new(24.25, 9.5, 248.25, 174.75),
        Rect::new(24.25, 9.5, 238.75, 174.75),
        Rect::new(24.25, 9.5, 238.75, 164.75),
        Rect::new(24.25, 9.5, 245.25, 171.25),
        Rect::new(17.75, 13., 239.75, 166.25),
        Rect::new(16.25, 13., 239.75, 166.25),
    ]
    .into_iter()
    .enumerate()
    {
        let mut scene = Scene::new();
        scene.push_clip_layer(Affine::IDENTITY, &bounds);
        let color = if i == 8 {
            Color::from_rgb8(50, 130, 220)
        } else {
            Color::from_rgb8(170, 220, 140)
        };
        scene.fill(
            Fill::NonZero,
            Affine::IDENTITY,
            color,
            None,
            &Rect::new(2., 2., 254., 190.),
        );
        scene.push_clip_layer(Affine::IDENTITY, &Rect::new(10., 5., 245., 185.));
        scene.fill(
            Fill::NonZero,
            Affine::IDENTITY,
            Color::from_rgba8(210, 150, 60, 160),
            None,
            &Circle::new((125.5, 114.25), 79.),
        );
        scene.draw_svg(icon.document().clone(), Affine::translate((112., 160.)));
        scene.pop_layer();
        scene.pop_layer();
        let actual = partial.render_scene(&scene, size, [1.; 4], true).unwrap();
        let expected = full.render_scene(&scene, size, [1.; 4], false).unwrap();
        assert!(actual == expected, "frame {i}");
        let coverage = partial.scene_damage_coverage(size);
        if i == 8 {
            assert!(
                coverage > 0.5,
                "changed background must invalidate its interior"
            );
        } else if i != 0 {
            assert!(coverage > 0. && coverage < 0.16, "frame {i}: {coverage}");
        }
    }
}

#[test]
#[ignore = "requires a working wgpu adapter"]
fn disjoint_clip_moves_repaint_both_footprints_and_keep_the_gap() {
    let size = [240, 160];
    let mut partial = pollster::block_on(Renderer::new()).unwrap();
    let mut full = pollster::block_on(Renderer::new()).unwrap();
    for (frame, clip) in [
        Rect::new(10.25, 10.25, 55.75, 45.75),
        Rect::new(178.25, 108.25, 224.75, 148.75),
        Rect::new(226.25, -18.5, 271.75, 17.5),
        Rect::new(10.25, 10.25, 55.75, 45.75),
    ]
    .into_iter()
    .enumerate()
    {
        let mut scene = Scene::new();
        scene.fill(
            Fill::NonZero,
            Affine::IDENTITY,
            Color::from_rgb8(80, 135, 210),
            None,
            &Rect::new(92., 56., 150., 102.),
        );
        scene.push_clip_layer(Affine::IDENTITY, &clip);
        scene.fill(
            Fill::NonZero,
            Affine::IDENTITY,
            Color::from_rgba8(220, 125, 30, 160),
            None,
            &Rect::new(0., 0., 280., 160.),
        );
        scene.pop_layer();
        let actual = partial.render_scene(&scene, size, [1.; 4], true).unwrap();
        let expected = full.render_scene(&scene, size, [1.; 4], false).unwrap();
        assert!(actual == expected, "frame {frame}");
        if frame != 0 {
            let coverage = partial.scene_damage_coverage(size);
            assert!(
                coverage > 0. && coverage < 0.12,
                "frame {frame}: {coverage}"
            );
        }
    }
}

#[test]
#[ignore = "requires a working wgpu adapter"]
fn two_clip_edits_repaint_only_the_changed_edges() {
    let size = [240, 160];
    let mut partial = pollster::block_on(Renderer::new()).unwrap();
    let mut full = pollster::block_on(Renderer::new()).unwrap();
    for nested in [false, true] {
        for (frame, movement) in [0., 3.5, 8., -2.25, 0.].into_iter().enumerate() {
            let mut scene = Scene::new();
            for (index, (clip, brush)) in [
                (
                    Rect::new(8.25, 8.75, 140.25, 132.25 + movement),
                    Color::from_rgba8(235, 120, 55, 160),
                ),
                (
                    Rect::new(96.25, 30.75, 213.75 + movement, 150.25),
                    Color::from_rgba8(42, 155, 235, 175),
                ),
            ]
            .into_iter()
            .enumerate()
            {
                scene.push_clip_layer(Affine::IDENTITY, &clip);
                scene.fill(
                    Fill::NonZero,
                    Affine::IDENTITY,
                    brush,
                    None,
                    &Rect::new(3., 3., 239., 159.),
                );
                if index != 0 || !nested {
                    scene.pop_layer();
                }
            }
            if nested {
                scene.pop_layer();
            }
            let actual = partial.render_scene(&scene, size, [1.; 4], true).unwrap();
            let expected = full.render_scene(&scene, size, [1.; 4], false).unwrap();
            assert!(actual == expected, "nested={nested}, frame={frame}");
            if frame != 0 {
                let coverage = partial.scene_damage_coverage(size);
                assert!(
                    coverage > 0. && coverage < 0.12,
                    "frame {frame}: {coverage}"
                );
            }
        }
    }
}

#[test]
#[ignore = "requires a working wgpu adapter"]
fn resized_bitmap_clip_preserves_overlap_and_repaints_replaced_pixels() {
    use peniko::{Blob, ImageAlphaType, ImageBrush, ImageData, ImageFormat};
    use plico_renderer::PictureSource;
    use std::sync::Arc;

    let brush = |bias: u8| {
        let pixels: Vec<u8> = (0..128_u32 * 128)
            .flat_map(|i| [bias, (i / 7) as u8, (i / 128) as u8, 210])
            .collect();
        ImageBrush::new(ImageData {
            data: Blob::new(Arc::new(pixels)),
            format: ImageFormat::Rgba8,
            alpha_type: ImageAlphaType::Alpha,
            width: 128,
            height: 128,
        })
    };
    let original = brush(36);
    let changed = brush(220);
    let size = [256, 192];
    let mut partial = pollster::block_on(Renderer::new()).unwrap();
    let mut full = pollster::block_on(Renderer::new()).unwrap();

    for (frame, (clip, image)) in [
        (Rect::new(13.25, 14.75, 232.75, 147.25), &original),
        (Rect::new(13.25, 14.75, 236.25, 151.75), &original),
        (Rect::new(13.25, 17.25, 236.25, 145.5), &original),
        (Rect::new(14.75, 17.25, 237.75, 147.25), &changed),
    ]
    .into_iter()
    .enumerate()
    {
        let mut scene = Scene::new();
        scene.push_clip_layer(Affine::IDENTITY, &clip);
        scene.fill(
            Fill::NonZero,
            Affine::translate((3., 9.)) * Affine::scale(1.85),
            image,
            None,
            &Rect::new(0., 0., 128., 96.).to_rounded_rect(8.),
        );
        scene.draw_filtered_picture(
            PictureSource::Bitmap(original.clone()),
            Affine::translate((153.25, 89.5)) * Affine::scale_non_uniform(0.7, 0.5),
            Some(Color::from_rgba8(215, 137, 82, 175)),
            true,
        );
        scene.pop_layer();
        let actual = partial.render_scene(&scene, size, [1.; 4], true).unwrap();
        let expected = full.render_scene(&scene, size, [1.; 4], false).unwrap();
        assert!(actual == expected, "frame {frame}");
        let coverage = partial.scene_damage_coverage(size);
        match frame {
            1 | 2 => assert!(
                coverage > 0. && coverage < 0.12,
                "frame {frame}: {coverage}"
            ),
            3 => assert!(coverage > 0.4, "changed image must invalidate its interior"),
            _ => {}
        }
    }
}
