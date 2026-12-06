#[path = "support/replay_profile.rs"]
mod replay_profile;

use kurbo::{Affine, Rect};
use peniko::{Color, Fill};
use plico_renderer::{PictureSource, Scene, SvgDocument, svg::SvgImage};
use plico_wgpu::{
    Draw, Renderer,
    image::{ImageQuad, ImageTint},
};
use std::time::Instant;

fn icon() -> SvgDocument {
    SvgImage::parse(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16">
          <path d="M0 0h16v16H0z" fill="#2590cc"/>
          <path d="M1 14C2 9 10 11 13 2" stroke="#ffbb40" fill="none"/>
        </svg>"##,
    )
    .unwrap()
    .document()
    .clone()
}

#[test]
#[ignore = "requires a working wgpu adapter"]
fn offscreen_svg_skips_raster_and_reappears_during_scroll() {
    let first = icon();
    let rotated = icon();
    let distant = icon();
    let mut partial = pollster::block_on(Renderer::new()).unwrap();
    let mut reference = pollster::block_on(Renderer::new()).unwrap();
    for (scroll, expected_cache_entries) in [(0., 2), (40., 2), (112., 3), (0., 3)] {
        let mut content = Scene::new();
        content.draw_svg(first.clone(), Affine::translate((8. - scroll, 8.)));
        content.draw_filtered_picture(
            PictureSource::RotatedSvg(rotated.clone(), 45 * 16),
            Affine::translate((34. - scroll, 8.)),
            None,
            false,
        );
        content.draw_svg(distant.clone(), Affine::translate((125. - scroll, 8.)));
        let mut scene = Scene::new();
        scene.push_clip_layer(Affine::IDENTITY, &Rect::new(0., 0., 32., 36.));
        scene.append_cached_scene(content.clone(), Affine::IDENTITY);
        scene.pop_layer();
        let actual = partial
            .render_scene(&scene, [160, 36], [0.; 4], true)
            .unwrap();
        let mut expected = reference
            .render_scene(&content, [160, 36], [0.; 4], false)
            .unwrap();
        for row in expected.as_chunks_mut::<{ 160 * 4 }>().0 {
            row[32 * 4..].fill(0);
        }
        assert_eq!(actual, expected, "scroll={scroll}");
        assert_eq!(partial.raster_cache_stats()[1].0, expected_cache_entries);
        if scroll == 0. {
            assert_ne!(actual[(16 * 160 + 31) * 4 + 3], 0, "rotated footprint");
        }
    }
    let mut scene = Scene::new();
    scene.draw_svg(first, Affine::translate((200., 0.)) * Affine::scale(2000.));
    assert!(matches!(
        partial.prepare_scene(&scene, [160, 36]),
        Err(plico_wgpu::Error::InvalidInput { .. })
    ));
}

