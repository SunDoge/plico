// Paragraph backgrounds, list markers, selections and attachments follow
// MyGO ui/richtext/paint.go. Glyphs and their decorations come from Parley.
use super::{
    RichTextEditor, Shaped, View,
    layout::{NumberedMarker, padding, quote_bar_x},
    ordered,
};
use crate::richtext::{ListKind, ParagraphStyle, Text};
use kurbo::{Affine, BezPath, Rect, RoundedRect};
use parley::Affinity;
use peniko::{Color, Fill};
use plico_renderer::{PaintContext, Point, text::layout_text};
use std::ops::Range;

impl RichTextEditor {
    pub(super) fn paint_document(&self, cx: &mut PaintContext<'_>, view: &View) {
        let bounds = Rect::new(0., 0., f64::from(self.size[0]), f64::from(self.size[1]));
        cx.scene_mut().push_clip_layer(Affine::IDENTITY, &bounds);
        fill(cx, bounds, color(self.theme.surface));
        let selected = ordered(view.selection);
        // Include AA around the clip and the one-pixel IME underline.
        let margin = 1. + 2. / cx.device_scale();

        let visible = self.visible.clone();
        let paragraphs = view.text.paragraph_ranges_in(visible.clone());
        let measured = self.measured.range(visible);
        for (((&index, measured), (range, content)), &top) in
            measured.zip(paragraphs).zip(&self.visible_tops)
        {
            let style = &content.style;
            let paragraph = measured.shaped.as_ref().unwrap();
            let x = f64::from(paragraph.left);
            let y = f64::from(self.vertical_origin_at(top, paragraph));
            let selection_viewport = -y - margin..bounds.y1 - y + margin;
            let top = y - f64::from(paragraph.above);
            let height = f64::from(paragraph.height);
            let [pad, _] = padding(self.theme);
            let font = f32::from(self.theme.metrics.font_size);
            if style.code_block {
                fill(
                    cx,
                    RoundedRect::from_rect(
                        Rect::new(
                            x - f64::from(font * 0.7),
                            top,
                            f64::from(self.size[0] - pad),
                            top + height,
                        ),
                        f64::from(font * 0.3),
                    ),
                    color(self.theme.foreground).with_alpha(0.07),
                );
            }
            if style.quote {
                for bar in 0..style.quote_depth.max(1) {
                    let x = f64::from(pad + quote_bar_x(style, font, bar));
                    fill(
                        cx,
                        Rect::new(x, top, x + 3., top + height),
                        color(self.theme.border),
                    );
                }
            }
            self.paint_marker(cx, &view.text, index, style, paragraph, y);
            for (range, tint, code) in paragraph.selection_lines.visible_spans(
                &paragraph.layout,
                &paragraph.backgrounds,
                &selection_viewport,
                |(range, ..)| range,
            ) {
                paragraph.selection_lines.geometry_in(
                    &paragraph.layout,
                    range.clone(),
                    selection_viewport.clone(),
                    |rect| {
                        let rect = rect + kurbo::Vec2::new(x, y);
                        if *code {
                            fill(
                                cx,
                                RoundedRect::from_rect(rect.inflate(2., 0.), 3.),
                                color(*tint).with_alpha(0.07),
                            );
                        } else {
                            fill(cx, rect, color(*tint));
                        }
                    },
                );
            }
            let Range { start, end } = range;
            let local_byte = |rune: usize| {
                if rune >= end {
                    paragraph.text_len()
                } else {
                    paragraph.byte_at(rune.saturating_sub(start))
                }
            };
            if self.focused && !selected.is_empty() && selected.start <= end && selected.end > start
            {
                paragraph.selection_lines.geometry_in(
                    &paragraph.layout,
                    local_byte(selected.start)..local_byte(selected.end),
                    selection_viewport.clone(),
                    |rect| {
                        fill(
                            cx,
                            rect + kurbo::Vec2::new(x, y),
                            color(self.theme.selection),
                        );
                    },
                );
                if selected.end > end && index + 1 < view.text.paragraph_count() {
                    let caret = paragraph
                        .cursor(end - start, Affinity::Upstream)
                        .geometry(&paragraph.layout, 1.);
                    fill(
                        cx,
                        Rect::new(x + caret.x0, y + caret.y0, x + caret.x0 + 5., y + caret.y1),
                        color(self.theme.selection),
                    );
                }
            }

            if let Some(marked) = &view.marked
                && marked.start < end
                && marked.end > start
            {
                use plico_renderer::preedit::PreeditStyle;
                let mut decorate = |range: Range<usize>, style: PreeditStyle| {
                    paragraph.selection_lines.geometry_in(
                        &paragraph.layout,
                        local_byte(range.start)..local_byte(range.end),
                        selection_viewport.clone(),
                        |rect| {
                            style.paint(
                                cx.scene_mut(),
                                rect,
                                Affine::translate((x, y)),
                                color(self.theme.accent),
                            )
                        },
                    );
                };
                if self.composition.decorations.is_empty() {
                    decorate(marked.clone(), PreeditStyle::Default);
                } else {
                    for (range, style) in &self.composition.decorations {
                        decorate(marked.start + range.start..marked.start + range.end, *style);
                    }
                }
            }
            cx.draw_text_layout_in_viewport(&paragraph.layout, [x, y]);
            for object in paragraph.attachment_windows.candidates(
                &paragraph.positioned_attachments,
                y,
                bounds.y0,
                bounds.y1,
            ) {
                let x0 = x + f64::from(object.x);
                let y0 = y + f64::from(object.y);
                let x1 = x0 + f64::from(object.width);
                let y1 = y0 + f64::from(object.height);
                // Keep the partially visible edge boxes and let the clip trim them.
                if x1 < bounds.x0 || x0 > bounds.x1 || y1 < bounds.y0 || y0 > bounds.y1 {
                    continue;
                }
                let attachment = &paragraph.attachments[object.id as usize];
                if let Some(image) = attachment
                    .image
                    .as_deref()
                    .or_else(|| self.images.get(&attachment.url))
                {
                    cx.draw_raster_image_in(image, [x0, y0, x1, y1]);
                } else {
                    let rect = Rect::new(x0, y0, x1, y1);
                    fill(
                        cx,
                        RoundedRect::from_rect(rect, 4.),
                        color(self.theme.control),
                    );
                    if !attachment.name.is_empty() {
                        let label = layout_text(
                            cx.text(),
                            &attachment.name,
                            font.min(object.height * 0.65),
                        );
                        cx.scene_mut().push_clip_layer(Affine::IDENTITY, &rect);
                        cx.draw_text_layout(
                            &label,
                            [
                                x0 + 4.,
                                y0 + (f64::from(object.height) - f64::from(label.height())) * 0.5,
                            ],
                        );
                        cx.scene_mut().pop_layer();
                    }
                }
            }
        }
        if let Some([x0, y0, x1, y1]) = self.caret
            && !self.read_only
            && view.selection[0] == view.selection[1]
        {
            fill(
                cx,
                Rect::new(f64::from(x0), f64::from(y0), f64::from(x1), f64::from(y1)),
                color(self.theme.accent),
            );
        }
        cx.scene_mut().pop_layer();
    }

