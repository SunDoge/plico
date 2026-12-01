// Paragraph backgrounds, list markers, selections and attachments follow
// MyGO ui/richtext/paint.go. Glyphs and their decorations come from Parley.
use super::{
    RichTextEditor, Shaped, View,
    layout::{byte_at, padding, quote_bar_x},
    ordered,
};
use crate::richtext::{ListKind, ParagraphStyle, Text};
use kurbo::{Affine, BezPath, Rect, RoundedRect};
use parley::{Affinity, PositionedLayoutItem, Selection};
use peniko::{Color, Fill};
use plico_renderer::{PaintContext, PaintScene, Point, text::layout_text};

impl RichTextEditor {
    pub(super) fn paint_document(&self, cx: &mut PaintContext<'_>, view: &View) {
        let bounds = Rect::new(0., 0., f64::from(self.size[0]), f64::from(self.size[1]));
        cx.scene_mut().push_clip_layer(Affine::IDENTITY, &bounds);
        fill(cx, bounds, color(self.theme.surface));

        for index in self.visible.clone() {
            let style = &view.text.paragraph(index).unwrap().style;
            let paragraph = self.shaped(index).unwrap();
            let x = f64::from(paragraph.left);
            let y = f64::from(self.vertical_origin(index, paragraph));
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
            self.paint_marker(cx, &view.text, index, paragraph, y, font);
            for (range, tint, code) in &paragraph.backgrounds {
                for (rect, _) in selection_geometry(paragraph, range.start, range.end) {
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
                }
            }
            let start = view.text.leaf_at(index).0;
            let end = start + paragraph.text.chars().count();
            let selected = ordered(view.selection);
            if self.focused && !selected.is_empty() && selected.start <= end && selected.end > start
            {
                let a = byte_at(&paragraph.text, selected.start.saturating_sub(start));
                let b = byte_at(&paragraph.text, selected.end.saturating_sub(start));
                for (rect, _) in selection_geometry(paragraph, a, b) {
                    fill(
                        cx,
                        rect + kurbo::Vec2::new(x, y),
                        color(self.theme.selection),
                    );
                }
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

            cx.draw_text_layout(&paragraph.layout, [x, y]);
            for object in paragraph
                .layout
                .lines()
                .flat_map(|line| line.items())
                .filter_map(|item| {
                    if let PositionedLayoutItem::InlineBox(object) = item {
                        Some(object)
                    } else {
                        None
                    }
                })
            {
                let attachment = &paragraph.attachments[object.id as usize];
                let x0 = x + f64::from(object.x);
                let y0 = y + f64::from(object.y);
                let x1 = x0 + f64::from(object.width);
                let y1 = y0 + f64::from(object.height);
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
            if let Some(marked) = &view.marked
                && marked.start < end
                && marked.end > start
            {
                let a = byte_at(&paragraph.text, marked.start.saturating_sub(start));
                let b = byte_at(&paragraph.text, marked.end.saturating_sub(start));
                for (rect, _) in selection_geometry(paragraph, a, b) {
                    fill(
                        cx,
                        Rect::new(x + rect.x0, y + rect.y1 - 1., x + rect.x1, y + rect.y1),
                        color(self.theme.accent),
                    );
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
        paragraph: &Shaped,
        y: f64,
        font: f32,
    ) {
        let style = &text.paragraph(index).unwrap().style;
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
                let mut ordinal = 1;
                for previous in (0..index).rev() {
                    let previous = &text.paragraph(previous).unwrap().style;
                    if previous.list != ListKind::Numbers || previous.indent < style.indent {
                        break;
                    }
                    ordinal += usize::from(previous.indent == style.indent);
                }
                let font = self.theme.metrics.font_size as f32;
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
                cx.draw_text_layout(
                    &label,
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
        let (_, index, _) = self.hit(point)?;
        let paragraph = self.shaped(index)?;
        let local = kurbo::Point::new(
            point.x - f64::from(paragraph.left),
            point.y - f64::from(self.vertical_origin(index, paragraph)),
        );
        paragraph.links.iter().find_map(|(range, url)| {
            selection_geometry(paragraph, range.start, range.end)
                .any(|(rect, _)| rect.contains(local))
                .then_some(url.as_str())
        })
    }
}

fn task_box(paragraph: &Shaped, y: f64, font: f32) -> Rect {
    let size = f64::from(font);
    let x = f64::from(paragraph.left) - size * 1.4;
    let y = y + size * 0.23;
    Rect::new(x, y, x + size * 0.87, y + size * 0.87)
}

fn selection_geometry(
    paragraph: &Shaped,
    start: usize,
    end: usize,
) -> impl Iterator<Item = (Rect, usize)> + use<> {
    let layout = &paragraph.layout;
    Selection::new(
        parley::Cursor::from_byte_index(layout, start, Affinity::Downstream),
        parley::Cursor::from_byte_index(layout, end, Affinity::Upstream),
    )
    .geometry(layout)
    .into_iter()
    .map(|(rect, line)| (Rect::new(rect.x0, rect.y0, rect.x1, rect.y1), line))
}

fn color(rgb: u32) -> Color {
    let [r, g, b, _] = super::layout::rgba(rgb);
    Color::from_rgb8(r, g, b)
}

fn fill(cx: &mut PaintContext<'_>, shape: impl kurbo::Shape, color: Color) {
    cx.scene_mut()
        .fill(Fill::NonZero, Affine::IDENTITY, color, None, &shape);
}
