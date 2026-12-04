use plico_renderer::{
    paragraph::{NativeParagraph, ParagraphEngine, ParagraphError, ParagraphRequest},
    text::FontAsset,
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

impl crate::Renderer {
    pub(crate) fn invalidate_native_text_scene(&mut self) {
        self.prepared_cache.clear();
        self.invalidate_scene_damage();
    }
}
