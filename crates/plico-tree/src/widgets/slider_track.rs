//! Shared slider geometry and painting. Tick layout follows MyGO ui/widgets.go.

use kurbo::{Circle, Point, Rect, Stroke};
use plico::{Animation, Easing, NumericRange, ValueChannel};
use plico_renderer::{Scene, corner_shape::corner_shape, style::CornerRadii};
use std::{cell::RefCell, time::Duration};

use super::axis::Axis;
use crate::{BoxConstraints, BoxStyle, Color, PaintCx, Size};

const THUMB_STROKE: f64 = 1.5;

pub(super) fn step_size(step: f64) -> f64 {
    if step.is_finite() { step.max(0.) } else { 0. }
}

/// Each thumb owns a channel only while pressed or returning to rest.
#[derive(Default)]
pub(super) struct ThumbMotion(RefCell<Option<Box<ValueChannel>>>);

impl ThumbMotion {
    // MyGO ui/widgets.go at e577a4d76f94326295a74b8d543c10faebe784f0 (MIT).
    pub fn sample(&self, pressed: bool, cx: &mut PaintCx<'_>) -> f64 {
        let target = f32::from(pressed);
        let mut motion = self.0.borrow_mut();
        if target == 0. && motion.is_none() {
            return 0.;
        }
        let channel = motion.get_or_insert_with(|| Box::new(ValueChannel::new(0.)));
        let (value, active) = cx.sample_animation(
            channel,
            target,
            Animation::tween(Duration::from_millis(150), Easing::EaseOut),
        );
        if !active && target == 0. {
            *motion = None;
        }
        f64::from(value)
    }
}

pub(super) struct Track {
    rect: Rect,
    axis: Axis,
    pub length: f64,
    pub inset: f64,
    radius: f64,
    center: f64,
}

impl Track {
    pub fn resolve_size(
        style: &BoxStyle,
        constraints: BoxConstraints,
        range: NumericRange,
    ) -> Size {
        let (w, h) = Axis::from_vertical(range.vertical).orient(cross_size(range), 200.);
        style.resolve_size(constraints, w, h)
    }

    pub fn new(rect: Rect, range: NumericRange) -> Self {
        let axis = Axis::from_vertical(range.vertical);
        let ticks = range.tick_count();
        let (cross, length) = axis.orient(rect.width(), rect.height());
        let cross_for_thumb = if ticks > 0 {
            (cross - 8.).max(0.)
        } else {
            cross
        };
        let outline = THUMB_STROKE * 0.5;
        let radius = (length.min(cross_for_thumb) * 0.5 - outline).clamp(0., 8.);
        Self {
            rect,
            axis,
            length,
            inset: (radius + outline).min(length * 0.5),
            radius,
            center: cross_for_thumb * 0.5,
        }
    }

    pub(super) fn with_inset(mut self, inset: f64) -> Self {
        self.inset = inset.min(self.length * 0.5);
        self
    }

    pub fn position(&self, fraction: f64) -> f64 {
        self.inset + fraction * (self.length - 2. * self.inset)
    }

    pub fn offset(&self, x: f64, y: f64) -> f64 {
        if self.axis == Axis::Vertical {
            self.rect.y1 - y
        } else {
            x - self.rect.x0
        }
    }

    pub fn fraction(&self, axis: f64) -> f64 {
        let travel = self.length - 2. * self.inset;
        if travel <= 0. {
            0.
        } else {
            ((axis - self.inset) / travel).clamp(0., 1.)
        }
    }

    pub fn center(&self, offset: f64) -> Point {
        if self.axis == Axis::Vertical {
            Point::new(self.rect.x0 + self.center, self.rect.y1 - offset)
        } else {
            Point::new(self.rect.x0 + offset, self.rect.y0 + self.center)
        }
    }

    pub fn paint(&self, cx: &PaintCx<'_>, scene: &mut Scene, range: NumericRange) {
        let span = |from, to| {
            let start = self.center(from);
            let end = self.center(to);
            if self.axis == Axis::Vertical {
                Rect::new(start.x - 2., end.y, start.x + 2., start.y)
            } else {
                Rect::new(start.x, start.y - 2., end.x, start.y + 2.)
            }
        };
        let mut fill = |rect: Rect, color| {
            if rect.width() > 0. && rect.height() > 0. {
                let shape = corner_shape(rect, CornerRadii::uniform(2.), 0.);
                scene.fill_shape(cx.color(color), &shape);
            }
        };
        fill(span(self.inset, self.length - self.inset), Color::Border);
        let first = self.position(range.fraction());
        let (from, to) = range.high.map_or((self.inset, first), |high| {
            (first, self.position(range.fraction_of(high)))
        });
        fill(span(from, to), Color::Accent);

        let ticks = range.tick_count();
        let brush = cx.color(Color::Muted).multiply_alpha(0.6);
        for i in 0..ticks {
            let center =
                self.center(self.position(i as f64 / ticks.saturating_sub(1).max(1) as f64));
            let start = self.inset + 2.;
            let end = start + 4.;
            let (cross, along) = self.axis.orient(center.x, center.y);
            let tick = self.axis.rect(Rect::new(
                cross + start,
                along - 0.5,
                cross + end,
                along + 0.5,
            ));
            scene.fill_shape(brush, &tick);
        }
    }

    pub fn paint_thumb(&self, cx: &PaintCx<'_>, scene: &mut Scene, offset: f64, held: f64) {
        paint_thumb(cx, scene, self.center(offset), self.radius, held);
    }
}

pub(super) fn paint_thumb(
    cx: &PaintCx<'_>,
    scene: &mut Scene,
    center: Point,
    radius: f64,
    held: f64,
) {
    let thumb = Circle::new(center, radius * (1. + 0.35 * held));
    scene.fill_shape(
        peniko::Color::WHITE.multiply_alpha((1. - held) as f32),
        &thumb,
    );
    let outline = if cx.focus_visible() {
        Color::Focus
    } else {
        Color::Border
    };
    scene.stroke_shape(&Stroke::new(THUMB_STROKE), cx.color(outline), &thumb);
}

pub(super) fn cross_size(range: NumericRange) -> f32 {
    if range.tick_count() > 0 { 32. } else { 24. }
}
