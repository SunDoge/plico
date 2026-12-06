//! Editor text, selection and caret using the renderer's shared shaping cache.

use std::sync::Arc;

use kurbo::{Affine, Line, Rect, Stroke};
use parley::{Affinity, Cursor, Selection};
use plico_renderer::{
    Scene,
    style::TextAlign,
    text::{brush_for_color, layout_text_styled, single_line_text_metrics},
};

use super::TextInputWidget;
use crate::{Color, PaintCx, style::resolve_color};

pub(super) struct InputLayout {
    pub(super) revision: u64,
    pub(super) layout: Arc<parley::Layout<[u8; 4]>>,
    pub(super) offset: [f64; 2],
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
        cx.paint_box(scene, &style);

        let presentation = self.is_composing().then(|| self.buffer.presentation());
        let (content, color) = if let Some(presentation) = &presentation {
            (Arc::from(presentation.text.as_str()), Color::Foreground)
        } else if self.value.is_empty() {
            (Arc::from(self.placeholder.as_str()), Color::Muted)
        } else {
            (self.cached_arc.clone(), Color::Foreground)
        };
        let (head, anchor) = presentation.as_ref().map_or_else(
            || self.buffer.selection_bytes(),
            |presentation| (presentation.head, presentation.anchor),
        );
        let rect = cx.rect();
        let x0 = rect.x0 + f64::from(style.padding.left);
        let inner_width =
            (rect.width() - f64::from(style.padding.left + style.padding.right)).max(0.);
        let rgba = brush_for_color(resolve_color(cx.theme(), color));
        let layout = layout_text_styled(
            cx.text(),
            content,
            self.font_size,
            400.,
            false,
            None,
            TextAlign::Start,
            rgba,
            Arc::from([]),
            None,
            self.multiline.then_some(inner_width as f32),
        );
        let y = rect.y0
            + if self.multiline {
                f64::from(style.padding.top)
            } else {
                single_line_text_metrics(&layout, rect.height() as f32)
                    .map_or(0., |metrics| f64::from(metrics.line_box[1]))
            };
        let cursor = Cursor::from_byte_index(&layout, head, Affinity::Downstream);
        let caret = cursor.geometry(&layout, 1.);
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
        scene.push_clip_layer(
            Affine::IDENTITY,
            &Rect::new(x0, rect.y0, x0 + inner_width, rect.y1),
        );
        if cx.focused() && !style.disabled && head != anchor {
            let start = Cursor::from_byte_index(&layout, head.min(anchor), Affinity::Downstream);
            let end = Cursor::from_byte_index(&layout, head.max(anchor), Affinity::Upstream);
            for (selection, _) in Selection::new(start, end).geometry(&layout) {
                scene.fill(
                    peniko::Fill::NonZero,
                    Affine::translate((x, y)),
                    resolve_color(cx.theme(), Color::Selection),
                    None,
                    &Rect::new(selection.x0, selection.y0, selection.x1, selection.y1),
                );
            }
        }
        let glyph_scene = cx.text().glyph_scene(&layout);
        scene.append_cached_scene((*glyph_scene).clone(), Affine::translate((x, y)));
        if cx.focused() && !style.disabled {
            let caret_x = (caret.x0 + caret.x1) * 0.5;
            let caret_line = Line::new((caret_x, caret.y0), (caret_x, caret.y1));
            scene.stroke(
                &Stroke::new(1.),
                Affine::IDENTITY,
                resolve_color(cx.theme(), Color::Accent),
                None,
                &caret_line,
            );
            self.buffer.set_host_caret_box(
                self.buffer.revision(),
                Some([
                    caret.x0 as f32,
                    caret.y0 as f32,
                    caret.x1 as f32,
                    caret.y1 as f32,
                ]),
            );
        }
        *self.hit_layout.borrow_mut() = if self.value.is_empty() && presentation.is_none() {
            None
        } else {
            Some(InputLayout {
                revision: self.buffer.value_revision(),
                layout,
                offset: [x, y],
            })
        };
        scene.pop_layer();
    }
}

impl InputLayout {
    pub(super) fn hit(&self, x: f64, y: f64) -> usize {
        Cursor::from_point(
            &self.layout,
            (x - self.offset[0]) as f32,
            (y - self.offset[1]) as f32,
        )
        .index()
    }
}
