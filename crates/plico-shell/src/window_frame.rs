//! Native client-area clipping, independent of platform window decorations.
use kurbo::{Affine, Rect};
use peniko::Color;
use plico_renderer::{PaintCommand, Scene};

/// Clip a completed physical-pixel scene and select a transparent renderer clear.
///
/// The scene must be freshly assembled, before calling this once per frame.
/// No native input-region shaping is performed.
pub fn clip_window_frame(scene: &mut Scene, size: [u32; 2], radius: f64, base: Color) -> Color {
    let radius = radius.min(f64::from(size[0].min(size[1])) * 0.5);
    if !radius.is_finite() || radius <= 0. {
        return base;
    }
    let clip = Rect::new(0., 0., size[0] as f64, size[1] as f64).to_rounded_rect(radius);
    scene.commands.insert(
        0,
        PaintCommand::PushClip {
            transform: Affine::IDENTITY,
            clip: plico_renderer::PaintShape::record(&clip, 0.1),
        },
    );
    if base != Color::TRANSPARENT {
        scene.commands.insert(
            1,
            PaintCommand::Fill {
                fill: peniko::Fill::NonZero,
                transform: Affine::IDENTITY,
                brush: base.into(),
                brush_transform: None,
                shape: plico_renderer::PaintShape::record(
                    &Rect::new(0., 0., size[0] as f64, size[1] as f64),
                    0.1,
                ),
            },
        );
    }
    scene.commands.push(PaintCommand::PopLayer);
    Color::TRANSPARENT
}

/// Linux draws its decorations outside the application surface. Clip only a
/// floating, client-decorated window and keep the scene in content coordinates.
#[cfg(any(test, all(target_os = "linux", feature = "wgpu")))]
pub(crate) fn clip_linux_client(
    scene: &mut Scene,
    options: &plico_renderer::WindowOptions,
    metrics: &plico_renderer::WindowMetrics,
    base: Color,
) -> Color {
    if !options.linux_csd
        || options.decorations
        || metrics.maximized
        || metrics.fullscreen
        || !metrics.tiled_edges.is_empty()
    {
        return base;
    }
    clip_window_frame(
        scene,
        [metrics.physical_width, metrics.physical_height],
        f64::from(options.corner_radius) * metrics.scale_factor,
        base,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(all(target_os = "linux", feature = "x11"))]
    #[test]
    #[ignore = "requires an X11 display and working wgpu adapter; Xvfb is sufficient"]
    fn native_host_decorations_do_not_clip_the_client_area_twice() {
        use plico_window::Driver;
        let mut driver = plico_window_x11::X11Loop::connect().unwrap();
        let key = crate::initial_window_resource_key(0);
        driver
            .open(
                key,
                plico_renderer::WindowOptions::new()
                    .decorations(true)
                    .corner_radius(16)
                    .initial_inner_size(160, 120),
            )
            .unwrap();
        struct White;
        impl plico_renderer::FrameSource for White {
            fn base_color(&self) -> Color {
                Color::WHITE
            }
        }
        driver
            .tick(
                key,
                &mut (&mut White as &mut dyn plico_renderer::FrameSource),
            )
            .unwrap();
        let (_, rgba) = driver.capture(key).unwrap();
        assert_eq!(&rgba[..4], &[255; 4]);
    }
    #[test]
    fn linux_only_clips_floating_client_decorated_windows() {
        use plico_renderer::{WindowMetrics, WindowOptions, WindowResizeEdges};
        let options = WindowOptions::new()
            .linux_csd(true)
            .decorations(false)
            .corner_radius(16);
        let metrics = WindowMetrics {
            physical_width: 100,
            physical_height: 80,
            ..Default::default()
        };
        let mut scene = Scene::new();
        for (options, metrics) in [
            (options.clone().linux_csd(false), metrics),
            (options.clone().decorations(true), metrics),
            (options.clone().corner_radius(0), metrics),
            (
                options.clone(),
                WindowMetrics {
                    maximized: true,
                    ..metrics
                },
            ),
            (
                options.clone(),
                WindowMetrics {
                    fullscreen: true,
                    ..metrics
                },
            ),
            (
                options.clone(),
                WindowMetrics {
                    tiled_edges: WindowResizeEdges::LEFT,
                    ..metrics
                },
            ),
        ] {
            assert_eq!(
                clip_linux_client(&mut scene, &options, &metrics, Color::BLACK),
                Color::BLACK
            );
            assert!(scene.commands.is_empty());
        }
        assert_eq!(
            clip_linux_client(&mut scene, &options, &metrics, Color::BLACK),
            Color::TRANSPARENT
        );
        std::assert_matches!(scene.commands.as_slice(), [
            PaintCommand::PushClip { transform, .. },
            PaintCommand::Fill { .. },
            PaintCommand::PopLayer
        ] if *transform == Affine::IDENTITY);
    }

    #[test]
    fn rounded_window_has_transparent_corners_at_both_scales() {
        let folder = tempfile::tempdir().unwrap();
        for scale in [1, 2] {
            let mut scene = Scene::new();
            let size = [100 * scale, 80 * scale];
            scene.fill_shape(
                Color::from_rgb8(30, 40, 50),
                &Rect::new(0., 0., size[0] as f64, size[1] as f64),
            );
            let base = clip_window_frame(&mut scene, size, 12. * scale as f64, Color::BLACK);
            assert_eq!(base, Color::TRANSPARENT);
            let path = folder.path().join(format!("rounded-{scale}.png"));
            crate::renderer::render_to_png(&scene, size[0], size[1], base, path.to_str().unwrap())
                .unwrap();
            let image = image::open(path).unwrap().into_rgba8();
            assert_eq!(image.get_pixel(0, 0)[3], 0);
            assert_eq!(image.get_pixel(size[0] / 2, size[1] / 2)[3], 255);
            assert_eq!(image.get_pixel(size[0] / 2, 0)[3], 255);
        }
    }
}
