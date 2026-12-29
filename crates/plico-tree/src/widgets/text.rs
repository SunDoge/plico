//! Owned text builder backed by the host paragraph engine or Parley.

use std::{ops::Range, sync::Arc};

use crate::widget::prelude::*;

use plico::{InlineLink, InlineLinkActivation};
use plico_renderer::{
    paragraph::ParagraphLayout,
    style::TextAlign,
    text::{TextRun, brush_for_color, runs_for_spans},
};
use plico_text_core::ParagraphRequest;

mod inline_target;

/// A paint-only background behind a byte range in a shaped paragraph.
#[derive(Clone, Debug, PartialEq)]
pub struct TextHighlight {
    pub range: Range<usize>,
    pub color: Color,
    pub radius: f32,
}

// Keep declaration and retention in sync by grouping properties by invalidation cost.
#[derive(plico::Defaults, PartialEq)]
struct TextShaping {
    tabular_nums: bool,
    line_height: Option<f32>,
    ellipsis: bool,
    break_all: bool,
    #[initial(true)]
    wrap: bool,
    text_align: TextAlign,
    font_family: Option<Arc<str>>,
}

#[derive(Default, PartialEq)]
struct TextSemantics {
    semantic_hidden: bool,
    status: bool,
    current_page: bool,
    heading: Option<u8>,
}

/// Retained text widget caching its string and style.
pub struct TextWidget {
    pub content: String,
    pub font_size: f32,
    pub weight: u16,
    shaping: TextShaping,
    pub color: Color,
    pub grow: f32,
    pub opacity: f32,
    cached_arc: Arc<str>,
    semantics: TextSemantics,
    pub(crate) selectable: bool,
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
    min: Option<plico_text_core::ParagraphGeometry>,
    max: Option<plico_text_core::ParagraphGeometry>,
    finite: Option<(f32, plico_text_core::ParagraphGeometry)>,
}

/// Keep link-only widgets and hit region construction behind the opt-in setter.
#[derive(Clone, Copy)]
struct BoundLinks<'a> {
    items: &'a [InlineLink],
    handlers: &'static LinkHandlers,
}

struct LinkHandlers {
    create: fn(&[InlineLink]) -> Box<TextLinks>,
    declare: fn(&mut Ui<'_>, NodeId, &str, &[InlineLink]) -> Option<InlineLinkActivation>,
}

impl<'a> BoundLinks<'a> {
    fn bind(items: &'a [InlineLink]) -> Option<Self> {
        static HANDLERS: LinkHandlers = LinkHandlers {
            create: TextLinks::new,
            declare: inline_target::declare,
        };
        (!items.is_empty()).then_some(Self {
            items,
            handlers: &HANDLERS,
        })
    }

