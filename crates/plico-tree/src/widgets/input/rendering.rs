//! Editor text, selection and caret using the renderer's shared shaping cache.

use std::{cell::OnceCell, collections::BTreeMap, rc::Rc, sync::Arc};

use kurbo::{Affine, Line, Rect, Stroke};
use plico_renderer::{
    Scene,
    paragraph::{ParagraphLayout, VisualCaret, VisualCarets},
    platform::accessibility::{
        SemanticTextLayout, SemanticTextRun, TextCharacterGeometry, positioned_text_runs,
    },
    text::brush_for_color,
};

use super::TextInputWidget;
use crate::{Color, PaintCx, style::resolve_color, widgets::field_frame::input_border};

pub(super) struct InputLayout {
    pub(super) revision: u64,
    layout: ParagraphLayout,
    text: Arc<str>,
    visual: OnceCell<VisualCarets>,
    offset: [f64; 2],
    viewport_height: f32,
    semantic_layout: Option<Box<SemanticLayout>>,
}

struct SemanticLayout {
    template: SemanticTextRun,
    visible: Vec<SemanticTextLayout>,
}

impl TextInputWidget {
    pub(super) fn paint_input(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        let mut style = self.style;
        style.background.get_or_insert(Color::Panel);
        let focused = cx.focused() && !style.disabled;
        let ms = cx.theme().metrics.field_focus_ms;
        let focus = self
            .focus_motion
            .sample(cx, focused, if style.disabled { 0 } else { ms });
        if !self.validation_error.is_empty() {
            style.border_width = style.border_width.max(1.);
            style.border_color = Some(Color::Danger);
        } else if style.border_color.is_none() && style.border_width > 0. {
            style.border_color = Some(if ms == 0 {
                input_border(focused)
            } else {
                cx.theme().blend(Color::Border, Color::Focus, focus)
            });
        }
        let visible = style.opacity > 0.;
        if visible {
            cx.paint_box(scene, &style);
            if self.ring_width > 0. && focus > 0. {
                let width = self.ring_width;
                let outset = f64::from(width);
                scene.draw_inside_border(
                    Affine::IDENTITY,
                    cx.rect().inflate(outset, outset),
                    plico_renderer::style::CornerRadii::uniform(style.radius + width),
                    style.corner_smoothing,
                    width,
                    resolve_color(cx.theme(), Color::Focus)
                        .multiply_alpha(0.6 * style.opacity * focus),
                );
            }
        }

        let secret = self.buffer.is_secret();
        let presentation = (self.is_composing() || secret && !self.buffer.is_empty())
            .then(|| self.buffer.presentation_with(self.password_visible));
        let (content, color) = if let Some(presentation) = &presentation {
            (Arc::from(presentation.text.as_str()), self.color)
        } else if self.value.is_empty() {
            (Arc::from(self.placeholder.as_str()), Color::Muted)
        } else {
            (self.cached_arc.clone(), self.color)
        };
        let (head, anchor) = presentation.as_ref().map_or_else(
            || self.buffer.selection_bytes(),
            |presentation| (presentation.head, presentation.anchor),
        );
        let rect = cx.rect();
        let x0 = rect.x0 + f64::from(style.padding.left);
        let inner_width =
            (rect.width() - f64::from(style.padding.left + style.padding.right)).max(0.);
        let width = self.multiline.then_some(inner_width as f32);
        let foreground = resolve_color(cx.theme(), color);
        let text = cx.text();
        let mut request = text.text_request(content.clone(), self.font_size);
        request.color = brush_for_color(foreground);
        request.width = width;
        request.wrap = width.is_some();
        let shaped = if secret && self.password_visible {
            text.portable_paragraph(request)
        } else {
            text.shape_paragraph(request)
        };
        let layout = shaped.layout();
        let revision = self.buffer.value_revision();
        let mut cached = self.hit_layout.borrow_mut();
        if cached
            .as_ref()
            .is_none_or(|hit| hit.revision != revision || !same_layout(&hit.layout, layout))
        {
            *cached = Some(InputLayout {
                revision,
                layout: layout.clone(),
                text: content,
                visual: OnceCell::new(),
                offset: [0.; 2],
                viewport_height: 0.,
                semantic_layout: None,
            });
        }
        let hit = cached.as_mut().expect("shaped input");
        let layout = &hit.layout;
        let y = rect.y0
            + if self.multiline {
                f64::from(style.padding.top)
            } else {
                shaped.center_offset(rect.height() as f32)
            };
        let visual = presentation
            .is_none()
            .then(|| self.buffer.visual_selection())
            .flatten();
        let caret = visual
            .as_ref()
            .and_then(|(_, [upstream, _])| {
                hit.carets().caret_rect(VisualCaret {
                    byte: head,
                    upstream: *upstream,
                })
            })
            .or_else(|| layout.caret_rect(head))
            .map_or(Rect::ZERO, |[left, top, right, bottom]| {
                Rect::new(left.into(), top.into(), right.into(), bottom.into())
            });
        let horizontal_scroll = if self.multiline {
            0.
        } else {
            (caret.x1 - inner_width).max(0.)
        };
        let x = x0 - horizontal_scroll;
        let caret = if caret.y1 > caret.y0 {
            Rect::new(x + caret.x0, y + caret.y0, x + caret.x1, y + caret.y1)
        } else {
            let height = f64::from(self.font_size).min(rect.height());
            let top = if self.multiline {
                y
            } else {
                rect.center().y - height * 0.5
            };
            Rect::new(x, top, x + 1., top + height)
        };
        let focused = cx.focused() && !style.disabled;
        let caret_width = 1. / cx.device_scale();
        if visible {
            if style.opacity < 1. {
                scene.push_opacity_layer(style.opacity);
            }
            scene.push_clip(&Rect::new(x0, rect.y0, x0 + inner_width, rect.y1));
            if focused {
                let logical = head.min(anchor)..head.max(anchor);
                let ranges = visual
                    .as_ref()
                    .map_or(std::slice::from_ref(&logical), |(ranges, _)| ranges);
                for range in ranges.iter().filter(|range| !range.is_empty()) {
                    for [left, top, right, bottom] in layout.selection_rects(range.clone()) {
                        scene.fill_transformed(
                            Affine::translate((x, y)),
                            resolve_color(cx.theme(), Color::Selection),
                            &Rect::new(left.into(), top.into(), right.into(), bottom.into()),
                        );
                    }
                }
            }
            let transform = Affine::translate((x, y));
            if focused && !secret && self.is_composing() && !self.preedit_spans.is_empty() {
                let (head, anchor) = self.buffer.selection_bytes();
                let start = head.min(anchor);
                let accent = resolve_color(cx.theme(), Color::Accent);
                for span in &self.preedit_spans {
                    for [left, top, right, bottom] in
                        layout.selection_rects(start + span.range.start..start + span.range.end)
                    {
                        span.style.paint(
                            scene,
                            Rect::new(left.into(), top.into(), right.into(), bottom.into()),
                            transform,
                            accent,
                        );
                    }
                }
            }
            shaped.draw(cx.text(), scene, transform);
            if focused {
                let caret_x = caret.x0 + caret_width * 0.5;
                let caret_line = Line::new((caret_x, caret.y0), (caret_x, caret.y1));
                scene.stroke_shape(
                    &Stroke::new(caret_width),
                    resolve_color(cx.theme(), Color::Accent),
                    &caret_line,
                );
            }
            scene.pop_layer();
            if style.opacity < 1. {
                scene.pop_layer();
            }
        }
        // Geometry is still needed for hit testing, IME and accessibility.
        if focused {
            let caret_area = [
                caret.x0 as f32,
                caret.y0 as f32,
                (caret.x0 + caret_width) as f32,
                caret.y1 as f32,
            ];
            if secret {
                self.password_caret.set(Some(caret_area));
            } else {
                self.buffer
                    .set_host_caret_box(self.buffer.revision(), Some(caret_area));
            }
        }
        let viewport_height = rect.height() as f32;
        if hit.offset != [x, y] || hit.viewport_height != viewport_height {
            hit.offset = [x, y];
            hit.viewport_height = viewport_height;
            hit.semantic_layout = None;
        }
        if self.buffer.is_empty() && presentation.is_none() {
            *cached = None;
        }
    }
}

