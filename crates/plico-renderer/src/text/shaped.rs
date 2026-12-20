//! Keep the chosen backend and its declaration together through measurement and paint.
use super::{TextContext, clamp, overflow, text_layout_key};
use crate::{Scene, paragraph::ParagraphLayout};
use kurbo::Affine;
use plico_text_core::ParagraphRequest;
use std::sync::Arc;

/// An editable paragraph with a resolved paint backend.
#[derive(Clone)]
pub struct ShapedParagraph {
    layout: ParagraphLayout,
    request: Option<Arc<ParagraphRequest>>,
}

impl TextContext {
    /// A request using this host's current default family and font revision.
    pub fn text_request(&self, text: Arc<str>, size: f32) -> ParagraphRequest {
        static DEFAULT: std::sync::LazyLock<Arc<str>> =
            std::sync::LazyLock::new(|| super::DEFAULT_UI_FONT_FAMILY.into());
        let family = self
            .default_font_family
            .as_ref()
            .unwrap_or_else(|| &DEFAULT);
        let mut request = ParagraphRequest::with_family(text, size, family.clone());
        request.font_revision = self.paragraph_revision;
        request
    }

    /// Shape a control label. A width wraps unless single-line truncation is requested.
    pub fn layout_label(
        &mut self,
        text: Arc<str>,
        size: f32,
        weight: f32,
        color: [u8; 4],
        width: Option<f32>,
        ellipsis: bool,
    ) -> ShapedParagraph {
        let mut request = self.text_request(text, size);
        request.font_weight = weight;
        request.color = color;
        request.width = width.filter(|w| w.is_finite());
        request.wrap = !ellipsis && request.width.is_some();
        request.max_lines = usize::from(ellipsis);
        request.ellipsis = ellipsis;
        self.shape_paragraph(request)
    }

    /// Prefer the host engine for the entire paragraph, including editing geometry.
    /// A rejected request falls back locally, without changing the next paragraph.
    pub fn shape_paragraph(&mut self, request: ParagraphRequest) -> ShapedParagraph {
        match self.native.as_ref() {
            None => self.stats.unavailable += 1,
            Some(_) if request.ellipsis && request.text.contains(['\r', '\n']) => {
                self.stats.multiline += 1
            }
            Some(engine)
                if !engine.supports_editing()
                    || (request.tabular_nums && !engine.supports_tabular_nums())
                    || (!request.runs.is_empty() && !engine.supports_rich_text()) =>
            {
                self.stats.unsupported += 1
            }
            Some(_) => {
                let request = Arc::new(request);
                if let Some(layout) = self.native_paragraph(request.clone()) {
                    return ShapedParagraph {
                        layout: ParagraphLayout::Native(layout),
                        request: Some(request),
                    };
                }
                self.stats.rejected += 1;
                return self.fallback_paragraph(Arc::unwrap_or_clone(request));
            }
        }
        self.fallback_paragraph(request)
    }

    // Frame construction is infallible at the widget level. Preserve the first
    // failure for the window and provide empty geometry until it rejects the frame.
    fn fallback_paragraph(&mut self, request: ParagraphRequest) -> ShapedParagraph {
        if let Some(shape) = self.fallback {
            return shape(self, request);
        }
        self.native_error.get_or_insert_with(|| {
            "paragraph requires portable text fallback, disabled by the host".into()
        });
        ShapedParagraph {
            layout: ParagraphLayout::Parley(Arc::new(parley::Layout::new())),
            request: None,
        }
    }

    /// Reapply paint to an already measured fallback layout without changing engines.
    pub fn repaint_fallback(&mut self, request: ParagraphRequest) -> ShapedParagraph {
        self.stats.explicit += 1;
        self.fallback_paragraph(request)
    }

    /// Shape without sending content to the host, including explicitly revealed passwords.
    pub fn portable_paragraph(&mut self, request: ParagraphRequest) -> ShapedParagraph {
        self.stats.explicit += 1;
        self.shape_portable(request)
    }

