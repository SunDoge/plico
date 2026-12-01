//! Wrapped editor paragraphs, indexed by UTF-8 start and measured on demand.
use plico_renderer::{
    PaintScene, Scene, TextContext,
    paragraph::{ParagraphHeights, ParagraphLayout, ParagraphMetrics, ParagraphRequest},
    style::{Paint, TextAlign},
};
use std::{collections::BTreeMap, ops::Range, sync::Arc};

#[derive(Clone, PartialEq)]
pub(super) struct Typography {
    pub family: Option<Arc<str>>,
    pub size: f32,
    pub weight: f32,
    pub line_height: Option<f32>,
    pub width: Option<f32>,
    pub rtl_viewport: Option<f32>,
    pub color: peniko::Color,
    pub epoch: usize,
}

pub(super) struct Shaped {
    text: Arc<str>,
    typography: Typography,
    visual: std::cell::OnceCell<plico_renderer::paragraph::VisualCarets>,
    layout: ParagraphLayout,
    request: Option<Arc<ParagraphRequest>>,
}

impl Shaped {
    pub fn new(tcx: &mut TextContext, text: Arc<str>, font: &Typography) -> Self {
        if tcx.has_native_editing()
            && let Some(request) = tcx.paragraph_request(
                &Paint {
                    text: Some(text.clone()),
                    font_size: font.size,
                    font_weight: font.weight,
                    font_family: font.family.clone(),
                    text_color: font.color,
                    line_height: font.line_height.map(|height| (height, false)),
                    wrap_text: font.width.is_some(),
                    ..Default::default()
                },
                font.width,
            )
        {
            let request = Arc::new(request);
            if let Some(paragraph) = tcx.native_paragraph(request.clone())
                && paragraph.caret_rect(0).is_some()
            {
                return Self {
                    text,
                    typography: font.clone(),
                    visual: Default::default(),
                    layout: ParagraphLayout::Native(paragraph),
                    request: Some(request),
                };
            }
        }
        let rgba = font.color.to_rgba8();
        Self {
            text: text.clone(),
            typography: font.clone(),
            visual: Default::default(),
            layout: ParagraphLayout::Parley(plico_renderer::text::layout_text_styled(
                tcx,
                text,
                font.size,
                font.weight,
                false,
                font.line_height.map(|height| (height, false)),
                TextAlign::Start,
                [rgba.r, rgba.g, rgba.b, rgba.a],
                Arc::from([]),
                font.family.as_ref(),
                font.width,
            )),
            request: None,
        }
    }

    pub fn matches(&self, text: &str, typography: &Typography) -> bool {
        &*self.text == text && &self.typography == typography
    }

    fn paint(&self, scene: &mut Scene, tcx: &mut TextContext, transform: kurbo::Affine) {
        match &self.layout {
            ParagraphLayout::Native(_) => scene.draw_paragraph(
                self.request.clone().expect("native editing request"),
                transform,
            ),
            ParagraphLayout::Parley(layout) => plico_renderer::scene::draw_text_layout_into(
                scene,
                tcx,
                layout,
                kurbo::Affine::IDENTITY,
                transform,
                1.,
            ),
        }
    }
}

pub(super) enum InputLayout {
    Flat(Shaped),
    Windowed(Box<Viewport>),
}

mod horizontal;

impl InputLayout {
    pub fn visit_visible_characters(
        &self,
        text: &str,
        vertical: Range<f32>,
        mut visit: impl FnMut(usize, [f32; 4], bool),
    ) {
        match self {
            Self::Flat(part) => part.layout.visit_visible_characters(text, vertical, visit),
            Self::Windowed(view) => {
                for (&index, part) in view.parts.range(view.visible.clone()) {
                    let range = view.range(index);
                    let top = view.top(index);
                    let left = view.leading(index);
                    let visible = vertical.start - top..vertical.end - top;
                    part.layout.visit_visible_characters(
                        &text[range.clone()],
                        visible,
                        |byte, [x0, y0, x1, y1], rtl| {
                            visit(
                                range.start + byte,
                                [x0 + left, y0 + top, x1 + left, y1 + top],
                                rtl,
                            );
                        },
                    );
                }
            }
        }
    }

    pub fn metrics(&self) -> ParagraphMetrics {
        match self {
            Self::Flat(part) => part.layout.metrics(),
            Self::Windowed(viewport) => ParagraphMetrics {
                width: viewport.font.width.unwrap_or(viewport.extent),
                height: viewport.total(),
                ..Default::default()
            },
        }
    }

