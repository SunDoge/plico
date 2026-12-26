//! A tree owns the warm working set. Mounted pictures and scenes keep their
//! own references, so eviction never invalidates an in-flight image.
use super::SvgImage;
use peniko::ImageData;
use plico::ImageAsset;
use plico_cache::ByteLru;
use plico_renderer::image::{DecodeLimits, RasterImage};

const LIMIT: usize = 32 * 1024 * 1024;
type Key = (usize, usize, u32);
type Entries = ByteLru<Key, (ImageAsset, ImageData)>;

#[derive(Default)]
pub(crate) struct DecodeCache {
    raster: Option<Box<Entries>>,
    svg: Option<Box<NetworkEntries>>,
}
type NetworkEntries = ByteLru<(usize, usize), (ImageAsset, SvgImage)>;

impl DecodeCache {
    // Never share the trusted widget SVG parser with remote sources.
    pub(super) fn network_svg(&mut self, asset: &ImageAsset) -> Option<SvgImage> {
        let bytes = asset.data();
        let key = (bytes.as_ptr() as usize, bytes.len());
        if let Some((_, svg)) = self.svg.as_mut().and_then(|cache| cache.get(&key)) {
            return Some(svg.clone());
        }
        let svg = SvgImage::parse_network(bytes).ok()?;
        self.svg
            .get_or_insert_with(|| Box::new(ByteLru::sparse(32)))
            .put(
                key,
                (asset.clone(), svg.clone()),
                bytes.len(),
                4 * 1024 * 1024,
            );
        Some(svg)
    }

    pub(super) fn decode(&mut self, asset: &ImageAsset, max_side: u32) -> Option<ImageData> {
        let bytes = asset.data();
        // Each entry owns a clone of the immutable source. Its allocation
        // cannot be reused while this address is a key in the cache.
        let key = (bytes.as_ptr() as usize, bytes.len(), max_side);
        if let Some((_, data)) = self.raster.as_mut().and_then(|entries| entries.get(&key)) {
            return Some(data.clone());
        }
        let raster =
            RasterImage::decode_scaled_with_limits(bytes, DecodeLimits::default(), max_side)
                .ok()?;
        let data = raster.brush().image.clone();
        let weight = bytes.len().saturating_add(raster.rgba().len());
        if weight <= LIMIT {
            self.raster
                .get_or_insert_with(|| Box::new(ByteLru::sparse(256)))
                .put(key, (asset.clone(), data.clone()), weight, LIMIT);
        }
        Some(data)
    }
}

impl crate::Tree {
    /// Release cached image decodes and parsed SVGs without disrupting mounted widgets.
    pub fn trim_image_cache(&mut self) {
        self.inner.image_cache = DecodeCache::default();
        self.inner.svg_cache = Default::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{TreeTester, prelude::*};

    static SOURCE: ImageAsset = ImageAsset::new(include_bytes!(
        "../../../../../apps/framebank/assets/shore.jpg"
    ));

    struct Picture(bool);
    impl TreeView for Picture {
        #[component]
        fn show(&mut self, ui: &mut Ui) {
            if self.0 {
                image(&SOURCE).size(24., 24.).show(ui);
            }
        }
    }

    #[test]
    fn remount_reuses_pixels_until_trim_or_size_change() {
        let mut tester = TreeTester::new(Picture(true));
        let cache = &mut tester.source.tree.inner.image_cache;
        assert_eq!(cache.raster.as_ref().unwrap().stats().0, 1);
        let original = cache.decode(&SOURCE, 0).unwrap();
        let thumbnail = cache.decode(&SOURCE, 16).unwrap();
        assert_ne!(original.data.id(), thumbnail.data.id());
        assert!(thumbnail.width.max(thumbnail.height) <= 16);
        tester.source.update(|p| p.0 = false);
        tester.frame();
        tester.source.update(|p| p.0 = true);
        tester.frame();
        let cache = &mut tester.source.tree.inner.image_cache;
        assert_eq!(
            cache.decode(&SOURCE, 0).unwrap().data.id(),
            original.data.id()
        );
        tester.source.tree.trim_image_cache();
        let cache = &mut tester.source.tree.inner.image_cache;
        assert!(cache.raster.is_none());
        assert_ne!(
            cache.decode(&SOURCE, 0).unwrap().data.id(),
            original.data.id()
        );
    }
}
