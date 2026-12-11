//! Editor text, selection and caret using the renderer's shared shaping cache.

use std::{cell::OnceCell, collections::BTreeMap, rc::Rc, sync::Arc};

use kurbo::{Affine, Line, Rect, Stroke};
use plico_renderer::{
    Scene,
    paragraph::{ParagraphLayout, ParagraphRequest, VisualCaret, VisualCarets},
    platform::accessibility::{
        SemanticTextLayout, SemanticTextRun, TextCharacterGeometry, positioned_text_runs,
    },
    style::{Paint, TextAlign},
    text::{brush_for_color, layout_text_styled, single_line_text_metrics},
};

use super::TextInputWidget;
use crate::{Color, PaintCx, style::resolve_color};

pub(super) struct InputLayout {
    pub(super) revision: u64,
    layout: ParagraphLayout,
    native_request: Option<Arc<ParagraphRequest>>,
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
        if !self.validation_error.is_empty() {
            style.border_width = style.border_width.max(1.);
            style.border_color = Some(Color::Danger);
        } else if style.border_color.is_none() && style.border_width > 0. {
            style.border_color = Some(if cx.focused() {
                Color::Accent
            } else {
                Color::Border
            });
        }
        let visible = style.opacity > 0.;
        if visible {
            cx.paint_box(scene, &style);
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
        let (layout, native_request) = shape(
            cx.text(),
            secret && self.password_visible,
            content.clone(),
            self.font_size,
            foreground,
            width,
        );
        let revision = self.buffer.value_revision();
        let mut cached = self.hit_layout.borrow_mut();
        if cached
            .as_ref()
            .is_none_or(|hit| hit.revision != revision || !same_layout(&hit.layout, &layout))
        {
            *cached = Some(InputLayout {
                revision,
                layout,
                native_request,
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
                match layout {
                    ParagraphLayout::Parley(layout) => {
                        single_line_text_metrics(layout, rect.height() as f32)
                            .map_or(0., |metrics| f64::from(metrics.line_box[1]))
                    }
                    ParagraphLayout::Native(_) => {
                        ((rect.height() - f64::from(hit.height())) * 0.5).max(0.)
                    }
                }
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
            scene.push_clip_layer(
                Affine::IDENTITY,
                &Rect::new(x0, rect.y0, x0 + inner_width, rect.y1),
            );
            if focused {
                let logical = head.min(anchor)..head.max(anchor);
                let ranges = visual
                    .as_ref()
                    .map_or(std::slice::from_ref(&logical), |(ranges, _)| ranges);
                for range in ranges.iter().filter(|range| !range.is_empty()) {
                    for [left, top, right, bottom] in layout.selection_rects(range.clone()) {
                        scene.fill(
                            peniko::Fill::NonZero,
                            Affine::translate((x, y)),
                            resolve_color(cx.theme(), Color::Selection),
                            None,
                            &Rect::new(left.into(), top.into(), right.into(), bottom.into()),
                        );
                    }
                }
            }
            let transform = Affine::translate((x, y));
            match layout {
                ParagraphLayout::Native(_) => scene.draw_paragraph(
                    hit.native_request.clone().expect("native input request"),
                    transform,
                ),
                ParagraphLayout::Parley(layout) => {
                    let glyph_scene = cx.text().glyph_scene(layout);
                    scene.append_cached_scene((*glyph_scene).clone(), transform);
                }
            }
            if focused {
                let caret_x = caret.x0 + caret_width * 0.5;
                let caret_line = Line::new((caret_x, caret.y0), (caret_x, caret.y1));
                scene.stroke(
                    &Stroke::new(caret_width),
                    Affine::IDENTITY,
                    resolve_color(cx.theme(), Color::Accent),
                    None,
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

fn shape(
    text: &mut plico_renderer::TextContext,
    revealed_password: bool,
    content: Arc<str>,
    size: f32,
    color: peniko::Color,
    width: Option<f32>,
) -> (ParagraphLayout, Option<Arc<ParagraphRequest>>) {
    // Canvas2D provides text ink, but its prefix widths do not expose the
    // visual ordering of bidi graphemes. Use the Web host's Parley fallback.
    if !revealed_password
        && !cfg!(target_arch = "wasm32")
        && text.has_native_editing()
        && let Some(request) = text.paragraph_request(
            &Paint {
                text: Some(content.clone()),
                text_color: color,
                font_size: size,
                font_weight: 400.,
                wrap_text: width.is_some(),
                ..Default::default()
            },
            width,
        )
    {
        let request = Arc::new(request);
        if let Some(native) = text.native_paragraph(request.clone())
            && native.caret_rect(0).is_some()
        {
            return (ParagraphLayout::Native(native), Some(request));
        }
    }
    let layout = layout_text_styled(
        text,
        content,
        size,
        400.,
        false,
        None,
        TextAlign::Start,
        brush_for_color(color),
        Arc::from([]),
        None,
        width,
    );
    (ParagraphLayout::Parley(layout), None)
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
