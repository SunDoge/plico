//! Owned text builder backed by the host paragraph engine or Parley.

use std::borrow::Cow;
use std::hash::Hash;
use std::ops::Range;
use std::sync::Arc;

use kurbo::{Affine, Rect};
use peniko::Fill;
use plico::{InlineLink, InlineLinkActivation};
use plico_renderer::{
    PointerButton, PointerPhase, Scene, UiEvent,
    paragraph::ParagraphLayout,
    style::TextAlign,
    text::{TextRun, brush_for_color, runs_for_spans},
};
use plico_text::ParagraphRequest;

use crate::{
    key::Key,
    style::{Color, resolve_color},
    ui::Ui,
    widget::{
        BoxConstraints, DirtyFlags, EventCx, EventResult, LayoutCx, PaintCx, Size, Widget,
        WidgetSpec,
    },
};

mod inline_target;

/// A paint-only background behind a byte range in a shaped paragraph.
#[derive(Clone, Debug, PartialEq)]
pub struct TextHighlight {
    pub range: Range<usize>,
    pub color: Color,
    pub radius: f32,
}

/// Retained text widget caching its string and style.
pub struct TextWidget {
    pub content: String,
    pub font_size: f32,
    line_height: Option<f32>,
    font_family: Option<Arc<str>>,
    pub weight: u16,
    tabular_nums: bool,
    break_all: bool,
    pub color: Color,
    pub grow: f32,
    pub opacity: f32,
    cached_arc: Arc<str>,
    semantic_hidden: bool,
    pub(crate) selectable: bool,
    status: bool,
    current_page: bool,
    heading: Option<u8>,
    ellipsis: bool,
    wrap: bool,
    text_align: TextAlign,
    spans: Box<[plico::TextSpan]>,
    highlights: Box<[TextHighlight]>,
    links: Option<Box<TextLinks>>,
    paragraph: Option<MeasuredParagraph>,
    geometry_generation: Option<usize>,
    probes: TextProbes,
}

// A probe may supply the first layout, but only placement publishes selection
// geometry and baselines. The portable layout also owns the original brushes.
struct MeasuredParagraph {
    width: Option<f32>,
    layout: ParagraphLayout,
    plain_brush: Option<[u8; 4]>,
    placed: bool,
}

// Width determines line breaks. Height and minimum constraints only clamp
// the result. Keep intrinsic widths separate from the last finite probe so
// alternating flex min/max-content passes cannot evict one another.
#[derive(Default)]
struct TextProbes {
    min: Option<plico_text::ParagraphGeometry>,
    max: Option<plico_text::ParagraphGeometry>,
    finite: Option<(f32, plico_text::ParagraphGeometry)>,
}

struct TextLinks {
    links: Box<[InlineLink]>,
    tips: Box<[LinkTip]>,
    regions: Vec<(usize, Rect)>,
    pressed: Option<usize>,
    activated: Option<usize>,
}

struct LinkTip {
    message: Option<Arc<str>>,
    preview: Option<(Key, Arc<str>)>,
}

impl TextLinks {
    fn new(links: &[InlineLink]) -> Option<Box<Self>> {
        (!links.is_empty()).then(|| {
            Box::new(Self {
                links: links.into(),
                tips: links
                    .iter()
                    .map(|link| LinkTip {
                        message: link.tooltip().map(Arc::from),
                        preview: link
                            .has_component_preview()
                            .then(|| (inline_target::key(link), Arc::from(link.url()))),
                    })
                    .collect(),
                regions: Vec::new(),
                pressed: None,
                activated: None,
            })
        })
    }

    fn at(&self, point: kurbo::Point) -> Option<usize> {
        self.regions.iter().find_map(|&(index, rect)| {
            (self.links[index].can_activate() && rect.contains(point)).then_some(index)
        })
    }

