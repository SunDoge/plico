use plico_renderer::SemanticRole;
use plico_tree::{TreeTester, prelude::*};

#[track_caller]
pub fn assert_highlight<V: TreeView>(ui: &mut TreeTester<V>, role: SemanticRole, label: &str) {
    use kurbo::{Point, Rect, Shape};
    use peniko::Brush;
    use plico_renderer::PaintCommand;
    use plico_tree::style::resolve_color;
    use std::time::Duration;

    ui.advance(Duration::from_millis(350));
    let node = ui.node(role, label);
    let [left, top, right, bottom] = node.bounds.map(f64::from);
    let row = Rect::new(left, top, right, bottom);
    let theme = ui.source.tree.theme();
    let accent = resolve_color(theme, Color::Accent);
    let ink = resolve_color(theme, Color::OnAccent);
    assert!(theme.contrast_ratio(Color::Accent, Color::OnAccent) >= 4.5);
    let scene = ui.scene.flattened();
    assert!(scene.commands.iter().any(|command| {
        matches!(command, PaintCommand::Fill { brush: Brush::Solid(color), shape, transform, .. }
            if *color == accent && transform.transform_rect_bbox(shape.bounding_box()).contains(row.center()))
    }));
    assert!(scene.commands.iter().any(|command| match command {
        PaintCommand::Paragraph { request, .. } => {
            request.text.as_ref() == label && request.color == ink.to_rgba8().to_u8_array()
        }
        PaintCommand::GlyphRun {
            brush: Brush::Solid(color),
            transform,
            glyphs,
            ..
        } => {
            *color == ink
                && glyphs.first().is_some_and(|glyph| {
                    row.contains(*transform * Point::new(f64::from(glyph.x), f64::from(glyph.y)))
                })
        }
        _ => false,
    }));
}