    pub fn caret_rect(&self, byte: usize) -> Option<[f32; 4]> {
        match self {
            Self::Flat(part) => part.layout.caret_rect(byte),
            Self::Windowed(viewport) => viewport.caret(byte),
        }
    }

    pub fn hit_test(&self, x: f32, y: f32) -> usize {
        match self {
            Self::Flat(part) => part.layout.hit_test(x, y),
            Self::Windowed(view) => {
                let index = view.index_at(y);
                let range = view.range(index);
                view.parts.get(&index).map_or(range.start, |part| {
                    range.start
                        + part
                            .layout
                            .hit_test(x - view.leading(index), y - view.top(index))
                            .min(range.len())
                })
            }
        }
    }

    pub fn line_range_at(&self, y: f32) -> Option<Range<usize>> {
        match self {
            Self::Flat(part) => part.layout.line_range_at(y),
            Self::Windowed(view) => {
                let index = view.index_at(y);
                let range = view.range(index);
                let line = view
                    .parts
                    .get(&index)?
                    .layout
                    .line_range_at(y - view.top(index))?;
                Some(
                    range.start + line.start.min(range.len())
                        ..range.start + line.end.min(range.len()),
                )
            }
        }
    }

    pub fn selection_rects(&self, selection: Range<usize>) -> Vec<[f32; 4]> {
        match self {
            Self::Flat(part) => part.layout.selection_rects(selection),
            Self::Windowed(view) => {
                let mut boxes = Vec::new();
                if selection.is_empty() {
                    return boxes;
                }
                for (&index, part) in view.parts.range(view.visible.clone()) {
                    let range = view.range(index);
                    let start = range.start.max(selection.start);
                    let end = range.end.min(selection.end);
                    let top = view.top(index);
                    let leading = view.leading(index);
                    if start < end {
                        boxes.extend(
                            part.layout
                                .selection_rects(start - range.start..end - range.start)
                                .into_iter()
                                .map(|[x0, y0, x1, y1]| {
                                    [x0 + leading, y0 + top, x1 + leading, y1 + top]
                                }),
                        );
                    }
                    if start <= range.end
                        && range.end < selection.end
                        && range.end < view.text.len()
                        && let Some([x, y0, _, y1]) = part.layout.caret_rect(range.len())
                    {
                        boxes.push([
                            x + leading,
                            y0 + top,
                            x + leading + view.font.size * 0.33,
                            y1 + top,
                        ]);
                    }
                }
                boxes
            }
        }
    }

    pub fn paint(&self, scene: &mut Scene, tcx: &mut TextContext, transform: kurbo::Affine) {
        match self {
            Self::Flat(part) => part.paint(scene, tcx, transform),
            Self::Windowed(view) => {
                for (&index, part) in view.parts.range(view.visible.clone()) {
                    part.paint(
                        scene,
                        tcx,
                        transform
                            * kurbo::Affine::translate((
                                f64::from(view.leading(index)),
                                f64::from(view.top(index)),
                            )),
                    );
                }
            }
        }
    }

    pub fn prepare(
        &mut self,
        tcx: &mut TextContext,
        scroll: f32,
        height: f32,
        caret: usize,
        reveal: bool,
    ) -> f32 {
        match self {
            Self::Flat(part) => {
                let max = (part.layout.metrics().height - height).max(0.);
                let mut scroll = scroll;
                if reveal && let Some([_, y0, _, y1]) = part.layout.caret_rect(caret) {
                    scroll = reveal_caret(scroll, height, y0, y1);
                }
                scroll.clamp(0., max)
            }
            Self::Windowed(view) => view.prepare(tcx, scroll, height, caret, reveal),
        }
    }
}

fn reveal_caret(scroll: f32, height: f32, top: f32, bottom: f32) -> f32 {
    if top < scroll {
        top
    } else if bottom > scroll + height {
        bottom - height
    } else {
        scroll
    }
}

pub(super) struct Viewport {
    text: Arc<str>,
    font: Typography,
    starts: Vec<usize>,
    heights: ParagraphHeights,
    estimate: f32,
    measured: BTreeMap<usize, [f32; 2]>,
    extent: f32,
    parts: BTreeMap<usize, Shaped>,
    visible: Range<usize>,
}

