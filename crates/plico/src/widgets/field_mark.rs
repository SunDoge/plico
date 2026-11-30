//! Clear and remove marks from MyGO ui/combobox.go (see third_party/mygo-LICENSE).
use crate::{Color, UiContext};

pub(super) fn draw_cross(cx: &mut UiContext, size: f32, color: Color, stroke: f64) {
    let inset = f64::from(size) * 0.3;
    let end = f64::from(size) - inset;
    let mut cross = crate::drawing::BezPath::new();
    cross.move_to((inset, inset));
    cross.line_to((end, end));
    cross.move_to((end, inset));
    cross.line_to((inset, end));
    let mut drawing = crate::drawing::Drawing::default();
    drawing.stroke(cross, color, stroke);
    cx.draw(drawing);
}
