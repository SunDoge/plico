//! Headless scene rendering to PNG and RGBA pixels.

use std::path::{Path, PathBuf};

use image::ImageEncoder as _;
use peniko::Color;
use plico_renderer::Scene;
#[cfg(feature = "wgpu")]
pub(crate) use plico_renderer::image::unpremultiply_rgba8 as unpremultiply;
#[cfg(feature = "wgpu")]
use snafu::OptionExt;
use snafu::ResultExt;

/// Render a retained scene to an RGBA image using an enabled backend.
pub fn render_to_image(
    scene: &Scene,
    width: u32,
    height: u32,
    base_color: Color,
) -> crate::Result<image::RgbaImage> {
    if width == 0 || height == 0 || width > u16::MAX as u32 || height > u16::MAX as u32 {
        return Err(crate::Error::InvalidRenderSize { width, height });
    }
    #[cfg(feature = "wgpu")]
    {
        let mut renderer = pollster::block_on(plico_wgpu::Renderer::new())
            .map_err(|e| crate::Error::renderer(e.to_string()))?;
        let prepared = renderer
            .prepare_scene(scene, [width, height])
            .map_err(|e| crate::Error::renderer(e.to_string()))?;
        let mut pixels = renderer
            .render_prepared(&prepared, [width, height], base_color.components, 0.)
            .map_err(|e| crate::Error::renderer(e.to_string()))?;
        unpremultiply(&mut pixels);
        image::RgbaImage::from_raw(width, height, pixels)
            .context(crate::error::InvalidImageBufferSnafu { width, height })
    }
    #[cfg(not(feature = "wgpu"))]
    {
        let _ = (scene, width, height, base_color);
        Err(crate::Error::renderer("no offscreen renderer enabled"))
    }
}

/// Render `scene` and encode it as a PNG at `out_path`.
pub fn render_to_png(
    scene: &Scene,
    width: u32,
    height: u32,
    base_color: Color,
    out_path: &str,
) -> crate::Result<()> {
    let image = render_to_image(scene, width, height, base_color)?;
    save_png(&image, out_path)
}
pub(crate) fn save_png(image: &image::RgbaImage, out_path: &str) -> crate::Result<()> {
    image.save(out_path).context(crate::error::SavePngSnafu {
        path: PathBuf::from(out_path),
    })?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(out_path, std::fs::Permissions::from_mode(0o600)).context(
            crate::error::SecurePngSnafu {
                path: PathBuf::from(out_path),
            },
        )?;
    }
    Ok(())
}

/// Render into an already-open, atomically reserved PNG artifact.
pub fn render_to_png_file(
    scene: &Scene,
    width: u32,
    height: u32,
    base_color: Color,
    file: &mut std::fs::File,
    path: &Path,
) -> crate::Result<()> {
    let image = render_to_image(scene, width, height, base_color)?;
    write_png_file(&image, file, path)
}
pub(crate) fn write_png_file(
    image: &image::RgbaImage,
    file: &mut std::fs::File,
    path: &Path,
) -> crate::Result<()> {
    write_rgba8_png(file, [image.width(), image.height()], image.as_raw()).context(
        crate::error::SavePngSnafu {
            path: path.to_owned(),
        },
    )
}

/// Encode tightly packed straight-alpha RGBA for captures and native pasteboards.
pub fn write_rgba8_png(
    output: &mut dyn std::io::Write,
    [width, height]: [u32; 2],
    pixels: &[u8],
) -> image::ImageResult<()> {
    if pixels.is_empty() || plico_platform::rgba8_len(width, height) != Some(pixels.len()) {
        return Err(image::ImageError::Parameter(
            image::error::ParameterError::from_kind(
                image::error::ParameterErrorKind::DimensionMismatch,
            ),
        ));
    }
    image::codecs::png::PngEncoder::new(output).write_image(
        pixels,
        width,
        height,
        image::ExtendedColorType::Rgba8,
    )
}

/// Output profile shared by live window recording and offline preview captures.
/// Both accept odd source dimensions and produce a streamable H.264 MP4.
#[cfg(feature = "wgpu")]
pub const RECORDING_MP4_ARGS: &[&str] = &[
    "-vf",
    "pad=ceil(iw/2)*2:ceil(ih/2)*2",
    "-c:v",
    "libx264",
    "-preset",
    "fast",
    "-crf",
    "18",
    "-pix_fmt",
    "yuv420p",
    "-movflags",
    "+faststart",
];

