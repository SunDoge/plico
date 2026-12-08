//! Parsed, reusable SVG scene fragments.
//! The renderer retains the normalized document and backends rasterize it.

#![warn(missing_docs)]

mod cache;
mod network;
pub use cache::SvgCache;
pub use network::NetworkSvgError;

use std::fmt;
use std::sync::Arc;

use crate::SvgDocument;
pub use usvg;

/// A static SVG that has already been normalized by `usvg` and encoded into a
/// backend-neutral scene. Keeping this in the retained paint state avoids XML parsing on
/// every frame.
#[derive(Clone)]
pub struct SvgImage {
    pub(crate) placement: plico::ImagePlacement,
    pub(crate) blend: Option<std::sync::Arc<crate::style::PictureBlend>>,
    document: SvgDocument,
    size: [f32; 2],
}

impl SvgImage {
    fn from_tree(tree: usvg::Tree) -> Self {
        let size = tree.size();
        Self {
            placement: Default::default(),
            blend: None,
            document: SvgDocument(Arc::new(tree)),
            size: [size.width(), size.height()],
        }
    }
    /// Parse SVG XML and retain its normalized tree for backend-specific rendering.
    pub fn parse(source: &str) -> Result<Self, usvg::Error> {
        let tree = usvg::Tree::from_str(source, &usvg::Options::default())?;
        Ok(Self::from_tree(tree))
    }

    /// Resolve currentColor using a caller color, preserving explicit fill/stroke colors.
    pub fn parse_with_current_color(source: &str, color: u32) -> Result<Self, usvg::Error> {
        let options = usvg::Options {
            style_sheet: Some(format!("svg {{ color: #{:06x}; }}", color & 0xffffff)),
            ..Default::default()
        };
        let tree = usvg::Tree::from_str(source, &options)?;
        Ok(Self::from_tree(tree))
    }

    /// Borrow the retained content-local backend-neutral scene.
    pub fn document(&self) -> &SvgDocument {
        &self.document
    }

    /// Intrinsic SVG `[width, height]` in logical pixels.
    pub fn size(&self) -> [f32; 2] {
        self.size
    }
}

impl fmt::Debug for SvgImage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SvgImage")
            .field("size", &self.size)
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_lucide_style_svg() {
        let image = SvgImage::parse(
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="#2563eb" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M17 3a2 2 0 0 1 2 2v15"/></svg>"##,
        )
        .unwrap();
        assert_eq!(image.size(), [24.0, 24.0]);
    }

    #[test]
    fn rejects_invalid_svg() {
        assert!(SvgImage::parse("<svg>").is_err());
    }
}