    fn layout(&mut self, layout: &ParagraphLayout, text: &str) {
        self.regions.clear();
        for (index, link) in self.links.iter().enumerate() {
            let range = link.range();
            if inline_target::valid(text, link) {
                self.regions
                    .extend(
                        layout
                            .selection_rects(range)
                            .into_iter()
                            .map(|[x0, y0, x1, y1]| {
                                (index, Rect::new(x0.into(), y0.into(), x1.into(), y1.into()))
                            }),
                    );
            }
        }
    }
}

impl TextWidget {
    pub(crate) fn inline_link_at(&self, local: kurbo::Point) -> Option<(usize, Key)> {
        let links = self.links.as_ref()?;
        let index = links.at(local)?;
        Some((index, inline_target::key(&links.links[index])))
    }

    pub(crate) fn inline_menu_at(&self, local: kurbo::Point) -> Option<usize> {
        let links = self.links.as_ref()?;
        links
            .regions
            .iter()
            .find_map(|&(index, rect)| rect.contains(local).then_some(index))
    }

    pub(crate) fn inline_link(&self, index: usize) -> Option<(&InlineLink, Key)> {
        let link = self.links.as_ref()?.links.get(index)?;
        Some((link, inline_target::key(link)))
    }

    pub(crate) fn is_inline_event_target(widget: &dyn Widget) -> bool {
        widget.as_any().is::<Self>() || inline_target::focused_index(widget).is_some()
    }

    pub(crate) fn focused_inline_index(widget: &dyn Widget) -> Option<usize> {
        inline_target::focused_index(widget)
    }

    pub(crate) fn activate_inline(&mut self, index: usize) -> bool {
        let Some(links) = &mut self.links else {
            return false;
        };
        if !links.links.get(index).is_some_and(InlineLink::can_activate) {
            return false;
        }
        links.activated = Some(index);
        true
    }

    pub(crate) fn inline_tip(
        &self,
        anchor: crate::NodeId,
        point: kurbo::Point,
    ) -> Option<crate::tooltip::InlineTip> {
        let links = self.links.as_ref()?;
        links
            .regions
            .iter()
            .filter(|(_, rect)| rect.contains(point))
            .find_map(|&(index, rect)| self.inline_tip_for_index(anchor, index, rect))
    }

    pub(crate) fn inline_tip_for_index(
        &self,
        anchor: crate::NodeId,
        index: usize,
        rect: Rect,
    ) -> Option<crate::tooltip::InlineTip> {
        let tip = self.links.as_ref()?.tips.get(index)?;
        if tip.message.is_none() && tip.preview.is_none() {
            return None;
        }
        Some(crate::tooltip::InlineTip {
            anchor,
            index,
            rect,
            message: tip.message.clone().unwrap_or_default(),
            preview: tip.preview.clone(),
        })
    }

    pub(crate) fn selection_layout(&self) -> Option<ParagraphLayout> {
        self.placed().cloned()
    }

    fn placed(&self) -> Option<&ParagraphLayout> {
        self.paragraph
            .as_ref()
            .filter(|p| p.placed)
            .map(|p| &p.layout)
    }

    fn resolve_spans(&self, theme: &crate::Theme, opacity: f32) -> Arc<[TextRun]> {
        if self.spans.is_empty() {
            return Arc::default();
        }
        runs_for_spans(
            self.spans
                .iter()
                .filter(|span| span.valid_for(&self.content)),
            self.font_size,
            |color| resolve_color(theme, color.unwrap_or(self.color)).multiply_alpha(opacity),
        )
    }

    fn request(
        &self,
        text: &plico_renderer::TextContext,
        content: Arc<str>,
        color: peniko::Color,
        runs: Arc<[TextRun]>,
        width: Option<f32>,
    ) -> ParagraphRequest {
        let mut request = text.text_request(content, self.font_size);
        request.color = brush_for_color(color);
        request.tabular_nums = self.tabular_nums;
        if let Some(family) = &self.font_family {
            request.family = family.clone();
        }
        request.font_weight = f32::from(self.weight);
        request.line_height = self.line_height.map(|height| (height, false));
        request.align = self.text_align;
        request.runs = runs;
        request.ellipsis = self.ellipsis;
        request.max_lines = usize::from(self.ellipsis);
        request.break_all = self.break_all;
        request.wrap = self.wrap && !self.ellipsis;
        request.width = width;
        request
    }