#[test]
#[ignore = "requires a working wgpu adapter"]
fn tinted_svgs_share_coverage_atlas_without_changing_pixels() {
    let size = [288, 196];
    let icons: Vec<_> = (0..96).map(|_| icon()).collect();
    let mut packed = pollster::block_on(Renderer::new()).unwrap();
    let mut reference = pollster::block_on(Renderer::new()).unwrap();
    let mut initial_upload_bytes = 0;
    for (frame, tint) in [
        Color::new([0.137, 0.587, 0.929, 0.633]),
        Color::new([0.747, 0.461, 0.127, 0.813]),
    ]
    .into_iter()
    .enumerate()
    {
        let mut scene = Scene::new();
        let mut rgba_scene = Scene::new();
        for (i, icon) in icons.iter().enumerate() {
            let origin = (((i % 12) * 24 + 3) as f64, ((i / 12) * 24 + 3) as f64);
            let source = if i % 2 == 0 {
                PictureSource::Svg(icon.clone())
            } else {
                PictureSource::RotatedSvg(icon.clone(), 11 * 16)
            };
            let transform = Affine::translate(origin);
            rgba_scene.draw_filtered_picture(source.clone(), transform, None, false);
            scene.draw_filtered_picture(source, transform, Some(tint), i % 3 == 0);
        }
        let actual = packed.render_scene(&scene, size, [0.; 4], false).unwrap();
        let prepared = reference.prepare_scene(&rgba_scene, size).unwrap();
        let standalone_images: Vec<_> = prepared
            .draw_iter()
            .enumerate()
            .map(|(i, draw)| {
                let Draw::Image(image) = draw else {
                    panic!("expected an SVG image");
                };
                ImageQuad {
                    tint: Some(ImageTint::Color(tint.components)),
                    grayscale: i % 3 == 0,
                    quality: image.quality,
                    alpha: image.alpha,
                    // Sampling in the interior of a 1:1 quad is identical.
                    // Use separate RGBA textures for the reference.
                    extend: [peniko::Extend::Repeat; 2],
                    ..ImageQuad::new(image.quad, image.image.clone())
                }
            })
            .collect();
        let draws: Vec<_> = standalone_images.iter().map(Draw::Image).collect();
        let expected = reference.render_items(&draws, size, [0.; 4], 0.).unwrap();
        assert_eq!(actual, expected, "frame {frame}");
        assert_eq!(packed.image_cache_stats().0, 1);
        assert_eq!(reference.image_cache_stats().0, icons.len());
        assert_eq!(packed.batch_stats().draw_calls, 1);
        assert_eq!(reference.batch_stats().draw_calls, icons.len() as u64);
        assert_eq!(
            packed.raster_cache_stats()[1].1 * 4,
            reference.raster_cache_stats()[1].1
        );
        if frame == 0 {
            initial_upload_bytes = packed.image_upload_bytes();
            assert!(initial_upload_bytes * 2 < reference.image_upload_bytes());
            eprintln!(
                "96 tinted SVGs: packed={} bytes, standalone={} bytes",
                initial_upload_bytes,
                reference.image_upload_bytes(),
            );
        } else {
            assert_eq!(packed.image_upload_bytes(), initial_upload_bytes);
        }
    }
}

#[test]
#[ignore = "requires a working wgpu adapter"]
fn rotating_svg_reuses_vacant_coverage_without_reuploading_static_icons() {
    let size = [240, 144];
    let tint = Some(Color::from_rgba8(210, 159, 93, 205));
    let mut stable = Scene::new();
    for i in 0..48 {
        stable.draw_filtered_picture(
            PictureSource::Svg(icon()),
            Affine::translate(((i % 10 * 24 + 4) as f64, (i / 10 * 24 + 4) as f64)),
            tint,
            false,
        );
    }
    let rotor = icon();
    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    let mut reference = pollster::block_on(Renderer::new()).unwrap();
    let mut animated_uploads = Vec::new();
    // These angles alternate directions while keeping the same padded raster size.
    for (i, degrees) in [15, 75, 105, 165, 195, 255, 285, 345]
        .into_iter()
        .enumerate()
    {
        let mut scene = stable.clone();
        scene.draw_filtered_picture(
            PictureSource::RotatedSvg(rotor.clone(), degrees * 16),
            Affine::translate((12., 122.)),
            tint,
            false,
        );
        let before = renderer.image_upload_bytes();
        let actual = renderer.render_scene(&scene, size, [0.; 4], false).unwrap();
        reference.trim_image_cache();
        let expected = reference
            .render_scene(&scene, size, [0.; 4], false)
            .unwrap();
        assert_eq!(actual, expected, "frame {i}");
        assert_eq!(renderer.image_cache_stats().0, 1);
        if i > 0 {
            animated_uploads.push(renderer.image_upload_bytes() - before);
        }
    }
    eprintln!("animated upload bytes: {animated_uploads:?}");
    assert_eq!(animated_uploads, [24 * 24; 7]);
}