    fn paint_marker(
        &self,
        cx: &mut PaintContext<'_>,
        text: &Text,
        index: usize,
        style: &ParagraphStyle,
        paragraph: &Shaped,
        y: f64,
    ) {
        let font = f32::from(self.theme.metrics.font_size);
        let x = f64::from(paragraph.left - font * 1.7);
        let ink = color(self.theme.foreground);
        let size = f64::from(font);
        match style.list {
            ListKind::None => {}
            ListKind::Bullets => {
                let r = (size * 0.13).max(1.5);
                fill(
                    cx,
                    kurbo::Circle::new((x + size * 0.55, y + size * 0.68), r),
                    ink,
                );
            }
            ListKind::Numbers => {
                let mut marker = paragraph.numbered_marker.borrow_mut();
                // The shaped paragraph is invalidated on font or theme changes.
                // It can survive a splice that changes its ordinal.
                if marker
                    .as_ref()
                    .is_none_or(|marker| marker.text_epoch != self.shown_epoch)
                {
                    let ordinal = text.list_number(index, style.indent);
                    if let Some(marker) = marker.as_mut()
                        && marker.ordinal == ordinal
                    {
                        marker.text_epoch = self.shown_epoch;
                    } else {
                        let label = plico_renderer::text::layout_text_styled(
                            cx.text(),
                            format!("{ordinal}.").into(),
                            font,
                            400.,
                            false,
                            None,
                            plico_renderer::style::TextAlign::Start,
                            super::layout::rgba(self.theme.foreground),
                            [].into(),
                            None,
                            None,
                        );
                        *marker = Some(NumberedMarker {
                            text_epoch: self.shown_epoch,
                            ordinal,
                            label,
                        });
                    }
                }
                let label = &marker.as_ref().unwrap().label;
                cx.draw_text_layout(
                    label,
                    [
                        f64::from(paragraph.left) - f64::from(label.width()) - size * 0.45,
                        y,
                    ],
                );
            }
            ListKind::Tasks => {
                let rect = task_box(paragraph, y, font);
                let outline = RoundedRect::from_rect(rect, 3.);
                let accent = color(self.theme.accent);
                if style.checked {
                    fill(cx, outline, accent);
                    let mut check = BezPath::new();
                    check.move_to((rect.x0 + size * 0.17, rect.y0 + size * 0.46));
                    check.line_to((rect.x0 + size * 0.35, rect.y0 + size * 0.62));
                    check.line_to((rect.x0 + size * 0.69, rect.y0 + size * 0.26));
                    cx.scene_mut().stroke(
                        &kurbo::Stroke::new(1.5),
                        Affine::IDENTITY,
                        color(self.theme.on_accent),
                        None,
                        &check,
                    );
                } else {
                    cx.scene_mut().stroke(
                        &kurbo::Stroke::new(1.),
                        Affine::IDENTITY,
                        accent,
                        None,
                        &outline,
                    );
                }
            }
        }
    }