impl Viewport {
    pub fn new(tcx: &mut TextContext, text: Arc<str>, font: Typography) -> Self {
        let starts = paragraph_starts(&text);
        let sample = Shaped::new(tcx, Arc::from(" "), &font);
        let estimate = sample.layout.metrics().height.max(1.);
        let mut heights = ParagraphHeights::default();
        heights.reset(starts.len(), estimate);
        Self {
            text,
            font,
            starts,
            heights,
            estimate,
            measured: BTreeMap::new(),
            extent: 0.,
            parts: BTreeMap::new(),
            visible: 0..0,
        }
    }

    pub fn update(
        &mut self,
        tcx: &mut TextContext,
        text: Arc<str>,
        font: Typography,
        scroll: f32,
    ) -> f32 {
        let anchor = self.index_at(scroll);
        let inside = (scroll - self.top(anchor)).max(0.);
        if self.font != font {
            *self = Self::new(tcx, text, font);
            return self.top(anchor.min(self.starts.len() - 1)) + inside.min(self.estimate - 0.25);
        }
        if self.text == text {
            return scroll;
        }
        let starts = paragraph_starts(&text);
        let max = starts.len().min(self.starts.len());
        let unchanged = |old, new| {
            self.text[self.range(old)] == text[paragraph_range(&starts, text.len(), new)]
        };
        let prefix = (0..max).take_while(|&i| unchanged(i, i)).count();
        let suffix = (0..max - prefix)
            .take_while(|&offset| {
                unchanged(self.starts.len() - 1 - offset, starts.len() - 1 - offset)
            })
            .count();
        let old_suffix = self.starts.len() - suffix;
        let new_suffix = starts.len() - suffix;
        let remap = |index| {
            if index < prefix {
                Some(index)
            } else if index >= old_suffix {
                Some(new_suffix + (index - old_suffix))
            } else {
                None
            }
        };
        self.measured = std::mem::take(&mut self.measured)
            .into_iter()
            .filter_map(|(index, height)| remap(index).map(|index| (index, height)))
            .collect();
        self.parts = std::mem::take(&mut self.parts)
            .into_iter()
            .filter_map(|(index, part)| remap(index).map(|index| (index, part)))
            .collect();
        self.heights.reset(starts.len(), self.estimate);
        self.extent = 0.;
        for (&index, &[width, height]) in &self.measured {
            self.heights.set(index, None, Some(height));
            self.extent = self.extent.max(width);
        }
        self.text = text;
        self.starts = starts;
        let anchor = remap(anchor).unwrap_or_else(|| prefix.min(self.starts.len() - 1));
        self.top(anchor) + inside.min((self.top(anchor + 1) - self.top(anchor) - 0.25).max(0.))
    }

    fn top(&self, index: usize) -> f32 {
        self.heights.top(index) as f32
    }

    fn leading(&self, index: usize) -> f32 {
        self.font
            .rtl_viewport
            .zip(self.measured.get(&index))
            .map_or(0., |(width, size)| width - size[0])
    }

    fn index_at(&self, y: f32) -> usize {
        let index = self.heights.at(f64::from(y));
        // The index sums in f64, while pointer and painted positions share f32.
        if index + 1 < self.starts.len() && y >= self.top(index + 1) {
            index + 1
        } else {
            index
        }
    }

    fn total(&self) -> f32 {
        self.top(self.starts.len())
    }

    fn range(&self, index: usize) -> Range<usize> {
        paragraph_range(&self.starts, self.text.len(), index)
    }

    fn paragraph_at(&self, byte: usize) -> usize {
        self.starts
            .partition_point(|&start| start <= byte)
            .saturating_sub(1)
    }

    fn measure(&mut self, tcx: &mut TextContext, index: usize) -> f32 {
        if let Some([_, height]) = self
            .measured
            .get(&index)
            .filter(|_| self.parts.contains_key(&index))
        {
            return *height;
        }
        let text = &self.text[self.range(index)];
        let part = Shaped::new(
            tcx,
            Arc::from(if text.is_empty() { " " } else { text }),
            &self.font,
        );
        let metrics = part.layout.metrics();
        let height = metrics.height.max(1.);
        let old = self.measured.insert(index, [metrics.width, height]);
        self.heights
            .set(index, old.map(|size| size[1]), Some(height));
        self.extent = self.extent.max(metrics.width);
        self.parts.insert(index, part);
        height
    }

