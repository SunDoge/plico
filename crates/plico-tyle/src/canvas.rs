//! Retain vector commands with the canvas. The VM does not run during paint.
use crate::{NativeComponents, ScriptError, tyle_widget};
use plico::{
    Color,
    drawing::{BezPath, Cap, Drawing, EllipticArc, RoundedRect},
};
use plico_tree::{Ui, widgets};
use std::sync::Arc;

#[derive(tyle::Tyle, Clone, PartialEq)]
enum DrawOp {
    Move(f64, f64),
    Line(f64, f64),
    Quad {
        cx: f64,
        cy: f64,
        x: f64,
        y: f64,
    },
    Cubic {
        x1: f64,
        y1: f64,
        x2: f64,
        y2: f64,
        x: f64,
        y: f64,
    },
    Close,
    Fill(u32),
    Stroke {
        rgba: u32,
        width: f64,
    },
    Rect {
        x: f64,
        y: f64,
        w: f64,
        h: f64,
        radius: f64,
        rgba: u32,
    },
    Arc {
        x: f64,
        y: f64,
        radius: f64,
        start: f64,
        sweep: f64,
        width: f64,
        rgba: u32,
    },
}

fn paint(ops: &Arc<[DrawOp]>, _: widgets::CanvasFrame, drawing: &mut Drawing) -> bool {
    let mut path = BezPath::new();
    for op in ops.iter() {
        match *op {
            DrawOp::Move(x, y) => path.move_to((x, y)),
            DrawOp::Line(x, y) if !path.is_empty() => path.line_to((x, y)),
            DrawOp::Quad { cx, cy, x, y } if !path.is_empty() => path.quad_to((cx, cy), (x, y)),
            DrawOp::Cubic {
                x1,
                y1,
                x2,
                y2,
                x,
                y,
            } if !path.is_empty() => path.curve_to((x1, y1), (x2, y2), (x, y)),
            DrawOp::Close if !path.is_empty() => path.close_path(),
            DrawOp::Fill(rgba) => drawing.fill(std::mem::take(&mut path), Color::Rgba(rgba)),
            DrawOp::Stroke { rgba, width } => {
                drawing.stroke(std::mem::take(&mut path), Color::Rgba(rgba), width)
            }
            DrawOp::Rect {
                x,
                y,
                w,
                h,
                radius,
                rgba,
            } if w > 0. && h > 0. => drawing.fill_rounded_rect(
                RoundedRect::new(x, y, x + w, y + h, radius),
                Color::Rgba(rgba),
            ),
            DrawOp::Arc {
                x,
                y,
                radius,
                start,
                sweep,
                width,
                rgba,
            } => drawing.stroke_arc(
                EllipticArc::new((x, y), (radius, radius), start, sweep, 0.),
                Color::Rgba(rgba),
                1.,
                width,
                Cap::Round,
            ),
            _ => (),
        }
    }
    false
}

#[tyle_widget]
fn canvas(ui: &mut Ui, width: f32, height: f32, ops: &[DrawOp]) {
    widgets::canvas(Arc::from(ops), paint)
        .size(width, height)
        .clip(true)
        .show(ui);
}

impl NativeComponents {
    pub fn with_canvas(mut self) -> Result<Self, ScriptError> {
        self.expose_type::<DrawOp>();
        canvas::register(&mut self)?;
        Ok(self)
    }
}
