use std::{
    hash::{Hash, Hasher},
    sync::{Arc, OnceLock},
};

/// Bitmap and SVG fitting modes from MyGO ui/element.go.
#[cfg_attr(
    feature = "archive",
    derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize)
)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ImageFit {
    #[default]
    Contain,
    Cover,
    FillBox,
    ScaleDown,
    NaturalSize,
}

/// Place an image in the space available around it. Positions outside 0..=1
/// are allowed; the portion outside the content box is clipped.
#[cfg_attr(
    feature = "archive",
    derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize)
)]
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct ImagePlacement {
    pub fit: ImageFit,
    /// Longest decoded bitmap side to retain, or zero for the original size.
    pub max_side: u32,
    pub position: [f32; 2],
    pub grayscale: bool,
    /// Sample SVG alpha in the inherited foreground color at the font size.
    pub icon_mask: bool,
    /// Clockwise artwork rotation in sixteenths of a degree.
    pub rotation_ticks: u16,
    /// Animate a change of picture in the retained renderer.
    #[serde(default)]
    pub animate_replacement: bool,
}
impl Default for ImagePlacement {
    fn default() -> Self {
        Self {
            fit: ImageFit::Contain,
            max_side: 0,
            position: [0.5; 2],
            grayscale: false,
            icon_mask: false,
            rotation_ticks: 0,
            animate_replacement: false,
        }
    }
}
impl ImagePlacement {
    /// Place the source inside the content box before clipping or pixel snapping.
    pub fn destination(self, bounds: kurbo::Rect, source: [f32; 2]) -> Option<kurbo::Rect> {
        let [width, height] = source.map(f64::from);
        let size = [width, height, bounds.width(), bounds.height()];
        if size
            .into_iter()
            .any(|dimension| !dimension.is_finite() || dimension <= 0.)
        {
            return None;
        }
        let sx = bounds.width() / width;
        let sy = bounds.height() / height;
        let [sx, sy] = match self.fit {
            ImageFit::FillBox => [sx, sy],
            ImageFit::Contain => [sx.min(sy); 2],
            ImageFit::Cover => [sx.max(sy); 2],
            ImageFit::ScaleDown => [sx.min(sy).min(1.); 2],
            ImageFit::NaturalSize => [1.; 2],
        };
        let (width, height) = (width * sx, height * sy);
        let [px, py] = self.position.map(f64::from);
        let left = bounds.x0 + (bounds.width() - width) * px;
        let top = bounds.y0 + (bounds.height() - height) * py;
        let placed = kurbo::Rect::new(left, top, left + width, top + height);
        placed.is_finite().then_some(placed)
    }

    pub(crate) fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

/// An explicitly embedded SVG. No asset directory scan or global registry is required.
#[derive(Clone, Copy, Debug)]
pub struct SvgAsset {
    source: &'static str,
}
impl SvgAsset {
    pub const fn new(source: &'static str) -> Self {
        Self { source }
    }
    pub const fn source(self) -> &'static str {
        self.source
    }
}
/// Embed one SVG relative to the calling source file, using Rust's include_str!.
#[macro_export]
macro_rules! svg_asset {
    ($path:literal) => {
        $crate::SvgAsset::new(include_str!($path))
    };
}

/// A raster image embedded in the binary: PNG, JPEG, GIF, BMP, ICO or WebP, decoded by
/// the backend and cached by content. The declaration carries the asset's
/// bytes hex-encoded in the node's text channel — every byte maps to two
/// ASCII characters, so the encoding is lossless, UTF-8-safe and comparable
/// for change detection, at 2× the encoded size. Static icons and thumbnails
/// dominate; decoded pixels can be shown directly using [`crate::Bitmap`].
#[derive(Debug, Clone)]
pub struct ImageAsset {
    data: ImageData,
    /// Encoded on first declaration; initialized clones share the result.
    encoded: OnceLock<Arc<str>>,
}
#[derive(Debug, Clone)]
enum ImageData {
    Static(&'static [u8]),
    Shared(Arc<[u8]>),
}
// Cache initialization must never change content identity or a HashMap key.
impl PartialEq for ImageAsset {
    fn eq(&self, other: &Self) -> bool {
        self.data() == other.data()
    }
}
impl Eq for ImageAsset {}
impl Hash for ImageAsset {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.data().hash(state);
    }
}
impl ImageAsset {
    /// Wrap embedded image bytes.
    pub const fn new(data: &'static [u8]) -> Self {
        Self {
            data: ImageData::Static(data),
            encoded: OnceLock::new(),
        }
    }
    /// Wrap runtime-loaded image bytes — a downloaded avatar, a generated
    /// thumbnail, anything not known at compile time. The bytes are copied
    /// once into the asset; declaring the same asset repeatedly does not
    /// re-copy, and swapping in a new asset re-declares and re-decodes.
    pub fn from_bytes(bytes: &[u8]) -> Self {
        Self {
            data: ImageData::Shared(Arc::from(bytes)),
            encoded: OnceLock::new(),
        }
    }
    /// The encoded image bytes.
    pub fn data(&self) -> &[u8] {
        match &self.data {
            ImageData::Static(data) => data,
            ImageData::Shared(data) => data,
        }
    }
    /// The hex encoding used as the node's change-detection text.
    /// Encoding is cached; this compatibility method copies the cached string.
    pub fn encoded(&self) -> String {
        self.encoded_str().to_owned()
    }
    /// Borrow the lazily cached, lossless encoding without allocating.
    pub fn encoded_str(&self) -> &str {
        self.encoded.get_or_init(|| {
            const HEX: &[u8; 16] = b"0123456789abcdef";
            let data = self.data();
            let mut out = String::with_capacity(data.len() * 2);
            for &byte in data {
                out.push(HEX[(byte >> 4) as usize] as char);
                out.push(HEX[(byte & 0xf) as usize] as char);
            }
            Arc::from(out)
        })
    }
    /// Recover the bytes from the node's text channel.
    pub fn decode(text: &str) -> Option<Vec<u8>> {
        let bytes = text.as_bytes();
        if !bytes.len().is_multiple_of(2) {
            return None;
        }
        let mut out = Vec::with_capacity(bytes.len() / 2);
        for pair in bytes.chunks(2) {
            let hi = (pair[0] as char).to_digit(16)?;
            let lo = (pair[1] as char).to_digit(16)?;
            out.push((hi * 16 + lo) as u8);
        }
        Some(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::hash_map::DefaultHasher;

    #[test]
    fn cached_image_encoding_preserves_identity_and_shares_initialized_clones() {
        let asset = ImageAsset::from_bytes(&[0, 127, 128, 255]);
        let digest = |asset: &ImageAsset| {
            let mut hasher = DefaultHasher::new();
            asset.hash(&mut hasher);
            hasher.finish()
        };
        let hash = digest(&asset);
        assert_eq!(asset.encoded_str(), "007f80ff");
        assert_eq!(
            hash,
            digest(&asset),
            "warming the cache must not change its hash"
        );
        assert_eq!(asset, ImageAsset::new(&[0, 127, 128, 255]));
        let clone = asset.clone();
        assert!(std::ptr::eq(asset.encoded_str(), clone.encoded_str()));
        assert!(std::ptr::eq(asset.data(), clone.data()));
        assert_eq!(
            ImageAsset::decode(asset.encoded_str()).unwrap(),
            asset.data()
        );
    }
}
