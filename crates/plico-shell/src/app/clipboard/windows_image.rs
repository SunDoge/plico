//! CF_DIBV5 and PNG for native Windows paste targets, matching arboard's Windows image writer.
use image::ImageEncoder;

pub(super) fn encode(image: crate::ClipboardImage) -> Result<(Vec<u8>, Vec<u8>), String> {
    let crate::ClipboardImage {
        width,
        height,
        rgba,
    } = image;
    let size = width
        .checked_mul(height)
        .and_then(|v| v.checked_mul(4))
        .filter(|&v| v != 0 && v as usize == rgba.len())
        .ok_or("invalid clipboard image dimensions")?;
    let mut png = Vec::new();
    image::codecs::png::PngEncoder::new(&mut png)
        .write_image(&rgba, width, height, image::ExtendedColorType::Rgba8)
        .map_err(|e| e.to_string())?;
    // BITMAPV5HEADER with BI_BITFIELDS and explicit sRGB alpha. Rows run bottom-up.
    let mut dib = vec![0; 124];
    for (offset, value) in [
        (0, 124),
        (4, width),
        (8, height),
        (12, (32 << 16) | 1),
        (16, 3),
        (20, size),
        (40, 0x00ff0000),
        (44, 0x0000ff00),
        (48, 0x000000ff),
        (52, 0xff000000),
        (56, 0x73524742),
        (108, 4),
    ] {
        dib[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
    }
    dib.reserve(rgba.len());
    for row in rgba.chunks_exact(width as usize * 4).rev() {
        for [r, g, b, a] in row.as_chunks::<4>().0 {
            dib.extend_from_slice(&[*b, *g, *r, *a]);
        }
    }
    Ok((png, dib))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn encodes_rgba_as_png_and_bottom_up_bgra_with_alpha() {
        let data = vec![255, 2, 3, 4, 5, 6, 7, 128];
        let (png, dib) = encode(crate::ClipboardImage {
            width: 1,
            height: 2,
            rgba: data.clone(),
        })
        .unwrap();
        assert_eq!(
            image::load_from_memory(&png).unwrap().to_rgba8().into_raw(),
            data
        );
        assert_eq!(dib.len(), 132);
        assert_eq!(&dib[124..], &[7, 6, 5, 128, 3, 2, 255, 4]);
        assert!(
            encode(crate::ClipboardImage {
                width: u32::MAX,
                height: 2,
                rgba: vec![]
            })
            .is_err()
        );
    }
}