fn same_layout(left: &ParagraphLayout, right: &ParagraphLayout) -> bool {
    match (left, right) {
        (ParagraphLayout::Native(left), ParagraphLayout::Native(right)) => Rc::ptr_eq(left, right),
        (ParagraphLayout::Parley(left), ParagraphLayout::Parley(right)) => Arc::ptr_eq(left, right),
        _ => false,
    }
}

impl InputLayout {
    pub(super) fn vertical_edit(
        &self,
        buffer: &plico::TextBuffer,
        goal: Option<f32>,
        key: &str,
        extend: bool,
        viewport_height: f32,
    ) -> Option<(plico::InputEdit, f32)> {
        use plico::InputEdit;

        if self.revision != buffer.value_revision() {
            return None;
        }
        let (head, _) = buffer.selection_bytes();
        let upstream = buffer
            .visual_selection()
            .is_some_and(|(_, affinity)| affinity[0]);
        let [caret_x, top, _, bottom] = self.carets().caret_rect(VisualCaret {
            byte: head,
            upstream,
        })?;
        let x = goal.unwrap_or(caret_x);
        let height = (bottom - top).max(1.);
        let lines = if matches!(key, "PageUp" | "PageDown") {
            ((viewport_height / height).floor() - 1.).max(1.)
        } else {
            1.
        };
        let direction = if matches!(key, "ArrowDown" | "PageDown") {
            1.
        } else {
            -1.
        };
        let y = (top + bottom) * 0.5 + direction * lines * height;
        let edit = if y < 0. {
            InputEdit::Home(extend)
        } else if y > self.height() {
            InputEdit::End(extend)
        } else {
            InputEdit::Select(self.layout.hit_test(x, y), extend)
        };
        Some((edit, x))
    }

