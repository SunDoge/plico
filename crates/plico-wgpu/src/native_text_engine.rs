use plico_renderer::{
    paragraph::{NativeParagraph, ParagraphEngine, ParagraphError, ParagraphRequest},
    text::{FontAsset, TextContext},
};
use std::{cell::RefCell, rc::Rc, sync::Arc};

pub(crate) trait NativeTextCache {
    const ENGINE_NAME: &'static str;

    fn layout_for_engine(
        &mut self,
        request: Arc<ParagraphRequest>,
        scale: f64,
    ) -> Result<Rc<dyn NativeParagraph>, ParagraphError>;
    fn register_font(&mut self, asset: &FontAsset);
    fn clear(&mut self);
}

pub(crate) struct Engine<C> {
    pub(crate) cache: Rc<RefCell<C>>,
    pub(crate) scale: f64,
}

impl<C: NativeTextCache> ParagraphEngine for Engine<C> {
    fn set_device_scale(&mut self, scale: f64) -> bool {
        if self.scale == scale || !valid_device_scale(scale) {
            return false;
        }
        self.scale = scale;
        true
    }

    fn supports_editing(&self) -> bool {
        true
    }

    fn name(&self) -> &'static str {
        C::ENGINE_NAME
    }

    fn layout(
        &mut self,
        request: Arc<ParagraphRequest>,
    ) -> Result<Rc<dyn NativeParagraph>, ParagraphError> {
        self.cache
            .borrow_mut()
            .layout_for_engine(request, self.scale)
    }

    fn register_font(&mut self, asset: &FontAsset) {
        self.cache.borrow_mut().register_font(asset);
    }

    fn clear(&mut self) {
        self.cache.borrow_mut().clear();
    }
}

pub(crate) fn valid_device_scale(scale: f64) -> bool {
    scale.is_finite() && scale > 0. && scale <= 8.
}

pub(crate) fn rejected(message: impl Into<String>) -> ParagraphError {
    ParagraphError {
        message: message.into(),
    }
}

fn get_cache<C>(
    slot: &mut Option<Rc<RefCell<C>>>,
    create: impl FnOnce() -> Result<C, ParagraphError>,
) -> crate::Result<&Rc<RefCell<C>>> {
    if slot.is_none() {
        let value = create().map_err(|source| crate::Error::Paragraph { source })?;
        return Ok(slot.insert(Rc::new(RefCell::new(value))));
    }
    Ok(slot.as_ref().unwrap())
}

#[cfg(target_os = "macos")]
use crate::macos_paragraph::Cache;
#[cfg(target_os = "linux")]
use crate::paragraph::Cache;
#[cfg(target_os = "windows")]
use crate::windows_paragraph::Cache;

impl crate::Renderer {
    pub(crate) fn native_text_cache(&mut self) -> crate::Result<&Rc<RefCell<Cache>>> {
        #[cfg(target_os = "linux")]
        return get_cache(&mut self.paragraphs, Cache::new);
        #[cfg(target_os = "macos")]
        return get_cache(&mut self.macos_paragraphs, || Ok(Cache::new()));
        #[cfg(target_os = "windows")]
        return get_cache(&mut self.windows_paragraphs, Cache::new);
    }

    /// Install the system text provider before layout and after DPI changes.
    /// Layout errors are available through `TextContext::take_native_paragraph_error`.
    pub fn configure_text(&mut self, text: &mut TextContext, scale: f64) -> crate::Result<()> {
        if !valid_device_scale(scale) {
            let reason = if cfg!(target_os = "macos") {
                "invalid CoreText device scale"
            } else {
                "invalid system text device scale"
            };
            return Err(crate::Error::InvalidInput {
                reason: reason.into(),
            });
        }
        #[cfg(target_os = "linux")]
        self.invalidate_native_text_scene();
        let cache = self.native_text_cache()?.clone();
        #[cfg(target_os = "windows")]
        self.invalidate_native_text_scene();
        text.set_paragraph_engine(Box::new(Engine { cache, scale }));
        self.install_positioned_ink_measurer(text);
        #[cfg(target_os = "macos")]
        self.invalidate_native_text_scene();
        Ok(())
    }

    pub(crate) fn invalidate_native_text_scene(&mut self) {
        self.prepared_cache.clear();
        self.invalidate_scene_damage();
    }
}