    fn caret(&self, byte: usize) -> Option<[f32; 4]> {
        let index = self.paragraph_at(byte);
        let range = self.range(index);
        let local = (byte - range.start).min(range.len());
        let [x0, y0, x1, y1] = self.parts.get(&index)?.layout.caret_rect(local)?;
        let top = self.top(index);
        let leading = self.leading(index);
        Some([x0 + leading, y0 + top, x1 + leading, y1 + top])
    }

    fn prepare(
        &mut self,
        tcx: &mut TextContext,
        scroll: f32,
        height: f32,
        caret: usize,
        reveal: bool,
    ) -> f32 {
        let stick_to_end = !reveal && scroll > 0. && scroll >= self.total() - height - 0.25;
        let anchor = self.index_at(scroll);
        let anchor_inside = (scroll - self.top(anchor)).max(0.);
        let caret_index = self.paragraph_at(caret);
        // Prepare one screen on either side of the caret for keyboard paging,
        // even when the wheel has moved the viewport somewhere else.
        let caret_band = self.band(tcx, caret_index, height, height);
        let anchored = self.top(anchor) + anchor_inside;
        let scroll = if reveal && let Some([_, y0, _, y1]) = self.caret(caret) {
            reveal_caret(anchored, height, y0, y1)
        } else {
            anchored
        };
        let scroll = scroll.clamp(0., (self.total() - height).max(0.));
        let anchor = if stick_to_end {
            self.starts.len() - 1
        } else {
            self.index_at(scroll)
        };
        let inside = (scroll - self.top(anchor)).max(0.);
        let viewport_band = self.band(
            tcx,
            anchor,
            if stick_to_end { height * 2. } else { height },
            height * 2.,
        );
        // Measured replacements above the viewport can change its absolute Y.
        // Preserve the same paragraph and offset inside it after measurement.
        let scroll = (self.top(anchor)
            + inside.min((self.top(anchor + 1) - self.top(anchor)).max(0.)))
        .clamp(0., (self.total() - height).max(0.));
        let scroll = if stick_to_end {
            (self.total() - height).max(0.)
        } else {
            self.scroll_for_visible(reveal, scroll, height, caret)
        };
        self.set_visible(tcx, scroll, height);
        let settled = self.scroll_for_visible(reveal, scroll, height, caret);
        if settled != scroll {
            self.set_visible(tcx, settled, height);
        }
        let visible = self.visible.clone();
        self.parts.retain(|index, _| {
            viewport_band.contains(index) || caret_band.contains(index) || visible.contains(index)
        });
        settled
    }

    fn scroll_for_visible(&self, reveal: bool, scroll: f32, height: f32, caret: usize) -> f32 {
        let scroll = if reveal && let Some([_, y0, _, y1]) = self.caret(caret) {
            reveal_caret(scroll, height, y0, y1)
        } else {
            scroll
        };
        scroll.clamp(0., (self.total() - height).max(0.))
    }

    fn set_visible(&mut self, tcx: &mut TextContext, scroll: f32, height: f32) {
        let scroll = scroll.clamp(0., (self.total() - height).max(0.));
        let first = self.index_at(scroll);
        let mut end = first;
        while end < self.starts.len() && self.top(end) < scroll + height {
            self.measure(tcx, end);
            end += 1;
        }
        self.visible = first..end;
    }

    fn band(
        &mut self,
        tcx: &mut TextContext,
        index: usize,
        before: f32,
        after: f32,
    ) -> Range<usize> {
        let mut start = index;
        let mut remaining = before;
        while start > 0 && remaining > 0. {
            start -= 1;
            remaining -= self.measure(tcx, start);
        }
        let mut end = index;
        let mut remaining = after;
        while end < self.starts.len() && remaining > 0. {
            remaining -= self.measure(tcx, end);
            end += 1;
        }
        start..end
    }

    #[cfg(test)]
    pub fn shaped_count(&self) -> usize {
        self.parts.len()
    }
}

fn paragraph_starts(text: &str) -> Vec<usize> {
    std::iter::once(0)
        .chain(text.match_indices('\n').map(|(i, _)| i + 1))
        .collect()
}

