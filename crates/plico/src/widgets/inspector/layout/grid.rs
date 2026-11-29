//! MyGO gridRoom and paintGridLines, using the host's resolved grid geometry.
use super::geometry::{Rect, drawing, intersection};
use crate::{Entity, ResolvedGridTracks, prelude::*};
use std::fmt::Write;

pub(super) fn overlay(
    cx: &mut UiContext,
    id: Entity,
    origin: Rect,
    viewport: Rect,
    bounds: Rect,
    grid: &ResolvedGridTracks,
) {
    let [w, h] = grid.border_box_size;
    if w <= 0. || h <= 0. {
        return;
    }
    let scale = [(bounds[2] - bounds[0]) / w, (bounds[3] - bounds[1]) / h];
    let [l, t, r, b] = grid.content_box;
    let content = [
        bounds[0] + l * scale[0],
        bounds[1] + t * scale[1],
        bounds[0] + r * scale[0],
        bounds[1] + b * scale[1],
    ];
    let Some(clip) = intersection(content, viewport) else {
        return;
    };
    let rtl = cx.engine.nodes.get(id).unwrap().style.layout.direction == Direction::Rtl;
    let mut room = Vec::new();
    let mut lines = String::new();
    let mut labels = Vec::new();
    for (axis, tracks) in [&grid.columns, &grid.rows].into_iter().enumerate() {
        let mut spans: Vec<_> = tracks
            .iter()
            .map(|span| span.map(|v| bounds[axis] + (v - grid.scroll_offset[axis]) * scale[axis]))
            .collect();
        spans.sort_by(|a, b| a[0].total_cmp(&b[0]));
        for pair in spans.windows(2) {
            let mut gap = content;
            gap[axis] = pair[0][1];
            gap[axis + 2] = pair[1][0];
            room.push(gap);
        }
        for (i, span) in spans.iter().enumerate() {
            for &position in span {
                if position < clip[axis] - 0.5 || position > clip[axis + 2] + 0.5 {
                    continue;
                }
                let a = position - clip[axis];
                if axis == 0 {
                    write!(lines, r#"<path d="M{a} 0v{}"/>"#, clip[3] - clip[1]).unwrap();
                } else {
                    write!(lines, r#"<path d="M0 {a}h{}"/>"#, clip[2] - clip[0]).unwrap();
                }
            }
            if axis == 1 && i == 0 {
                continue;
            }
            let (x, y, n) = if axis == 0 {
                if rtl {
                    (span[1], content[1], spans.len() - i)
                } else {
                    (span[0], content[1], i + 1)
                }
            } else {
                (if rtl { content[2] } else { content[0] }, span[0], i + 1)
            };
            if x >= clip[0] - 0.5 && x <= clip[2] + 0.5 && y >= clip[1] - 0.5 && y <= clip[3] + 0.5
            {
                labels.push((x - clip[0], y - clip[1], n));
            }
        }
    }
    let lines = format!(r##"<g stroke="#9755ff" fill="none">{lines}</g>"##);
    let (width, height) = (clip[2] - clip[0], clip[3] - clip[1]);
    cx.keyed(id.raw(), |cx| {
        column(cx)
            .key("grid-overlay")
            .absolute(clip[0] - origin[0], clip[1] - origin[1])
            .width(width)
            .height(height)
            .clip(true)
            .semantic_hidden(true)
            .children(|cx| {
                svg_source(cx, drawing(clip, content, &room, "#9755ff", &lines))
                    .size(width, height);
                for (x, y, n) in labels {
                    let label = n.to_string();
                    let width = 6. + label.len() as f32 * 6.;
                    column(cx)
                        .absolute(if rtl { x - width } else { x }, y)
                        .width(width)
                        .align(Align::Center)
                        .radius(2.)
                        .background(Color::Literal(0x9755ff))
                        .children(|cx| {
                            text(cx, &label)
                                .font_size(9)
                                .weight(600)
                                .color(Color::Literal(0xffffff));
                        });
                }
            });
    });
}