#[test]
#[ignore = "requires a working wgpu adapter"]
fn coverage_atlas_reclaims_space_after_size_changes() {
    let size = [512, 512];
    let tint = Some(Color::from_rgb8(210, 159, 93));
    let mut stabilized = Scene::new();
    stabilized.draw_filtered_picture(
        PictureSource::Svg(icon()),
        Affine::scale(126. / 16.),
        tint,
        false,
    );
    let mut initial = stabilized.clone();
    for i in 1..16 {
        initial.draw_filtered_picture(
            PictureSource::Svg(icon()),
            Affine::translate(((i % 4 * 128) as f64, (i / 4 * 128) as f64))
                * Affine::scale(126. / 16.),
            tint,
            false,
        );
    }
    stabilized.draw_filtered_picture(
        PictureSource::Svg(icon()),
        Affine::translate((130., 0.)) * Affine::scale(127. / 16.),
        tint,
        false,
    );
    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    let mut reference = pollster::block_on(Renderer::new()).unwrap();
    renderer
        .render_scene(&initial, size, [0.; 4], false)
        .unwrap();
    assert_eq!(renderer.batch_stats().draw_calls, 1);
    let expected = reference
        .render_scene(&stabilized, size, [0.; 4], false)
        .unwrap();
    for draws in [2, 1, 1] {
        let actual = renderer
            .render_scene(&stabilized, size, [0.; 4], false)
            .unwrap();
        assert_eq!(actual, expected);
        assert_eq!(renderer.batch_stats().draw_calls, draws);
    }
}

#[test]
#[ignore = "manual cold SVG preparation benchmark; requires a working wgpu adapter"]
fn profile_cold_svg_list_clip() {
    let icons: Vec<_> = (0..96).map(|_| icon()).collect();
    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    let mut samples = [Vec::new(), Vec::new()];
    for round in 0..40 {
        for step in 0..2 {
            let mode = (round % 2) ^ step;
            renderer.trim_raster_cache();
            let mut scene = Scene::new();
            let bottom = [4096., 180.][mode];
            scene.push_clip_layer(Affine::IDENTITY, &Rect::new(0., 0., 64., bottom));
            for (i, icon) in icons.iter().enumerate() {
                scene.draw_svg(
                    icon.clone(),
                    Affine::translate((4., i as f64 * 40.)) * Affine::scale(2.),
                );
            }
            scene.pop_layer();
            let start = Instant::now();
            std::hint::black_box(renderer.prepare_scene(&scene, [64, 4096]).unwrap());
            samples[mode].push(start.elapsed());
            let entries = renderer.raster_cache_stats()[1].0;
            assert_eq!(entries, [96, 5][mode]);
        }
    }
    samples
        .iter_mut()
        .for_each(|samples| samples.sort_unstable());
    eprintln!(
        "96 SVGs, full clip p50 {:.3?}; five visible, scroll clip p50 {:.3?}",
        samples[0][20], samples[1][20],
    );
}

#[test]
#[ignore = "manual cold SVG preparation benchmark; requires a working wgpu adapter"]
fn profile_tinted_svg_rotation() {
    let icons: Vec<_> = (0..64).map(|_| icon()).collect();
    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    let mut times = Vec::new();
    for frame in 0..60 {
        let mut scene = Scene::new();
        for (i, doc) in icons.iter().enumerate() {
            scene.draw_filtered_picture(
                PictureSource::RotatedSvg(doc.clone(), frame * 83),
                Affine::translate(((i % 8 * 32 + 8) as f64, (i / 8 * 32 + 8) as f64)),
                Some(Color::from_rgb8(112, 197, 230)),
                false,
            );
        }
        let start = Instant::now();
        std::hint::black_box(renderer.prepare_scene(&scene, [272; 2]).unwrap());
        times.push(start.elapsed());
    }
    times.sort_unstable();
    eprintln!(
        "64 rotating SVGs: prepare p50={:.3?} p95={:.3?}, CPU raster cache {:?}",
        times[30],
        times[57],
        renderer.raster_cache_stats()[1],
    );
}