fn paragraph_range(starts: &[usize], len: usize, index: usize) -> Range<usize> {
    starts[index]..starts.get(index + 1).map_or(len, |start| start - 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn typography() -> Typography {
        Typography {
            family: None,
            size: 15.,
            weight: 400.,
            line_height: None,
            width: Some(125.),
            rtl_viewport: None,
            color: peniko::Color::BLACK,
            epoch: 0,
        }
    }

    #[test]
    fn long_document_shapes_bounded_windows_and_resolves_utf8_selection() {
        let text: Arc<str> = (0..6000)
            .map(|index| {
                if index % 3 == 0 {
                    format!("{index} é 中文 This paragraph wraps to more than one visual line.\n")
                } else {
                    format!("{index} 日本語\n")
                }
            })
            .collect::<String>()
            .into();
        let mut tcx = TextContext::new();
        let mut layout = InputLayout::Windowed(Box::new(Viewport::new(
            &mut tcx,
            text.clone(),
            typography(),
        )));
        let height = 124.;
        assert_eq!(layout.prepare(&mut tcx, 0., height, 0, false), 0.);
        let old_start = layout.line_range_at(2.).unwrap().start;
        assert_eq!(old_start, 0);
        let destination = layout.metrics().height * 0.8;
        let scrolled = layout.prepare(&mut tcx, destination, height, 0, false);
        let line = layout.line_range_at(scrolled + 8.).unwrap();
        assert!(line.start > text.len() / 2);
        assert!(text.is_char_boundary(layout.hit_test(20., scrolled + 8.)));
        assert!(layout.caret_rect(0).is_some());
        let boxes = layout.selection_rects(0..text.len());
        assert!(!boxes.is_empty() && boxes.len() < 40);
        let InputLayout::Windowed(view) = &layout else {
            unreachable!()
        };
        assert!(view.shaped_count() < 55);
        assert!(view.measured.len() < 75);
        let end = layout.prepare(&mut tcx, scrolled, height, text.len(), true);
        let caret = layout.caret_rect(text.len()).unwrap();
        assert!(caret[1] >= end && caret[3] <= end + height + 1.);
        assert_eq!(layout.hit_test(0., (caret[1] + caret[3]) / 2.), text.len());
        let InputLayout::Windowed(view) = &layout else {
            unreachable!()
        };
        assert!(view.shaped_count() < 55);
        assert!(view.measured.len() < 105);
    }

    #[test]
    fn edits_retain_measurements_and_shapes_for_unchanged_paragraphs() {
        let original: Arc<str> = (0..200)
            .map(|i| format!("Block {i} 日本語\n"))
            .collect::<String>()
            .into();
        let mut tcx = TextContext::new();
        let font = typography();
        let mut view = Viewport::new(&mut tcx, original.clone(), font.clone());
        view.prepare(&mut tcx, 0., 100., 0, false);
        let far = view.top(145);
        let far = view.prepare(&mut tcx, far, 100., 0, false);
        let before = view.measured.len();
        assert!(view.parts.contains_key(&145));
        let changed: Arc<str> = original
            .replacen("Block 70 日本語\n", "another line\nchanged\n", 1)
            .into();
        let adjusted = view.update(&mut tcx, changed, font, far);
        assert_eq!(view.measured.len(), before);
        assert!(view.parts.contains_key(&146));
        assert!(!view.parts.contains_key(&70));
        assert_eq!(&view.text[view.range(146)], "Block 145 日本語");
        assert_eq!(view.index_at(adjusted), 146);
        let content = view.text.clone();
        let mut narrower = typography();
        narrower.width = Some(85.);
        let resized = view.update(&mut tcx, content, narrower, adjusted);
        let resized = view.prepare(&mut tcx, resized, 100., 0, false);
        assert_eq!(view.index_at(resized), 146);
    }

    #[test]
    fn unwrapped_width_learns_offscreen_lines_and_forgets_removed_extents() {
        let wide = "long path ".repeat(80);
        let text: Arc<str> = format!(
            "{}{}\n{}",
            "short\n".repeat(150),
            wide,
            "short\n".repeat(80)
        )
        .into();
        let mut font = typography();
        font.width = None;
        let mut tcx = TextContext::new();
        let mut view = Viewport::new(&mut tcx, text.clone(), font.clone());
        view.prepare(&mut tcx, 0., 100., 0, false);
        let initial = view.extent;
        let far = view.top(150);
        let scroll = view.prepare(&mut tcx, far, 100., 0, false);
        assert!(view.extent > initial + 1000.);
        assert!(view.shaped_count() < 50);
        view.prepare(&mut tcx, 0., 100., 0, false);
        assert!(view.extent > initial + 1000.);
        view.update(
            &mut tcx,
            text.replacen(&wide, "short", 1).into(),
            font,
            scroll,
        );
        assert_eq!(view.extent, initial);
    }
}
