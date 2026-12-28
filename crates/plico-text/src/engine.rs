use crate::{FontAsset, NativeParagraph, ParagraphEngine, ParagraphError, ParagraphRequest};
use std::{cell::RefCell, rc::Rc, sync::Arc};

#[cfg(target_os = "linux")]
use crate::linux_paragraph::{Cache, Paragraph};
#[cfg(target_os = "macos")]
use crate::macos_paragraph::{Cache, Paragraph};
#[cfg(target_os = "windows")]
use crate::windows_paragraph::{Cache, Paragraph};

/// CPU payload retained by a native paragraph cache, excluding native objects,
/// external references, family-name caches and GPU images. Backend-specific
/// counters are zero when the corresponding operation is handled elsewhere.
#[derive(Clone, Copy, Debug, Default)]
pub struct ParagraphCacheStats {
    /// Native layouts owned by the cache.
    pub layouts: usize,
    /// Accounted Rust glyph, source and request storage for cached layouts.
    pub layout_bytes: usize,
    /// Registered application fonts, counted per alias.
    pub fonts: usize,
    /// Registered font bytes per alias. On Windows this measures the copy
    /// made by DirectWrite, excluding the shared source FontAsset.
    pub font_bytes: usize,
    /// Successful full-request cache hits.
    pub hits: u64,
    /// Requests requiring native shaping, including rejected requests.
    pub misses: u64,
    /// Entries evicted by count, bytes or replacement (explicit trim excluded).
    pub evictions: u64,
    /// Retained native line images or coverage/image pairs.
    pub rasters: usize,
    /// Retained coverage, RGBA and associated layout payload.
    pub raster_bytes: usize,
    /// Native bitmap or coverage generation calls since provider creation.
    pub rasterizations: u64,
    /// Successful CPU correction and tint calls on DirectWrite.
    pub colorizations: u64,
    /// Width-only measurements shared across CoreText wrapping constraints.
    pub intrinsic_entries: usize,
    /// Retained width-measurement source bytes.
    pub intrinsic_bytes: usize,
    /// Native CoreText intrinsic measurements since provider creation.
    pub intrinsic_measurements: u64,
}

/// One cache per native text context. Only base tint is independent of coverage.
/// Keep range colors in the key to preserve itemization and ligature boundaries.
pub(crate) struct Layouts {
    pub(crate) entries: plico_cache::ByteLru<(u64, u64), Rc<Paragraph>>,
    pub(crate) byte_limit: usize,
    fonts: Vec<FontAsset>,
    font_bytes: usize,
    pub(crate) last_hit: bool,
    pub(crate) hits: u64,
    pub(crate) misses: u64,
    pub(crate) evictions: u64,
}

impl Default for Layouts {
    fn default() -> Self {
        Self {
            entries: plico_cache::ByteLru::new(512),
            byte_limit: 64 * 1024 * 1024,
            fonts: Vec::new(),
            font_bytes: 0,
            last_hit: false,
            hits: 0,
            misses: 0,
            evictions: 0,
        }
    }
}

impl Cache {
    /// Each backend supplies its layout density (CoreText always shapes at 1x).
    /// The fingerprint selects a candidate, full equality handles collisions.
    pub(crate) fn cached_layout(
        &mut self,
        request: Arc<ParagraphRequest>,
        scale: f64,
    ) -> Result<Rc<Paragraph>, ParagraphError> {
        self.layouts.last_hit = false;
        let mut geometry = (*request).clone();
        geometry.color = [0; 4];
        let key = (geometry.fingerprint(), scale.to_bits());
        if let Some(p) = self.layouts.entries.get(&key)
            && *p.request == geometry
        {
            self.layouts.hits += 1;
            self.layouts.last_hit = true;
            return Ok(p.clone());
        }
        self.layouts.misses += 1;
        let (p, bytes) = self.shape(geometry, scale)?;
        let p = Rc::new(p);
        let layouts = &mut self.layouts;
        layouts.evictions += layouts
            .entries
            .put(key, p.clone(), bytes, layouts.byte_limit);
        Ok(p)
    }
}

/// Native paragraph service. Clones share registered fonts and bounded caches
/// on one thread, with independent logical-to-physical scale factors.
#[derive(Clone)]
pub struct TextSystem {
    pub(crate) cache: Rc<RefCell<Cache>>,
    pub(crate) scale: f64,
}

impl TextSystem {
    /// Native library selected for this desktop target.
    pub const BACKEND: &'static str = Cache::ENGINE_NAME;

    /// Open a private system text context at 1x. No display or GPU is needed.
    pub fn new() -> Result<Self, ParagraphError> {
        #[cfg(target_os = "macos")]
        let cache = Cache::new();
        #[cfg(not(target_os = "macos"))]
        let cache = Cache::new()?;
        Ok(Self {
            cache: Rc::new(RefCell::new(cache)),
            scale: 1.,
        })
    }