    pub(super) fn shape_portable(&mut self, request: ParagraphRequest) -> ShapedParagraph {
        let width = if request.wrap || request.ellipsis {
            request.width
        } else {
            None
        };
        let key = text_layout_key(
            request.text,
            request.font_size,
            request.font_weight,
            request.italic,
            request.letter_spacing,
            request.line_height,
            request.align,
            request.color,
            request.runs,
            Some(&request.family),
            width,
            request.tabular_nums,
            request.wrap && request.break_all,
        );
        let layout = if request.max_lines > 1 || (request.max_lines == 1 && !request.ellipsis) {
            clamp(
                self,
                key,
                request.max_lines.min(u32::MAX as usize) as u32,
                request.ellipsis,
            )
        } else {
            overflow(self, key, request.ellipsis)
        };
        ShapedParagraph {
            layout: ParagraphLayout::Parley(layout),
            request: None,
        }
    }
}

impl ShapedParagraph {
    /// Geometry and hit testing for the backend selected during shaping.
    pub fn layout(&self) -> &ParagraphLayout {
        &self.layout
    }
    /// Retain the geometry when a widget resolves paint colors separately.
    pub fn into_layout(self) -> ParagraphLayout {
        self.layout
    }
    /// Logical advance.
    pub fn width(&self) -> f32 {
        self.layout.size()[0]
    }
    /// Logical block height.
    pub fn height(&self) -> f32 {
        self.layout.size()[1]
    }
    /// Height used to align leading controls with wrapped labels.
    pub fn first_line_height(&self) -> f32 {
        self.layout.geometry().first_line_height
    }
    /// Offset for centering a label without clipping its first line.
    pub fn center_offset(&self, height: f32) -> f64 {
        f64::from((height - self.height()).max(0.)) * 0.5
    }
    /// Whether the first and last baseline coincide.
    pub fn is_single_line(&self) -> bool {
        let [first, last] = self.layout.geometry().baselines;
        first.is_some() && first == last
    }
    /// Logical position of a UTF-8 boundary for digit transitions.
    pub fn caret_x(&self, byte: usize) -> f64 {
        self.layout.caret_rect(byte).map_or(0., |r| f64::from(r[0]))
    }
    /// Draw the measured paragraph, preserving native rasterization through composition.
    pub fn draw(&self, text: &mut TextContext, scene: &mut Scene, transform: Affine) {
        self.draw_with_hinting(text, scene, transform, true)
    }
    /// Apply grid fitting only at rest.
    pub fn draw_with_hinting(
        &self,
        text: &mut TextContext,
        scene: &mut Scene,
        transform: Affine,
        hint: bool,
    ) {
        match &self.layout {
            ParagraphLayout::Native(layout) => {
                let mut request = self.request.clone().expect("native declaration");
                if !hint {
                    Arc::make_mut(&mut request).raster_unhinted = true;
                }
                scene.draw_strikethroughs(&request, layout.as_ref(), transform);
                scene.draw_paragraph(request, transform);
            }
            ParagraphLayout::Parley(layout) => scene.append_cached_scene(
                (*text.glyph_scene_with_hinting(layout, hint)).clone(),
                transform,
            ),
        }
    }
    /// Retain a local scene for repeated, clipped draws in an animation.
    pub fn scene(&self, text: &mut TextContext) -> Arc<Scene> {
        if let ParagraphLayout::Parley(layout) = &self.layout {
            return text.glyph_scene(layout);
        }
        let mut scene = Scene::new();
        self.draw(text, &mut scene, Affine::IDENTITY);
        Arc::new(scene)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_window_rejects_unsupported_layout_without_silently_shaping_it() {
        let mut text = TextContext::for_native_window();
        text.set_paragraph_engine(Box::new(plico_text_core::FixedTextEngine));
        let label = text.layout_label("Native".into(), 14., 400., [0; 4], None, false);
        assert!(matches!(label.layout(), ParagraphLayout::Native(_)));
        assert!(text.take_native_paragraph_error().is_none());

        let multiline = |text: &mut TextContext| {
            text.layout_label("one\ntwo".into(), 14., 400., [0; 4], Some(100.), true)
        };
        let rejected = multiline(&mut text);
        assert_eq!(rejected.width(), 0.);
        assert_eq!(text.text_stats().parley_misses, 0);
        assert!(
            text.take_native_paragraph_error()
                .unwrap()
                .contains("fallback")
        );

        // Explicit portable requests must never be forwarded to the system.
        let private = text.portable_paragraph(text.text_request("private".into(), 14.));
        assert!(matches!(private.layout(), ParagraphLayout::Parley(_)));
        assert_eq!(text.text_stats().native, 1);
        assert!(!text.has_portable_fallback());

        text.enable_portable_fallback();
        assert!(multiline(&mut text).width() > 0.);
        assert!(text.take_native_paragraph_error().is_none());
    }
}