    fn wrapping_width(&self, constraints: BoxConstraints) -> Option<f32> {
        let width = constraints.max.width;
        if !width.is_finite() || (!self.wrap && !self.ellipsis) {
            return None;
        }
        // Flex already shaped max-content. Reuse that width-independent
        // request for fitting plain LTR labels, including paint and selection.
        // Leave one DIP for native rounding near a line break.
        if !self.ellipsis
            && self.text_align == TextAlign::Start
            && self
                .probes
                .max
                .is_some_and(|g| g.size[0].ceil() + 1. <= width)
            && self.content.is_ascii()
            && self.spans.is_empty()
            && self.links.is_none()
        {
            return None;
        }
        Some(width)
    }

    fn sync_geometry(&mut self, text: &plico_renderer::TextContext) {
        let generation = text.cache_generation();
        if self.geometry_generation != Some(generation) {
            self.probes = TextProbes::default();
            self.paragraph = None;
            self.geometry_generation = Some(generation);
        }
    }

    fn shape(
        &mut self,
        text: &mut plico_renderer::TextContext,
        theme: &crate::Theme,
        width: Option<f32>,
    ) -> MeasuredParagraph {
        let content = self.ensure_arc();
        let color = resolve_color(theme, self.color);
        let runs = self.resolve_spans(theme, 1.);
        let request = self.request(text, content, color, runs, width);
        MeasuredParagraph {
            width,
            plain_brush: self.spans.is_empty().then_some(request.color),
            layout: text.shape_paragraph(request).into_layout(),
            placed: false,
        }
    }

    fn ensure_arc(&mut self) -> Arc<str> {
        if self.cached_arc.as_ref() != self.content.as_str() {
            self.cached_arc = Arc::from(self.content.as_str());
        }
        self.cached_arc.clone()
    }
}

impl TextWidget {
    pub fn font_family_name(&self) -> Option<&str> {
        self.font_family.as_deref()
    }

    pub fn is_ellipsized(&self) -> bool {
        self.ellipsis
    }

    pub fn has_rich_content(&self) -> bool {
        !self.spans.is_empty() || self.links.is_some()
    }
}

impl Widget for TextWidget {
    fn taffy_style(&self) -> taffy::Style {
        taffy::Style {
            flex_grow: self.grow,
            flex_shrink: if self.wrap || self.ellipsis { 1. } else { 0. },
            min_size: if self.ellipsis {
                taffy::Size {
                    width: taffy::LengthPercentageAuto::length(0.),
                    height: taffy::LengthPercentageAuto::auto(),
                }
            } else {
                taffy::Size {
                    width: taffy::LengthPercentageAuto::auto(),
                    height: taffy::LengthPercentageAuto::auto(),
                }
            },
            ..taffy::Style::DEFAULT
        }
    }

    fn measure_intrinsic(
        &mut self,
        constraints: BoxConstraints,
        text: &mut plico_renderer::TextContext,
        theme: &crate::Theme,
    ) -> Option<(Size, [Option<f32>; 2])> {
        self.sync_geometry(text);
        let width = self.wrapping_width(constraints);
        let cached = match width {
            None => self.probes.max,
            Some(0.) => self.probes.min,
            Some(w) => self
                .probes
                .finite
                .filter(|(key, _)| *key == w)
                .map(|(_, g)| g),
        };
        let geometry = if let Some(g) = cached {
            g
        } else if let Some(p) = self.paragraph.as_ref().filter(|p| p.width == width) {
            p.layout.geometry()
        } else {
            let probe = self.shape(text, theme, width);
            let g = probe.layout.geometry();
            // Preserve the placed layout and prefer max-content to a zero-width probe.
            if self
                .paragraph
                .as_ref()
                .is_none_or(|p| !p.placed && width != Some(0.))
            {
                self.paragraph = Some(probe);
            }
            match width {
                None => self.probes.max = Some(g),
                Some(0.) => self.probes.min = Some(g),
                Some(w) => self.probes.finite = Some((w, g)),
            }
            g
        };
        let [w, h] = geometry.size;
        Some((
            constraints.constrain(Size::new(w.ceil(), h.ceil())),
            geometry.baselines,
        ))
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        self.sync_geometry(cx.text());
        let max_width = self.wrapping_width(constraints);
        let mut paragraph = self
            .paragraph
            .take()
            .filter(|p| p.width == max_width)
            .unwrap_or_else(|| self.shape(cx.text, cx.theme, max_width));
        let [width, height] = paragraph.layout.size();
        let size = Size::new(width.ceil(), height.ceil());
        if let Some(links) = &mut self.links {
            links.layout(&paragraph.layout, &self.content);
            inline_target::layout(cx, &self.content, links);
        }
        paragraph.placed = true;
        self.paragraph = Some(paragraph);
        constraints.constrain(size)
    }

