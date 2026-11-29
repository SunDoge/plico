//! MyGO ui/inspector_overlay.go at revision 74c3f26d.
mod tooltip;
use crate::{Entity, prelude::*};

type Rect = [f32; 4];

pub(super) fn show(cx: &mut UiContext, root: Entity, id: Entity) {
    let node = cx.engine.nodes.get(id).expect("inspected element");
    if node.retained_exit {
        return;
    }
    let origin = cx.presentation_bounds();
    let viewport = cx.engine.presentation_bounds(root);
    let bounds = cx.engine.presentation_bounds(id);
    let model = cx.engine.resolved_box_model(id);
    let (Some(origin), Some(viewport), Some(bounds), Some(model)) =
        (origin, viewport, bounds, model)
    else {
        return;
    };
    let [w, h] = model.border_size;
    if w <= 0. || h <= 0. {
        return;
    }
    let sx = (bounds[2] - bounds[0]) / w;
    let sy = (bounds[3] - bounds[1]) / h;
    let inset = |r: Rect, sides: [f32; 4]| {
        [
            r[0] + sides[3] * sx,
            r[1] + sides[0] * sy,
            r[2] - sides[1] * sx,
            r[3] - sides[2] * sy,
        ]
    };
    let border = [
        bounds[0] - viewport[0],
        bounds[1] - viewport[1],
        bounds[2] - viewport[0],
        bounds[3] - viewport[1],
    ];
    let margin = inset(border, model.margin.map(|v| -v));
    let padding = inset(border, model.border);
    let content = inset(padding, model.padding);
    let width = viewport[2] - viewport[0];
    let height = viewport[3] - viewport[1];
    if width <= 0.
        || height <= 0.
        || border[0] >= width
        || border[1] >= height
        || border[2] <= 0.
        || border[3] <= 0.
    {
        return;
    }
    cx.keyed("inspector-highlight", |cx| {
        column(cx)
            .absolute(viewport[0] - origin[0], viewport[1] - origin[1])
            .width(width)
            .height(height)
            .clip(true)
            .semantic_hidden(true)
            .children(|cx| {
                ring(cx, margin, border, Color::rgba(246, 178, 107, 168));
                ring(cx, border, padding, Color::rgba(255, 229, 153, 168));
                ring(cx, padding, content, Color::rgba(147, 196, 125, 140));
                fill(cx, content, Color::rgba(111, 168, 220, 168));
                tooltip::show(cx, root, id, margin, [width, height], [w, h]);
            });
    });
}

fn fill(cx: &mut UiContext, [x, y, r, b]: Rect, color: Color) {
    if r > x && b > y {
        column(cx)
            .absolute(x, y)
            .width(r - x)
            .height(b - y)
            .background(color)
            .end();
    }
}

fn ring(cx: &mut UiContext, outer: Rect, inner: Rect, color: Color) {
    if inner[2] <= inner[0] || inner[3] <= inner[1] {
        fill(cx, outer, color);
        return;
    }
    let [l, t, r, b] = outer;
    let [il, it, ir, ib] = inner;
    for rect in [
        [l, t, r, it],
        [l, ib, r, b],
        [l, it, il, ib],
        [ir, it, r, ib],
    ] {
        fill(cx, rect, color);
    }
}
