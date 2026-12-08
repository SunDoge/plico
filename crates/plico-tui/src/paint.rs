use plico_tree::{NodeId, Tree, widgets::FlexWidget};
use ratatui::{
    buffer::Buffer,
    layout::Rect,
    style::{Color, Style},
};

use crate::{Widgets, text::Text};

pub(super) fn draw(
    tree: &Tree,
    id: NodeId,
    viewport: Rect,
    buffer: &mut Buffer,
    widgets: &mut Widgets<'_>,
) {
    if let Some(bounds) = tree.visible_rect_of(id) {
        let left = bounds.x0.round() as u16;
        let top = bounds.y0.round() as u16;
        let right = bounds.x1.round() as u16;
        let bottom = bounds.y1.round() as u16;
        let area = Rect::new(
            viewport.x + left,
            viewport.y + top,
            right - left,
            bottom - top,
        );
        if !area.is_empty() {
            if let Some(widget) = tree.mounted_widget(id) {
                if let Some(background) = widget
                    .as_any()
                    .downcast_ref::<FlexWidget>()
                    .and_then(|flex| flex.box_style().background)
                {
                    buffer.set_style(area, Style::default().bg(ink(*tree.theme(), background)));
                }
                if let Some(text) = widget.as_any().downcast_ref::<Text>() {
                    text.draw(*tree.theme(), area, buffer);
                }
            }
            if let Some(paint) = widgets.painters.remove(&id) {
                if widgets.focusable.contains(&id) {
                    widgets.visible_focus.push(id);
                }
                paint(area, buffer);
            }
        }
    }
    for child in tree.mounted_children(id) {
        draw(tree, child, viewport, buffer, widgets);
    }
}

pub(super) fn ink(theme: plico::Theme, color: plico::Color) -> Color {
    let [_, red, green, blue] = theme.resolve(color).to_be_bytes();
    Color::Rgb(red, green, blue)
}