    fn layout_baselines(&self) -> [Option<f32>; 2] {
        self.placed()
            .map_or([None; 2], |layout| layout.geometry().baselines)
    }

    fn tracks_glyph_hinting(&self) -> bool {
        true
    }

    fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        if self.opacity <= 0.001 {
            return;
        }
        let color = resolve_color(cx.theme(), self.color).multiply_alpha(self.opacity);
        let origin = cx.rect().origin();
        if let Some(layout) = self.placed() {
            for highlight in &self.highlights {
                if highlight.range.is_empty() || self.content.get(highlight.range.clone()).is_none()
                {
                    continue;
                }
                let fill = resolve_color(cx.theme(), highlight.color).multiply_alpha(self.opacity);
                if fill.components[3] == 0. {
                    continue;
                }
                for [x0, y0, x1, y1] in layout.selection_rects(highlight.range.clone()) {
                    let inset = f64::from((y1 - y0) * 0.14);
                    let rect = Rect::new(
                        x0.into(),
                        f64::from(y0) + inset,
                        x1.into(),
                        f64::from(y1) - inset,
                    ) + origin.to_vec2();
                    scene.fill(
                        Fill::NonZero,
                        Affine::IDENTITY,
                        fill,
                        None,
                        &rect.to_rounded_rect(f64::from(highlight.radius.max(0.))),
                    );
                }
            }
        }
        if let Some(range) = cx.tree.text_selection.range(cx.node_id)
            && let Some(layout) = self.placed()
        {
            let highlight =
                resolve_color(cx.theme(), Color::Selection).multiply_alpha(self.opacity);
            for [x0, y0, x1, y1] in layout.selection_rects(range) {
                let rect = Rect::new(x0.into(), y0.into(), x1.into(), y1.into()) + origin.to_vec2();
                scene.fill(Fill::NonZero, Affine::IDENTITY, highlight, None, &rect);
            }
        }
        let world_scale = cx.tree.pod(cx.node_id).world_scale;
        let raster = crate::tree::glyph_raster(world_scale);
        let hint = raster == crate::tree::GlyphRaster::Hinted;
        let density = (raster == crate::tree::GlyphRaster::Device).then(|| cx.device_scale());
        let transform = Affine::translate((origin.x, origin.y));
        if let Some(MeasuredParagraph {
            layout: ParagraphLayout::Parley(layout),
            plain_brush: Some(brush),
            placed: true,
            ..
        }) = &self.paragraph
            && *brush == brush_for_color(color)
            && self.spans.is_empty()
            && self.links.is_none()
        {
            let glyphs = cx.text().glyph_scene_with_hinting(layout, hint);
            scene.append_cached_scene((*glyphs).clone(), transform);
            return;
        }
        let runs = self.resolve_spans(cx.theme(), self.opacity);
        let content = if self.cached_arc.as_ref() == self.content.as_str() {
            self.cached_arc.clone()
        } else {
            Arc::from(self.content.as_str())
        };
        let text = cx.text();
        let mut request = self.request(
            text,
            content,
            color,
            runs,
            self.paragraph.as_ref().and_then(|p| p.width),
        );
        request.raster_unhinted = !hint;
        request.raster_scale_hint = density;
        if let Some(ParagraphLayout::Native(layout)) = self.placed() {
            scene.draw_strikethroughs(&request, layout.as_ref(), transform);
            scene.draw_measured_paragraph(Arc::new(request), layout.as_ref(), transform);
        } else {
            text.portable_paragraph(request)
                .draw_with_hinting(text, scene, transform, hint);
        }
        if self.links.is_some() {
            cx.paint_children(scene);
        }
    }

    fn pointer_overlay(&self, bounds: Rect, point: kurbo::Point) -> Option<crate::CursorStyle> {
        self.links.as_ref()?.at(point - bounds.origin().to_vec2())?;
        Some(crate::CursorStyle::Pointer)
    }

    fn on_event(&mut self, cx: &mut EventCx<'_>, event: &UiEvent) -> EventResult {
        let (Some(links), UiEvent::Pointer(pointer)) = (&mut self.links, event) else {
            return EventResult::IGNORED;
        };
        let point = kurbo::Point::new(pointer.position.x, pointer.position.y)
            - cx.rect().origin().to_vec2();
        match pointer.phase {
            PointerPhase::Down if pointer.button == Some(PointerButton::Primary) => {
                links.pressed = links.at(point);
                if links.pressed.is_some() {
                    return EventResult::HANDLED;
                }
            }
            PointerPhase::Up if pointer.button == Some(PointerButton::Primary) => {
                let previous = links.pressed.take();
                if previous.is_some() && previous == links.at(point) {
                    links.activated = previous;
                    return EventResult::REBUILD;
                }
            }
            PointerPhase::Cancel => {
                links.pressed = None;
            }
            _ => {}
        }
        EventResult::IGNORED
    }

    fn accessibility(&self, _cx: &crate::AccessCx<'_>, node: &mut plico_renderer::SemanticNode) {
        if self.semantic_hidden {
            return;
        }
        node.role = if let Some(level) = self.heading {
            node.states.heading_level = Some(usize::from(level));
            plico_renderer::SemanticRole::Heading
        } else if self.status {
            plico_renderer::SemanticRole::Status
        } else {
            plico_renderer::SemanticRole::Label
        };
        node.label = Some(self.content.clone());
        if self.current_page {
            node.states.current = Some(plico_renderer::SemanticCurrent::Page);
        }
    }

    crate::impl_widget_any!();
}