    pub(super) fn task_at(&self, point: Point, index: usize) -> Option<usize> {
        let text = self.shown.as_ref()?;
        let ParagraphStyle {
            list: ListKind::Tasks,
            ..
        } = text.paragraph(index)?.style
        else {
            return None;
        };
        let paragraph = self.shaped(index)?;
        let top = f64::from(self.vertical_origin(index, paragraph));
        task_box(paragraph, top, f32::from(self.theme.metrics.font_size))
            .contains(kurbo::Point::new(point.x, point.y))
            .then(|| text.leaf_at(index).0)
    }

    pub(super) fn link_at(&self, point: Point) -> Option<&str> {
        if !self.composition.text.is_empty() {
            return None;
        }
        let (index, paragraph) = self.paragraph_at_y(point.y)?;
        let local = kurbo::Point::new(
            point.x - f64::from(paragraph.left),
            point.y - f64::from(self.vertical_origin(index, paragraph)),
        );
        link_at_local(paragraph, local)
    }
}

fn link_at_local(paragraph: &Shaped, point: kurbo::Point) -> Option<&str> {
    // Like MyGO's linkAt, narrow the logical range before checking the
    // actual hit rectangles. Caret affinity alone cannot identify a link.
    let links = paragraph.selection_lines.visible_spans(
        &paragraph.layout,
        &paragraph.links,
        &(point.y..point.y),
        |(range, _)| range,
    );
    link_at_spans(paragraph, links, point)
}

fn link_at_spans<'a>(
    paragraph: &Shaped,
    links: &'a [(Range<usize>, String)],
    point: kurbo::Point,
) -> Option<&'a str> {
    links.iter().find_map(|(range, url)| {
        let mut inside = false;
        paragraph.selection_lines.geometry_in(
            &paragraph.layout,
            range.clone(),
            point.y..point.y,
            |rect| inside |= rect.contains(point),
        );
        inside.then_some(url.as_str())
    })
}

#[cfg(test)]
#[path = "paint/link_tests.rs"]
mod link_tests;

fn task_box(paragraph: &Shaped, y: f64, font: f32) -> Rect {
    let size = f64::from(font);
    let x = f64::from(paragraph.left) - size * 1.4;
    let y = y + size * 0.23;
    Rect::new(x, y, x + size * 0.87, y + size * 0.87)
}

fn color(rgb: u32) -> Color {
    let [r, g, b, _] = super::layout::rgba(rgb);
    Color::from_rgb8(r, g, b)
}

fn fill(cx: &mut PaintContext<'_>, shape: impl kurbo::Shape, color: Color) {
    cx.scene_mut()
        .fill(Fill::NonZero, Affine::IDENTITY, color, None, &shape);
}
