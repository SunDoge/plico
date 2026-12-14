use crate::{FontAsset, NativeParagraph, ParagraphEngine, ParagraphError, ParagraphRequest};
use std::{cell::RefCell, rc::Rc, sync::Arc};

/// Backend storage shared between paragraph measurement and rasterization.
pub(crate) trait NativeTextCache {
    /// Diagnostic backend name.
    const ENGINE_NAME: &'static str;

    /// Resolve a paragraph at the requested physical density.
    fn layout_for_engine(
        &mut self,
        request: Arc<ParagraphRequest>,
        scale: f64,
    ) -> Result<Rc<dyn NativeParagraph>, ParagraphError>;
    /// Register a shared font.
    fn register_font(&mut self, asset: &FontAsset) -> Result<(), ParagraphError>;
    /// Drop cached layouts.
    fn clear(&mut self);
}

#[cfg(target_os = "linux")]
use crate::linux_paragraph::Cache;
#[cfg(target_os = "macos")]
use crate::macos_paragraph::Cache;
#[cfg(target_os = "windows")]
use crate::windows_paragraph::Cache;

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
        self.cache
            .borrow_mut()
            .layout_for_engine(request.into(), self.scale)
    }

    /// Update device density. Returns whether the scale changed.
    pub fn set_device_scale(&mut self, scale: f64) -> bool {
        if self.scale == scale || !valid_device_scale(scale) {
            return false;
        }
        self.scale = scale;
        true
    }

    /// Register a font with every handle sharing this cache.
    pub fn register_font(&mut self, asset: &FontAsset) -> Result<(), ParagraphError> {
        self.cache.borrow_mut().register_font(asset)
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
        Some(self.cache.borrow().last_layout_hit)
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

/// Check the supported device scale range.
pub fn valid_device_scale(scale: f64) -> bool {
    scale.is_finite() && scale > 0. && scale <= 8.
}

/// Construct a paragraph error without copying the source text.
pub(crate) fn rejected(message: impl Into<String>) -> ParagraphError {
    ParagraphError {
        message: message.into(),
    }
}