macro_rules! impl_text_style_methods {
    () => {
        /// Allow soft wrapping at the available width. Explicit newlines still start new lines.
        pub fn wrap(mut self, wrap: bool) -> Self {
            self.wrap = wrap;
            self
        }

        /// Wrap at grapheme boundaries, including inside words. Does not enable wrapping.
        pub fn break_all(mut self, enabled: bool) -> Self {
            self.break_all = enabled;
            self
        }

        pub fn key(mut self, key: impl Hash) -> Self {
            self.key = Some(Key::of(key));
            self
        }

        pub fn font_size(mut self, size: f32) -> Self {
            self.font_size = Some(size);
            self
        }

        /// Override the paragraph's font family or fallback list.
        pub fn font_family(mut self, family: impl Into<Arc<str>>) -> Self {
            self.font_family = Some(family.into());
            self
        }

        /// Request equal-width digits for counters, clocks and aligned values.
        pub fn tabular_nums(mut self, enabled: bool) -> Self {
            self.tabular_nums = enabled;
            self
        }

        pub fn weight(mut self, weight: u16) -> Self {
            self.weight = weight;
            self
        }

        pub fn color(mut self, color: Color) -> Self {
            self.color = Some(color);
            self
        }

        pub fn grow(mut self, value: f32) -> Self {
            self.grow = value;
            self
        }

        /// Fit the displayed string on one line without changing its accessible text.
        pub fn ellipsis(mut self, ellipsis: bool) -> Self {
            self.ellipsis = ellipsis;
            self
        }

        pub fn opacity(mut self, value: f32) -> Self {
            self.opacity = value.clamp(0., 1.);
            self
        }

        pub fn aria_heading(mut self, level: u8) -> Self {
            self.heading = Some(level.clamp(1, 6));
            self
        }
    };
}