fn svg_grid(columns: u32, rows: u32, clipped: bool) -> Scene {
    let svg = icon();
    let mut body = Scene::new();
    if clipped {
        body.push_clip_layer(
            Affine::IDENTITY,
            &Rect::new(
                4.25,
                5.5,
                f64::from(columns) * 24. - 3.,
                f64::from(rows) * 24. - 3.,
            )
            .to_rounded_rect(13.),
        );
    }
    for row in 0..rows {
        for col in 0..columns {
            let (x, y) = (f64::from(col) * 24., f64::from(row) * 24.);
            body.fill(
                Fill::NonZero,
                Affine::IDENTITY,
                Color::from_rgb8(37, 58, 81),
                None,
                &Rect::new(x + 1., y + 1., x + 23., y + 23.).to_rounded_rect(4.),
            );
            let transform = Affine::translate((x + 4., y + 4.));
            if (row + col).is_multiple_of(2) {
                body.draw_svg(svg.clone(), transform);
            } else {
                body.draw_filtered_picture(
                    PictureSource::RotatedSvg(svg.clone(), 12 * 16),
                    transform,
                    Some(Color::from_rgb8(245, 181, 77)),
                    false,
                );
            }
        }
    }
    if clipped {
        body.pop_layer();
    }
    body
}

fn grid_frame(grid: &Scene, x: f64, y: f64) -> Scene {
    let mut scene = Scene::new();
    scene.append_cached_scene(grid.clone(), Affine::IDENTITY);
    scene.fill(
        Fill::NonZero,
        Affine::IDENTITY,
        Color::from_rgba8(237, 58, 86, 175),
        None,
        &Rect::new(x, y, x + 11., y + 10.),
    );
    scene
}

#[test]
#[ignore = "requires a working wgpu adapter"]
fn unchanged_svg_grid_replays_with_its_clip_and_preserves_damage_pixels() {
    for clipped in [false, true] {
        let grid = svg_grid(16, 10, clipped);
        let mut kept = pollster::block_on(Renderer::new()).unwrap();
        let mut full = pollster::block_on(Renderer::new()).unwrap();
        for (i, (size, x, y)) in [
            ([384, 240], 10., 10.),
            ([384, 240], 90., 120.25),
            ([384, 240], 221., 42.),
            ([350, 200], 341., 185.),
            ([350, 200], 5., 7.),
            ([350, 200], 67., 19.),
        ]
        .into_iter()
        .enumerate()
        {
            let scene = grid_frame(&grid, x, y);
            let before = kept.scene_prepare_stats().0;
            let actual = kept.render_scene(&scene, size, [0.; 4], true).unwrap();
            let expected = full
                .render_scene(&scene.flattened(), size, [0.; 4], false)
                .unwrap();
            assert_eq!(actual, expected, "clipped={clipped}, frame={i}");
            let rebuild = matches!(i, 0 | 3);
            assert_eq!(
                kept.scene_prepare_stats().0 - before,
                if rebuild { 2 } else { 1 },
                "clipped={clipped}, frame={i}"
            );
            if !rebuild {
                assert!(kept.scene_damage_coverage(size) < 0.02);
            }
        }
    }
}

#[test]
#[ignore = "manual GPU SVG snapshot submission benchmark; not a CI threshold"]
fn profile_retained_svg_submission() {
    let size = [1280, 800];
    let grid = svg_grid(52, 30, true);
    let retained: Vec<_> = (0..48)
        .map(|i| {
            grid_frame(
                &grid,
                12. + f64::from(i) * 23.,
                15. + f64::from(i % 11) * 61.,
            )
        })
        .collect();
    replay_profile::profile_submission(&retained, size);
}