    /// Shape one request, sharing retained geometry with the painter.
    pub fn layout(
        &mut self,
        request: impl Into<Arc<ParagraphRequest>>,
    ) -> Result<Rc<dyn NativeParagraph>, ParagraphError> {
        let mut cache = self.cache.borrow_mut();
        // CoreText shapes in logical units and applies device scale at rasterization.
        #[cfg(target_os = "macos")]
        let paragraph = cache.layout(request.into())?;
        #[cfg(not(target_os = "macos"))]
        let paragraph = cache.layout(request.into(), self.scale)?;
        Ok(paragraph)
    }

    /// Update device density. Returns whether the scale changed.
    pub fn set_device_scale(&mut self, scale: f64) -> bool {
        if self.scale == scale || !crate::valid_device_scale(scale) {
            return false;
        }
        self.scale = scale;
        true
    }

    /// Register a font with every handle sharing this cache.
    pub fn register_font(&mut self, asset: &FontAsset) -> Result<(), ParagraphError> {
        let mut cache = self.cache.borrow_mut();
        if cache.layouts.fonts.iter().any(|font| {
            font.family() == asset.family()
                && (font.blob().id() == asset.blob().id() || font.bytes() == asset.bytes())
        }) {
            return Ok(());
        }
        #[cfg(target_os = "macos")]
        let installed = cache.fonts.register(asset.bytes(), asset.family());
        #[cfg(not(target_os = "macos"))]
        let installed = cache.context.register_font(asset.bytes(), asset.family());
        installed.map_err(|error| rejected(error.to_string()))?;
        cache.layouts.font_bytes += asset.bytes().len();
        cache.layouts.fonts.push(asset.clone());
        cache.clear();
        Ok(())
    }

    /// Inspect the shared cache without scanning registered fonts or entries.
    pub fn cache_stats(&self) -> ParagraphCacheStats {
        let cache = self.cache.borrow();
        let data = &cache.layouts;
        let (layouts, layout_bytes) = data.entries.stats();
        ParagraphCacheStats {
            layouts,
            layout_bytes,
            fonts: data.fonts.len(),
            font_bytes: data.font_bytes,
            hits: data.hits,
            misses: data.misses,
            evictions: data.evictions,
            ..cache.backend_stats()
        }
    }

    /// Discard derived layouts and pixels, keeping fonts and live paragraphs.
    pub fn clear(&mut self) {
        self.cache.borrow_mut().clear();
    }
}

impl ParagraphEngine for TextSystem {
    fn set_device_scale(&mut self, scale: f64) -> bool {
        self.set_device_scale(scale)
    }

    fn last_layout_cache_hit(&self) -> Option<bool> {
        Some(self.cache.borrow().layouts.last_hit)
    }

    fn supports_tabular_nums(&self) -> bool {
        true
    }

    fn supports_rich_text(&self) -> bool {
        true
    }

    fn supports_editing(&self) -> bool {
        true
    }

    fn name(&self) -> &'static str {
        Self::BACKEND
    }

    fn layout(
        &mut self,
        request: Arc<ParagraphRequest>,
    ) -> Result<Rc<dyn NativeParagraph>, ParagraphError> {
        self.layout(request)
    }

    fn register_font(&mut self, asset: &FontAsset) {
        if let Err(error) = self.register_font(asset) {
            tracing::warn!(%error,"native text rejected application font");
        }
    }

    fn clear(&mut self) {
        self.clear();
    }
}

/// Native paragraph and span limits. A positive lower bound and a finite
/// upper bound also exclude NaN and infinities.
pub(crate) fn valid_font_size(size: f64) -> bool {
    size > 0. && size <= 4096.
}

pub(crate) fn valid_family(family: &str) -> bool {
    family.len() <= 4096 && !family.contains('\0')
}

/// Construct a paragraph error without copying the source text.
pub(crate) fn rejected(message: impl Into<String>) -> ParagraphError {
    ParagraphError {
        message: message.into(),
    }
}

/// Convert an antialiased native glyph pixel at the bitmap export boundary.
/// Native premultiplied surfaces have transparent black at zero alpha.
#[cfg(any(target_os = "linux", feature = "vertical-text"))]
#[inline]
pub(crate) fn straight_rgba([r, g, b, a]: [u8; 4]) -> [u8; 4] {
    if a == 0 {
        return [0; 4];
    }
    if a == 255 {
        return [r, g, b, a];
    }
    let alpha = u32::from(a);
    let straight = |c| ((u32::from(c) * 255 + alpha / 2) / alpha).min(255) as u8;
    [straight(r), straight(g), straight(b), a]
}