/// Owned builder for text nodes. Borrows `&'t str` with zero allocation when unchanged.
#[must_use = "call .show(ui) to render"]
pub struct Text<'t> {
    key: Option<Key>,
    content: Cow<'t, str>,
    font_size: Option<f32>,
    line_height: Option<f32>,
    font_family: Option<Arc<str>>,
    weight: u16,
    tabular_nums: bool,
    break_all: bool,
    color: Option<Color>,
    grow: f32,
    opacity: f32,
    semantic_hidden: bool,
    selectable: bool,
    status: bool,
    current_page: bool,
    heading: Option<u8>,
    ellipsis: bool,
    wrap: bool,
    text_align: TextAlign,
    spans: &'t [plico::TextSpan],
    highlights: &'t [TextHighlight],
    links: &'t [InlineLink],
}

impl<'t> Text<'t> {
    impl_text_style_methods!();

    /// Set line height in logical pixels, independently of font size.
    pub fn line_height(mut self, height: f32) -> Self {
        if height.is_finite() && height > 0. {
            self.line_height = Some(height);
        }
        self
    }

    /// Align the shaped lines within the allocated width.
    pub fn text_align(mut self, align: crate::Align) -> Self {
        self.text_align = match align {
            crate::Align::Center => TextAlign::Center,
            crate::Align::End => TextAlign::End,
            _ => TextAlign::Start,
        };
        self
    }

    /// Announce changes to the text as a polite status update.
    pub fn status(mut self) -> Self {
        self.status = true;
        self
    }

    pub(super) fn current_page(mut self) -> Self {
        self.current_page = true;
        self
    }

    /// Include this paragraph in its enclosing text selection.
    pub fn selectable(mut self, selectable: bool) -> Self {
        self.selectable = selectable;
        self
    }

    /// Hide decorative text when its parent already supplies an accessible label.
    pub fn semantic_hidden(mut self) -> Self {
        self.semantic_hidden = true;
        self
    }

    /// Shape styled byte ranges together as one paragraph. Invalid ranges are ignored.
    pub fn spans(mut self, spans: &'t [plico::TextSpan]) -> Self {
        self.spans = spans;
        self
    }

    /// Paint backgrounds behind glyph ranges without changing line breaks or size.
    pub fn highlights(mut self, highlights: &'t [TextHighlight]) -> Self {
        self.highlights = highlights;
        self
    }

    /// Attach link actions to the same glyph positions as the shaped paragraph.
    pub fn inline_links(mut self, links: &'t [InlineLink]) -> Self {
        self.links = links;
        self
    }

    pub fn show(self, ui: &mut Ui<'_>) {
        self.show_id(ui);
    }

    pub fn show_id(self, ui: &mut Ui<'_>) -> crate::NodeId {
        self.show_with_links(ui).0
    }

    /// Declare one paragraph and return the link activated since its last declaration.
    pub fn show_with_links(
        mut self,
        ui: &mut Ui<'_>,
    ) -> (crate::NodeId, Option<InlineLinkActivation>) {
        self.font_size.get_or_insert(ui.label_style.font_size);
        self.color.get_or_insert(ui.label_style.color);
        let tooltips = self.links.iter().any(|link| {
            link.has_component_preview() || link.tooltip().is_some_and(|tip| !tip.is_empty())
        });
        let links = self.links;
        let content = (!links.is_empty()).then(|| self.content.clone());
        let (id, (action, replaced)) = ui.widget(self);
        if replaced {
            ui.tree.text_selection.paragraph_replaced(id);
        }
        let keyboard = if !links.is_empty() || !ui.tree.pod(id).children.is_empty() {
            inline_target::declare(ui, id, content.as_deref().unwrap_or_default(), links)
        } else {
            None
        };
        ui.tree.tooltips.set_inline_anchor(id, tooltips);
        (id, action.or(keyboard))
    }
}

