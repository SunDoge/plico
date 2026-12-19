//! Construct the native drag image at the window's display density.
#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
use super::*;
#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
use winit::icon::{Icon, RgbaIcon};

#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
pub(in crate::app) fn image_icon(bytes: &[u8], hotspot: [i32; 2], scale: f64) -> Option<DragIcon> {
    image_pixels(bytes, hotspot, scale).and_then(rgba_icon)
}

pub(in crate::app) fn image_pixels(bytes: &[u8], hotspot: [i32; 2], scale: f64) -> Option<Pixels> {
    let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    let mut limits = image::Limits::default();
    // MyGO drag.go::dragImage accepts source dimensions through 4096 pixels.
    limits.max_image_width = Some(4096);
    limits.max_image_height = Some(4096);
    reader.limits(limits);
    let pixels = reader.decode().ok()?.into_rgba8();
    let scaled = |n: u32| (f64::from(n) * scale).round().max(1.) as u32;
    let (width, height) = (scaled(pixels.width()), scaled(pixels.height()));
    let scaled_bytes = u64::from(width)
        .checked_mul(u64::from(height))?
        .checked_mul(4)?;
    if image::Limits::default()
        .max_alloc
        .is_some_and(|limit| scaled_bytes > limit)
    {
        return None;
    }
    let pixels = if pixels.dimensions() == (width, height) {
        pixels
    } else {
        image::imageops::resize(&pixels, width, height, image::imageops::FilterType::Nearest)
    };
    let [offset_x, offset_y] = hotspot.map(|p| (-f64::from(p) * scale).round() as i32);
    Some(Pixels {
        image: pixels,
        offset: [offset_x, offset_y],
    })
}

pub(in crate::app) struct Pixels {
    pub image: image::RgbaImage,
    pub offset: [i32; 2],
}

#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
fn rgba_icon(
    Pixels {
        image: pixels,
        offset: [offset_x, offset_y],
    }: Pixels,
) -> Option<DragIcon> {
    let (width, height) = pixels.dimensions();
    let icon = Icon(Arc::new(
        RgbaIcon::new(pixels.into_raw(), width, height).ok()?,
    ));
    Some(DragIcon {
        icon,
        offset_x,
        offset_y,
    })
}

#[cfg(feature = "wgpu")]
#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
pub(in crate::app) fn drag_icon(
    image: &image::RgbaImage,
    preview: plico_renderer::NativeDragPreview,
    scale: f64,
    offset: [f64; 2],
) -> Option<DragIcon> {
    drag_pixels(image, preview, scale, offset).and_then(rgba_icon)
}

#[cfg(feature = "wgpu")]
pub(in crate::app) fn drag_pixels(
    image: &image::RgbaImage,
    preview: plico_renderer::NativeDragPreview,
    scale: f64,
    offset: [f64; 2],
) -> Option<Pixels> {
    let [x0, y0, x1, y1] = preview.bounds;
    let [px, py] = preview.grab;
    let axis = |min: i32, max: i32, grab: i32, offset: f64, limit: u32| {
        let physical = |value| ((f64::from(value) + offset) * scale).round() as i32;
        let lo = physical(min).clamp(0, limit as i32);
        let hi = physical(max).clamp(lo, limit as i32);
        if hi <= lo {
            return None;
        }
        let press = physical(grab).clamp(lo, hi - 1);
        let size = (hi - lo).min(512);
        let begin = (press - size / 2).clamp(lo, hi - size);
        Some((begin as u32, size as u32, begin - press))
    };
    let (x, width, offset_x) = axis(x0, x1, px, offset[0], image.width())?;
    let (y, height, offset_y) = axis(y0, y1, py, offset[1], image.height())?;
    let mut pixels = image::imageops::crop_imm(image, x, y, width, height).to_image();
    for pixel in pixels.pixels_mut() {
        pixel.0[3] = ((u16::from(pixel.0[3]) * 3) / 4) as u8;
    }
    Some(Pixels {
        image: pixels,
        offset: [offset_x, offset_y],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn explicit_preview_preserves_alpha_and_scales_its_hotspot() {
        let mut pixels = image::RgbaImage::new(2, 1);
        pixels.put_pixel(0, 0, image::Rgba([0, 10, 20, 111]));
        pixels.put_pixel(1, 0, image::Rgba([30, 40, 50, 255]));
        let mut png = std::io::Cursor::new(Vec::new());
        pixels.write_to(&mut png, image::ImageFormat::Png).unwrap();
        for (scale, width, height, offset) in [(1., 2, 1, -1), (1.5, 3, 2, -2), (2., 4, 2, -2)] {
            let icon = image_pixels(png.get_ref(), [1, 0], scale).unwrap();
            assert_eq!(icon.offset, [offset, 0]);
            let rgba = icon.image;
            assert_eq!([rgba.width(), rgba.height()], [width, height]);
            assert_eq!(rgba.as_raw().first_chunk::<4>().unwrap(), &[0, 10, 20, 111]);
            assert_eq!(rgba.as_raw().last_chunk::<4>().unwrap(), &[30, 40, 50, 255]);
        }
        assert!(image_pixels(b"invalid", [0, 0], 1.).is_none());
    }
}
