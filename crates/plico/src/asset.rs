use std::{
    hash::{Hash, Hasher},
    sync::Arc,
};

/// Bitmap and SVG fitting modes from MyGO ui/element.go.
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

/// Encoded raster bytes, either embedded in the binary or shared between clones.
/// Keep the asset across declarations so image widgets can reuse decoded pixels.
/// Use [`crate::Bitmap`] for pixels that have already been decoded.
#[derive(Debug, Clone)]
pub struct ImageAsset {
    data: ImageData,
}
#[derive(Debug, Clone)]
enum ImageData {
    Static(&'static [u8]),
    Shared(Arc<[u8]>),
}
// Static and runtime assets with identical bytes must be interchangeable keys.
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
        }
    }
    /// Wrap runtime-loaded image bytes — a downloaded avatar, a generated
    /// thumbnail, anything not known at compile time. The bytes are copied
    /// once into the asset; declaring the same asset repeatedly does not
    /// re-copy, and swapping in a new asset re-declares and re-decodes.
    pub fn from_bytes(bytes: &[u8]) -> Self {
        Self {
            data: ImageData::Shared(Arc::from(bytes)),
        }
    }
    /// The encoded image bytes.
    pub fn data(&self) -> &[u8] {
        match &self.data {
            ImageData::Static(data) => data,
            ImageData::Shared(data) => data,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::hash_map::DefaultHasher;

    #[test]
    fn image_assets_share_bytes_and_compare_by_content_across_storage_kinds() {
        static BYTES: &[u8] = &[0, 127, 128, 255];
        let embedded = ImageAsset::new(BYTES);
        let asset = ImageAsset::from_bytes(BYTES);
        let digest = |asset: &ImageAsset| {
            let mut hasher = DefaultHasher::new();
            asset.hash(&mut hasher);
            hasher.finish()
        };
        assert!(std::ptr::eq(embedded.data(), BYTES));
        assert_eq!(asset.data(), BYTES);
        assert_eq!(asset, embedded);
        assert_eq!(digest(&asset), digest(&embedded));
        assert_ne!(asset, ImageAsset::new(&[0, 127, 128, 254]));
        let clone = asset.clone();
        assert!(std::ptr::eq(asset.data(), clone.data()));
        drop(asset);
        assert_eq!(clone.data(), BYTES);
    }
}