#[cfg(test)]
mod tests {
    use super::*;
    use kurbo::{Affine, Rect};

    use std::sync::Arc;

    #[test]
    fn png_rejects_invalid_rasters_before_writing() {
        for (size, bytes) in [([u32::MAX; 2], 4), ([0, 1], 0), ([1, 2], 4)] {
            let mut output = Vec::new();
            let result = write_rgba8_png(&mut output, size, &vec![0; bytes]);
            assert!(matches!(result, Err(image::ImageError::Parameter(_))));
            assert!(output.is_empty());
        }
    }

    #[test]
    fn rejects_unrepresentable_render_sizes_before_gpu_initialization() {
        let scene = Scene::new();
        for (width, height) in [(0, 20), (20, 0), (65536, 20), (20, 65536)] {
            assert!(matches!(
                render_to_image(&scene, width, height, Color::TRANSPARENT),
                Err(crate::Error::InvalidRenderSize { .. })
            ));
        }
    }

    #[test]
    fn gpu_renderer_replays_plico_scene() {
        let mut scene = Scene::new();
        scene.fill_shape(
            Color::from_rgb8(20, 180, 240),
            &Rect::new(8.0, 8.0, 24.0, 24.0),
        );
        let image = render_to_image(&scene, 32, 32, Color::BLACK).unwrap();
        assert_eq!(image.get_pixel(16, 16).0, [20, 180, 240, 255]);
        assert_eq!(image.get_pixel(2, 2).0, [0, 0, 0, 255]);
    }

    #[test]
    fn gpu_renderer_preserves_a_transparent_clear() {
        let image = render_to_image(&Scene::new(), 8, 8, Color::TRANSPARENT).unwrap();
        assert_eq!(image.get_pixel(4, 4).0, [0, 0, 0, 0]);
    }

    #[test]
    fn gpu_renderer_draws_public_raster_images() {
        let raster =
            plico_renderer::WidgetRasterImage::from_rgba8(2, 2, [240, 20, 60, 255].repeat(4))
                .unwrap();
        let mut text = plico_renderer::TextContext::new();
        let mut paint = crate::PaintContext::new(16.0, 16.0, 1.0, &mut text);
        paint.draw_raster_image(&raster);
        let image = render_to_image(&paint.finish(), 16, 16, Color::BLACK).unwrap();
        assert_eq!(image.get_pixel(8, 8).0, [240, 20, 60, 255]);
    }

    #[test]
    fn gpu_renderer_composites_and_resizes_custom_wgsl() {
        let source = plico_renderer::ShaderEffectSource::new(
            "fn plico_effect(_uv: vec2<f32>) -> vec4<f32> { return vec4<f32>(0.0, 1.0, 0.0, 1.0); }",
        )
        .unwrap();
        let id = plico_renderer::ShaderEffectId::new();

        let mut text = plico_renderer::TextContext::new();
        let mut first = crate::PaintContext::new(18.0, 10.0, 1.0, &mut text).clipped(4.0);
        first.draw_shader_effect(id, source.clone(), 0.0, Arc::from([]));
        let first = render_to_image(&first.finish(), 18, 10, Color::BLACK).unwrap();
        assert_eq!(first.get_pixel(9, 5).0, [0, 255, 0, 255]);
        assert_eq!(first.get_pixel(0, 0).0, [0, 0, 0, 255]);

        let mut second = crate::PaintContext::new(9.0, 17.0, 1.0, &mut text);
        second.draw_shader_effect(id, source, 0.0, Arc::from([]));
        let second = render_to_image(&second.finish(), 9, 17, Color::BLACK).unwrap();
        assert_eq!(second.get_pixel(4, 8).0, [0, 255, 0, 255]);
    }