    pub(super) fn semantic_runs(
        &mut self,
        value: &str,
        runs: &[SemanticTextRun],
        template: &SemanticTextRun,
    ) -> Vec<SemanticTextLayout> {
        // IME preedit and placeholder glyphs are not part of the committed document.
        if self.text.as_ref() != value {
            return Vec::new();
        }
        if let Some(cached) = &self.semantic_layout
            && cached.template == *template
        {
            return cached.visible.clone();
        }
        let [x, y] = self.offset.map(|position| position as f32);
        let mut characters = BTreeMap::new();
        self.layout.visit_visible_characters(
            value,
            -y..self.viewport_height - y,
            |byte, [left, top, right, bottom], rtl| {
                characters.insert(
                    byte,
                    TextCharacterGeometry {
                        line: top.to_bits() as usize,
                        bounds: [left + x, top + y, right + x, bottom + y],
                        rtl,
                    },
                );
            },
        );
        let visible = positioned_text_runs(runs, template, &characters);
        self.semantic_layout = Some(Box::new(SemanticLayout {
            template: template.clone(),
            visible: visible.clone(),
        }));
        visible
    }

    pub(super) fn carets(&self) -> &VisualCarets {
        self.visual
            .get_or_init(|| VisualCarets::new(&self.layout, &self.text))
    }

    pub(super) fn height(&self) -> f32 {
        self.layout.size()[1]
    }

    pub(super) fn hit_local(&self, x: f32, y: f32) -> VisualCaret {
        let byte = self.layout.hit_test(x, y);
        let distance = |upstream| {
            self.carets()
                .caret_rect(VisualCaret { byte, upstream })
                .map_or(f32::INFINITY, |r| {
                    let dy = (y - r[3]).max(r[1] - y).max(0.);
                    (r[0] - x).powi(2) + dy.powi(2)
                })
        };
        VisualCaret {
            byte,
            upstream: distance(true) < distance(false),
        }
    }

    pub(super) fn hit(&self, x: f64, y: f64) -> VisualCaret {
        self.hit_local((x - self.offset[0]) as f32, (y - self.offset[1]) as f32)
    }
}

pub(super) fn utf16_bytes(text: &str, range: &std::ops::Range<usize>) -> (usize, usize) {
    let at = |mut units: usize| {
        text.char_indices()
            .find_map(|(i, ch)| {
                if units < ch.len_utf16() {
                    return Some(i);
                }
                units -= ch.len_utf16();
                None
            })
            .unwrap_or(text.len())
    };
    (at(range.start), at(range.end))
}

impl InputLayout {
    pub(super) fn units_at(&self, p: plico_renderer::Point) -> Option<usize> {
        Some(
            self.text
                .get(..self.hit(p.x, p.y).byte)?
                .encode_utf16()
                .count(),
        )
    }
    pub(super) fn bounds_for_range(
        &self,
        range: std::ops::Range<usize>,
    ) -> Option<plico::ImeRangeResult<[f32; 4]>> {
        let (start, end) = utf16_bytes(&self.text, &range);
        let mut rect = self.carets().caret_rect(VisualCaret {
            byte: start,
            upstream: false,
        })?;
        let mut last = start;
        if start < end {
            // NSTextInputClient returns only the first visual line.
            for (delta, ch) in self.text.get(start..end)?.char_indices() {
                let next = start + delta + ch.len_utf8();
                let Some(r) = self.carets().caret_rect(VisualCaret {
                    byte: next,
                    upstream: true,
                }) else {
                    continue;
                };
                if r[1] >= rect[3] || r[3] <= rect[1] {
                    break;
                }
                rect[0] = rect[0].min(r[0]);
                rect[2] = rect[2].max(r[2]);
                last = next;
            }
        }
        for (i, v) in rect.iter_mut().enumerate() {
            *v += self.offset[i % 2] as f32;
        }
        let a = self.text[..start].encode_utf16().count();
        Some(plico::ImeRangeResult {
            value: rect,
            actual_range: Some(a..a + self.text[start..last].encode_utf16().count()),
        })
    }
}
