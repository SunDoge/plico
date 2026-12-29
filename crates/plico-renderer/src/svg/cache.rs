use std::{num::NonZeroUsize, sync::Arc};

use lru::LruCache;

use super::SvgImage;

type Parsed = Result<SvgImage, Arc<str>>;
type Variants = LruCache<Option<u32>, Parsed>;

/// Bounded per-view cache of parsed SVG documents and failed parses.
#[derive(Default)]
pub struct SvgCache(Option<LruCache<Arc<str>, Variants>>);

impl SvgCache {
    /// Return the cached parse result for a source and its resolved `currentColor`.
    /// Supply no color for artwork with fixed fill and stroke colors.
    pub fn parse(&mut self, source: &str, color: Option<u32>) -> Parsed {
        let sources = self
            .0
            .get_or_insert_with(|| LruCache::new(NonZeroUsize::new(256).unwrap()));
        let variants = if let Some(variants) = sources.get_mut(source) {
            variants
        } else {
            sources.get_or_insert_mut(Arc::from(source), || {
                LruCache::new(NonZeroUsize::new(8).unwrap())
            })
        };
        variants
            .get_or_insert(color, || {
                color
                    .map_or_else(
                        || SvgImage::parse(source),
                        |color| SvgImage::parse_with_current_color(source, color),
                    )
                    .map_err(|error| Arc::from(error.to_string()))
            })
            .clone()
    }
}
