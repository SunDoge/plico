#[path = "support/replay_profile.rs"]
mod replay_profile;

use kurbo::{Affine, Rect};
use peniko::{Color, Fill};
use plico_renderer::{PictureSource, Scene, SvgDocument, svg::SvgImage};
use plico_wgpu::Renderer;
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