impl WidgetSpec for Text<'_> {
    type Widget = TextWidget;
    type Response = (Option<InlineLinkActivation>, bool);

    fn explicit_key(&self) -> Option<Key> {
        self.key
    }

    fn mount(self) -> (Self::Widget, Self::Response) {
        let s = self.content.into_owned();
        let cached_arc = Arc::from(s.as_str());
        (
            TextWidget {
                content: s,
                semantic_hidden: self.semantic_hidden,
                selectable: self.selectable,
                status: self.status,
                current_page: self.current_page,
                heading: self.heading,
                ellipsis: self.ellipsis,
                wrap: self.wrap,
                text_align: self.text_align,
                spans: self.spans.into(),
                highlights: self.highlights.into(),
                links: TextLinks::new(self.links),
                font_size: self.font_size.unwrap_or(14.),
                line_height: self.line_height,
                font_family: self.font_family,
                weight: self.weight,
                tabular_nums: self.tabular_nums,
                break_all: self.break_all,
                color: self.color.unwrap_or(Color::Foreground),
                grow: self.grow,
                opacity: self.opacity,
                cached_arc,
                paragraph: None,
                geometry_generation: None,
                probes: TextProbes::default(),
            },
            (None, false),
        )
    }

    fn update(self, widget: &mut Self::Widget) -> (DirtyFlags, Self::Response) {
        let mut dirty = DirtyFlags::empty();
        let font_size = self.font_size.unwrap_or(14.);
        let activation = widget.links.as_mut().and_then(|links| {
            links
                .activated
                .take()
                .map(|index| links.links[index].activation())
        });
        let previous = widget
            .links
            .as_ref()
            .map_or(&[][..], |links| links.links.as_ref());
        if previous != self.links {
            widget.links = TextLinks::new(self.links);
            dirty |= DirtyFlags::LAYOUT;
        }
        if widget.spans.as_ref() != self.spans {
            if widget.spans.len() != self.spans.len()
                || widget.spans.iter().zip(self.spans).any(|(old, new)| {
                    old.range != new.range
                        || old.weight != new.weight
                        || old.italic != new.italic
                        || old.font_size_percent != new.font_size_percent
                        || old.strikethrough != new.strikethrough
                })
            {
                dirty |= DirtyFlags::LAYOUT;
            }
            widget.spans = self.spans.into();
            dirty |= DirtyFlags::PAINT;
        }
        if widget.highlights.as_ref() != self.highlights {
            widget.highlights = self.highlights.into();
            dirty |= DirtyFlags::PAINT;
        }
        if widget.tabular_nums != self.tabular_nums
            || widget.line_height != self.line_height
            || widget.ellipsis != self.ellipsis
            || widget.break_all != self.break_all
            || widget.wrap != self.wrap
            || widget.text_align != self.text_align
            || widget.font_family != self.font_family
        {
            widget.font_family = self.font_family;
            widget.tabular_nums = self.tabular_nums;
            widget.line_height = self.line_height;
            widget.ellipsis = self.ellipsis;
            widget.break_all = self.break_all;
            widget.wrap = self.wrap;
            widget.text_align = self.text_align;
            dirty |= DirtyFlags::LAYOUT | DirtyFlags::PAINT;
        }
        if widget.semantic_hidden != self.semantic_hidden
            || widget.status != self.status
            || widget.current_page != self.current_page
            || widget.heading != self.heading
        {
            widget.semantic_hidden = self.semantic_hidden;
            widget.status = self.status;
            widget.current_page = self.current_page;
            widget.heading = self.heading;
            dirty |= DirtyFlags::ACCESS;
        }
        let mut replaced = false;
        if widget.content.as_str() != self.content.as_ref() {
            replaced = widget.selectable && !self.content.starts_with(widget.content.as_str());
            widget.content.clear();
            widget.content.push_str(&self.content);
            dirty |= DirtyFlags::LAYOUT | DirtyFlags::PAINT;
        }
        if widget.font_size != font_size || widget.weight != self.weight || widget.grow != self.grow
        {
            widget.font_size = font_size;
            widget.weight = self.weight;
            widget.grow = self.grow;
            dirty |= DirtyFlags::LAYOUT | DirtyFlags::PAINT;
        }
        let color = self.color.unwrap_or(Color::Foreground);
        if widget.color != color || (widget.opacity - self.opacity).abs() > 1e-4 {
            widget.color = color;
            widget.opacity = self.opacity;
            dirty |= DirtyFlags::PAINT;
        }
        if dirty.contains(DirtyFlags::LAYOUT) {
            widget.geometry_generation = None;
        }
        widget.selectable = self.selectable;
        (dirty, (activation, replaced))
    }
}