    #[test]
    fn shader_versions_in_one_scene_do_not_alias_textures_or_uniform_buffers() {
        let source = plico_renderer::ShaderEffectSource::new(
            "fn plico_effect(_uv: vec2<f32>) -> vec4<f32> { return plico.values[0]; }",
        )
        .unwrap();
        let id = plico_renderer::ShaderEffectId::new();
        let mut text = plico_renderer::TextContext::new();
        let mut left = crate::PaintContext::new(16., 16., 1., &mut text);
        left.draw_shader_effect(id, source.clone(), 0., [1., 0., 0., 1.].into());
        let left = left.finish();
        let mut right = crate::PaintContext::new(16., 16., 1., &mut text);
        right.draw_shader_effect(id, source, 0., [0., 1., 0., 1.].into());
        let right = right.finish();
        let mut scene = Scene::new();
        scene.append(left);
        scene.append_scene(right.clone(), Affine::translate((16., 0.)));
        let image = render_to_image(&scene, 32, 16, Color::BLACK).unwrap();
        assert_eq!(image.get_pixel(8, 8).0, [255, 0, 0, 255]);
        assert_eq!(image.get_pixel(24, 8).0, [0, 255, 0, 255]);
        let repeated = render_to_image(&scene, 32, 16, Color::BLACK).unwrap();
        assert_eq!(repeated.get_pixel(8, 8).0, [255, 0, 0, 255]);
        let single = render_to_image(&right, 16, 16, Color::BLACK).unwrap();
        assert_eq!(single.get_pixel(8, 8).0, [0, 255, 0, 255]);
        let restored = render_to_image(&scene, 32, 16, Color::BLACK).unwrap();
        assert_eq!(restored.get_pixel(8, 8).0, [255, 0, 0, 255]);
        assert_eq!(restored.get_pixel(24, 8).0, [0, 255, 0, 255]);
    }

    #[test]
    fn gpu_renderer_composites_complete_shader_modules() {
        let source = plico_renderer::ShaderEffectSource::new_module(
            r#"
struct Uniforms { size: vec2<f32>, time: f32, speed: f32, color: vec4<f32> };
@group(0) @binding(0) var<uniform> u: Uniforms;
@vertex fn vs_main(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let points = array<vec2<f32>, 3>(vec2(-1.0, -1.0), vec2(3.0, -1.0), vec2(-1.0, 3.0));
    return vec4(points[i], 0.0, 1.0);
}
@fragment fn fs_main() -> @location(0) vec4<f32> { return u.color; }
"#,
        )
        .unwrap();
        let values: Arc<[f32]> = [0.0, 0.0, 0.0, 1.0, 0.2, 0.4, 0.8, 1.0].into();
        let mut text = plico_renderer::TextContext::new();
        let mut paint = crate::PaintContext::new(12.0, 12.0, 1.0, &mut text);
        paint.draw_shader_effect(plico_renderer::ShaderEffectId::new(), source, 0.0, values);
        let image = render_to_image(&paint.finish(), 12, 12, Color::BLACK).unwrap();
        assert_eq!(image.get_pixel(6, 6).0, [51, 102, 204, 255]);
    }

    #[test]
    fn gpu_renderer_applies_retained_svg_transform() {
        let svg = plico_renderer::svg::SvgImage::parse(
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="8" height="8"><rect width="8" height="8" fill="#14b8a6"/></svg>"##,
        ).unwrap();
        let mut scene = Scene::new();
        scene.draw_svg(svg.document().clone(), Affine::translate((12.0, 6.0)));
        let image = render_to_image(&scene, 32, 24, Color::BLACK).unwrap();
        assert_eq!(image.get_pixel(14, 8).0, [20, 184, 166, 255]);
        assert_eq!(image.get_pixel(2, 2).0, [0, 0, 0, 255]);
    }

    #[test]
    fn gpu_renderer_composes_svg_groups_and_clip_paths() {
        let svg = plico_renderer::svg::SvgImage::parse(
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="12">
                <defs><clipPath id="clip"><path d="M0 0h4v4H0z"/></clipPath></defs>
                <g transform="translate(3 2)" clip-path="url(#clip)">
                    <g transform="translate(1 0)"><rect width="8" height="4" fill="#f43f5e"/></g>
                </g>
            </svg>"##,
        )
        .unwrap();
        let mut scene = Scene::new();
        scene.draw_svg(svg.document().clone(), Affine::translate((10.0, 5.0)));
        let image = render_to_image(&scene, 36, 24, Color::BLACK).unwrap();

        assert_eq!(image.get_pixel(15, 8).0, [244, 63, 94, 255]);
        assert_eq!(image.get_pixel(18, 8).0, [0, 0, 0, 255]);
    }
}