    fn create(self) -> Box<TextLinks> {
        (self.handlers.create)(self.items)
    }
}

struct TextLinks {
    layout: fn(&mut TextLinks, &mut LayoutCx<'_>, &ParagraphLayout, &str),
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
    fn new(links: &[InlineLink]) -> Box<Self> {
        Box::new(Self {
            layout: Self::layout,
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
    }

    fn at(&self, point: kurbo::Point) -> Option<usize> {
        self.regions.iter().find_map(|&(index, rect)| {
            (self.links[index].can_activate() && rect.contains(point)).then_some(index)
        })
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, layout: &ParagraphLayout, text: &str) {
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
        inline_target::layout(cx, text, self);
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
        anchor: NodeId,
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
        anchor: NodeId,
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

    fn resolve_spans(&self, theme: &Theme, opacity: f32) -> Arc<[TextRun]> {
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
        request.tabular_nums = self.shaping.tabular_nums;
        if let Some(family) = &self.shaping.font_family {
            request.family = family.clone();
        }
        request.font_weight = f32::from(self.weight);
        request.line_height = self.shaping.line_height.map(|height| (height, false));
        request.align = self.shaping.text_align;
        request.runs = runs;
        request.ellipsis = self.shaping.ellipsis;
        request.max_lines = usize::from(self.shaping.ellipsis);
        request.break_all = self.shaping.break_all;
        request.wrap = self.shaping.wrap && !self.shaping.ellipsis;
        request.width = width;
        request
    }

    fn wrapping_width(&self, constraints: BoxConstraints) -> Option<f32> {
        let width = constraints.max.width;
        if !width.is_finite() || (!self.shaping.wrap && !self.shaping.ellipsis) {
            return None;
        }
        // Flex already shaped max-content. Reuse that width-independent
        // request for fitting plain LTR labels, including paint and selection.
        // Leave one DIP for native rounding near a line break.
        if !self.shaping.ellipsis
            && self.shaping.text_align == TextAlign::Start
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
        theme: &Theme,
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
    plico::field_getters! {
        (&self);
        font_family_name: Option<&str> => self.shaping.font_family.as_deref(),
        is_ellipsized: bool => self.shaping.ellipsis,
    }

    pub fn has_rich_content(&self) -> bool {
        !self.spans.is_empty() || self.links.is_some()
    }
}

impl Widget for TextWidget {
    fn taffy_style(&self) -> taffy::Style {
        taffy::Style {
            flex_grow: self.grow,
            flex_shrink: if self.shaping.wrap || self.shaping.ellipsis {
                1.
            } else {
                0.
            },
            min_size: if self.shaping.ellipsis {
                crate::style::taffy_size(
                    taffy::style_helpers::length(0.),
                    taffy::style_helpers::auto(),
                )
            } else {
                taffy::style_helpers::auto()
            },
            ..taffy::Style::DEFAULT
        }
    }

    fn measure_intrinsic(
        &mut self,
        constraints: BoxConstraints,
        text: &mut plico_renderer::TextContext,
        theme: &Theme,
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
            (links.layout)(links, cx, &paragraph.layout, &self.content);
        }
        paragraph.placed = true;
        self.paragraph = Some(paragraph);
        constraints.constrain(size)
    }

    fn layout_baselines(&self) -> [Option<f32>; 2] {
        self.placed()
            .map_or([None; 2], |layout| layout.geometry().baselines)
    }

    crate::widget::capabilities!(tracks_glyph_hinting = true);

    fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        if self.opacity <= 0.001 {
            return;
        }
        let color = cx.color(self.color).multiply_alpha(self.opacity);
        let origin = cx.rect().origin();
        if let Some(layout) = self.placed() {
            for highlight in &self.highlights {
                if highlight.range.is_empty() || self.content.get(highlight.range.clone()).is_none()
                {
                    continue;
                }
                let fill = cx.color(highlight.color).multiply_alpha(self.opacity);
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
                    scene.fill_shape(
                        fill,
                        &rect.to_rounded_rect(f64::from(highlight.radius.max(0.))),
                    );
                }
            }
        }
        if let Some(range) = cx.tree.text_selection.range(cx.node_id)
            && let Some(layout) = self.placed()
        {
            let highlight = cx.color(Color::Selection).multiply_alpha(self.opacity);
            for [x0, y0, x1, y1] in layout.selection_rects(range) {
                let rect = Rect::new(x0.into(), y0.into(), x1.into(), y1.into()) + origin.to_vec2();
                scene.fill_shape(highlight, &rect);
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
            text.repaint_fallback(request)
                .draw_with_hinting(text, scene, transform, hint);
        }
        if self.links.is_some() {
            cx.paint_children(scene);
        }
    }

    fn pointer_overlay(&self, bounds: Rect, point: kurbo::Point) -> Option<CursorStyle> {
        self.links.as_ref()?.at(point - bounds.origin().to_vec2())?;
        Some(CursorStyle::Pointer)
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

    fn accessibility(&self, _cx: &AccessCx<'_>, node: &mut SemanticNode) {
        if self.semantics.semantic_hidden {
            return;
        }
        node.role = if let Some(level) = self.semantics.heading {
            node.states.heading_level = Some(usize::from(level));
            SemanticRole::Heading
        } else if self.semantics.status {
            SemanticRole::Status
        } else {
            SemanticRole::Label
        };
        node.label = Some(self.content.clone());
        if self.semantics.current_page {
            node.states.current = Some(plico_renderer::SemanticCurrent::Page);
        }
    }
}

/// Owned builder for text nodes. Borrows `&'t str` with zero allocation when unchanged.
pub type Text<'t> = TextBuilder<'t, Cow<'t, str>>;

/// Formatted text has the same style and semantics, backed by the UI scratch buffer.
pub type FormattedText<'t> = TextBuilder<'t, std::fmt::Arguments<'t>>;

#[must_use = "call .show(ui) to render"]
pub struct TextBuilder<'t, C> {
    key: Option<Key>,
    content: C,
    style: TextOptions<'t>,
}

#[derive(Default)]
struct TextOptions<'t> {
    font_size: Option<f32>,
    weight: u16,
    shaping: TextShaping,
    color: Option<Color>,
    grow: f32,
    opacity: f32,
    semantics: TextSemantics,
    selectable: bool,
    spans: &'t [plico::TextSpan],
    highlights: &'t [TextHighlight],
    links: Option<BoundLinks<'t>>,
}

impl<'t, C> TextBuilder<'t, C> {
    plico::builder_setters! {
        /// Allow soft wrapping at the available width. Explicit newlines still start new lines.
        wrap(wrap: bool) => style.shaping.wrap = wrap;
        /// Wrap at grapheme boundaries, including inside words. Does not enable wrapping.
        break_all(enabled: bool) => style.shaping.break_all = enabled;
        key(key: impl Hash) => key = Some(Key::of(key));
        font_size(size: f32) => style.font_size = Some(size);
        /// Override the paragraph's font family or fallback list.
        font_family(family: impl Into<Arc<str>>) => style.shaping.font_family = Some(family.into());
        /// Request equal-width digits for counters, clocks and aligned values.
        tabular_nums(enabled: bool) => style.shaping.tabular_nums = enabled;
        weight(weight: u16) => style.weight = weight;
        color(color: Color) => style.color = Some(color);
        grow(value: f32) => style.grow = value;
        /// Fit the displayed string on one line without changing its accessible text.
        ellipsis(ellipsis: bool) => style.shaping.ellipsis = ellipsis;
        opacity(value: f32) => style.opacity = value.clamp(0., 1.);
        aria_heading(level: u8) => style.semantics.heading = Some(level.clamp(1, 6));
    }

    /// Set line height in logical pixels, independently of font size.
    pub fn line_height(mut self, height: f32) -> Self {
        if height.is_finite() && height > 0. {
            self.style.shaping.line_height = Some(height);
        }
        self
    }

    /// Align the shaped lines within the allocated width.
    pub fn text_align(mut self, align: Align) -> Self {
        self.style.shaping.text_align = match align {
            Align::Center => TextAlign::Center,
            Align::End => TextAlign::End,
            _ => TextAlign::Start,
        };
        self
    }

    pub(super) fn current_page(mut self) -> Self {
        self.style.semantics.current_page = true;
        self
    }

    plico::builder_setters! {
        /// Announce changes to the text as a polite status update.
        status() => style.semantics.status = true;
        /// Include this paragraph in its enclosing text selection.
        selectable(selectable: bool) => style.selectable = selectable;
        /// Hide decorative text when its parent already supplies an accessible label.
        semantic_hidden() => style.semantics.semantic_hidden = true;
        /// Shape styled byte ranges together as one paragraph. Invalid ranges are ignored.
        spans(spans: &'t [plico::TextSpan]) => style.spans = spans;
        /// Paint backgrounds behind glyph ranges without changing line breaks or size.
        highlights(highlights: &'t [TextHighlight]) => style.highlights = highlights;
        /// Attach link actions to the same glyph positions as the shaped paragraph.
        inline_links(links: &'t [InlineLink]) => style.links = BoundLinks::bind(links);
    }
}

impl<'t> Text<'t> {
    pub fn show(self, ui: &mut Ui<'_>) {
        self.show_id(ui);
    }

    pub fn show_id(self, ui: &mut Ui<'_>) -> NodeId {
        self.show_with_links(ui).0
    }

    /// Declare one paragraph and return the link activated since its last declaration.
    pub fn show_with_links(mut self, ui: &mut Ui<'_>) -> (NodeId, Option<InlineLinkActivation>) {
        self.style.font_size.get_or_insert(ui.label_style.font_size);
        self.style.color.get_or_insert(ui.label_style.color);
        let targets = self.style.links.map(|links| (links, self.content.clone()));
        let (id, (action, replaced)) = ui.widget(self);
        if replaced {
            ui.tree.text_selection.paragraph_replaced(id);
        }
        let keyboard = if let Some((links, content)) = targets {
            (links.handlers.declare)(ui, id, &content, links.items)
        } else {
            // The same text node may have hosted links in the previous frame.
            if !ui.tree.pod(id).children.is_empty() {
                ui.with_parent(id, |_| {});
            }
            ui.tree.tooltips.set_inline_anchor(id, false);
            None
        };
        (id, action.or(keyboard))
    }
}

leaf_component!(Text<'_> => ());

impl WidgetSpec for Text<'_> {
    crate::widget::keyed_spec!(TextWidget => (Option<InlineLinkActivation>, bool));

    fn mount(self) -> (Self::Widget, Self::Response) {
        let style = self.style;
        let s = self.content.into_owned();
        let cached_arc = Arc::from(s.as_str());
        (
            TextWidget {
                content: s,
                semantics: style.semantics,
                selectable: style.selectable,
                spans: style.spans.into(),
                highlights: style.highlights.into(),
                links: style.links.map(BoundLinks::create),
                font_size: style.font_size.unwrap_or(14.),
                weight: style.weight,
                shaping: style.shaping,
                color: style.color.unwrap_or(Color::Foreground),
                grow: style.grow,
                opacity: style.opacity,
                cached_arc,
                paragraph: None,
                geometry_generation: None,
                probes: TextProbes::default(),
            },
            (None, false),
        )
    }

    fn update(self, widget: &mut Self::Widget) -> (DirtyFlags, Self::Response) {
        let style = self.style;
        let mut dirty = DirtyFlags::empty();
        let font_size = style.font_size.unwrap_or(14.);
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
        if previous != style.links.map_or(&[][..], |links| links.items) {
            widget.links = style.links.map(BoundLinks::create);
            dirty |= DirtyFlags::LAYOUT;
        }
        if widget.spans.as_ref() != style.spans {
            if widget.spans.len() != style.spans.len()
                || widget.spans.iter().zip(style.spans).any(|(old, new)| {
                    old.range != new.range
                        || old.weight != new.weight
                        || old.italic != new.italic
                        || old.font_size_percent != new.font_size_percent
                        || old.strikethrough != new.strikethrough
                })
            {
                dirty |= DirtyFlags::LAYOUT;
            }
            widget.spans = style.spans.into();
            dirty |= DirtyFlags::PAINT;
        }
        if widget.highlights.as_ref() != style.highlights {
            widget.highlights = style.highlights.into();
            dirty |= DirtyFlags::PAINT;
        }
        dirty |= update_fields!(widget, style, LAYOUT_PAINT => shaping, weight, grow);
        dirty |= update_fields!(widget, style, ACCESS => semantics);
        let mut replaced = false;
        if widget.content.as_str() != self.content.as_ref() {
            replaced = widget.selectable && !self.content.starts_with(widget.content.as_str());
            widget.content.clear();
            widget.content.push_str(&self.content);
            dirty |= DirtyFlags::LAYOUT_PAINT;
        }
        dirty.update(&mut widget.font_size, font_size, DirtyFlags::LAYOUT_PAINT);
        let color = style.color.unwrap_or(Color::Foreground);
        if widget.color != color || (widget.opacity - style.opacity).abs() > 1e-4 {
            widget.color = color;
            widget.opacity = style.opacity;
            dirty |= DirtyFlags::PAINT;
        }
        if dirty.contains(DirtyFlags::LAYOUT) {
            widget.geometry_generation = None;
        }
        widget.selectable = style.selectable;
        (dirty, (activation, replaced))
    }
}

impl FormattedText<'_> {
    pub fn show(self, ui: &mut Ui<'_>) {
        ui.format_into(self.content);
        // Reconcile directly from the borrowed format buffer without allocating a temporary String.
        let buf = std::mem::take(&mut ui.tree.format_buf);
        Text {
            key: self.key,
            content: Cow::Borrowed(buf.as_str()),
            style: self.style,
        }
        .show(ui);
        ui.tree.format_buf = buf;
    }
}

leaf_component!(FormattedText<'_> => ());

impl<C> TextBuilder<'_, C> {
    fn new(content: C) -> Self {
        Self {
            key: None,
            content,
            style: TextOptions {
                weight: 400,
                opacity: 1.,
                selectable: true,
                ..Default::default()
            },
        }
    }
}

/// Declare static or borrowed text.
#[inline]
pub fn text<'t>(content: impl Into<Cow<'t, str>>) -> Text<'t> {
    TextBuilder::new(content.into())
}

/// Declare zero-allocation formatted text.
#[inline]
pub fn text_fmt(args: std::fmt::Arguments<'_>) -> FormattedText<'_> {
    TextBuilder::new(args)
}

/// Ergonomic zero-allocation formatted text macro (no `ui` parameter needed!).
#[macro_export]
macro_rules! fmt {
    ($($arg:tt)*) => {
        $crate::widgets::text_fmt(::core::format_args!($($arg)*))
    };
}