/// Zero-allocation formatted text builder using `Ui`'s reusable scratch buffer.
#[must_use = "call .show(ui) to render"]
pub struct FormattedText<'a> {
    key: Option<Key>,
    args: std::fmt::Arguments<'a>,
    font_size: Option<f32>,
    font_family: Option<Arc<str>>,
    weight: u16,
    tabular_nums: bool,
    break_all: bool,
    wrap: bool,
    color: Option<Color>,
    grow: f32,
    opacity: f32,
    heading: Option<u8>,
    ellipsis: bool,
}

impl<'a> FormattedText<'a> {
    impl_text_style_methods!();

    pub fn show(self, ui: &mut Ui<'_>) {
        ui.format_into(self.args);
        let font_size = self.font_size.unwrap_or(ui.label_style.font_size);
        // Reconcile directly from the borrowed format buffer without allocating a temporary String
        let buf = std::mem::take(&mut ui.tree.format_buf);
        let spec = Text {
            key: self.key,
            content: Cow::Borrowed(buf.as_str()),
            font_size: Some(font_size),
            line_height: None,
            font_family: self.font_family,
            weight: self.weight,
            tabular_nums: self.tabular_nums,
            break_all: self.break_all,
            color: Some(self.color.unwrap_or(ui.label_style.color)),
            grow: self.grow,
            opacity: self.opacity,
            semantic_hidden: false,
            selectable: true,
            status: false,
            current_page: false,
            heading: self.heading,
            ellipsis: self.ellipsis,
            wrap: self.wrap,
            text_align: TextAlign::Start,
            spans: &[],
            highlights: &[],
            links: &[],
        };
        let (id, (_, replaced)) = ui.widget(spec);
        if replaced {
            ui.tree.text_selection.paragraph_replaced(id);
        }
        ui.tree.format_buf = buf;
    }
}

/// Declare static or borrowed text.
#[inline]
pub fn text<'t>(content: impl Into<Cow<'t, str>>) -> Text<'t> {
    Text {
        key: None,
        content: content.into(),
        font_size: None,
        line_height: None,
        font_family: None,
        weight: 400,
        tabular_nums: false,
        break_all: false,
        color: None,
        grow: 0.,
        opacity: 1.,
        semantic_hidden: false,
        selectable: true,
        status: false,
        current_page: false,
        heading: None,
        ellipsis: false,
        wrap: true,
        text_align: TextAlign::Start,
        spans: &[],
        highlights: &[],
        links: &[],
    }
}

/// Declare zero-allocation formatted text.
#[inline]
pub fn text_fmt(args: std::fmt::Arguments<'_>) -> FormattedText<'_> {
    FormattedText {
        key: None,
        args,
        wrap: true,
        font_size: None,
        font_family: None,
        weight: 400,
        tabular_nums: false,
        break_all: false,
        color: None,
        grow: 0.,
        opacity: 1.,
        heading: None,
        ellipsis: false,
    }
}

/// Ergonomic zero-allocation formatted text macro (no `ui` parameter needed!).
#[macro_export]
macro_rules! fmt {
    ($($arg:tt)*) => {
        $crate::widgets::text_fmt(::core::format_args!($($arg)*))
    };
}
