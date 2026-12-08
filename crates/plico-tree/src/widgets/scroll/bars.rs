//! Shared corner reservation and RTL placement follow MyGO ui/paint.go at
//! 8c9f7d31ec1cc59c1813dab2a71959ebb1fff30c (MIT, licenses/MyGo-MIT.txt).
use kurbo::{Affine, Point, Rect};
use peniko::Fill;
use plico_renderer::{Scene, corner_shape::corner_shape, style::CornerRadii};

use super::{ScrollAxis, ScrollWidget};
use crate::style::{Color, resolve_color};

pub(super) struct ScrollbarGeometry {
    pub(super) track: Rect,
    pub(super) thumb: Rect,
    pub(super) travel: f64,
}

impl ScrollWidget {
    pub(super) fn scrollbar(&self, axis: ScrollAxis, rect: Rect) -> Option<ScrollbarGeometry> {
        let position = self.position(axis)?;
        let range = position.range();
        if !range.is_finite()
            || range <= 0.5
            || !position.offset.is_finite()
            || self.style.disabled
            || !rect.is_finite()
            || rect.is_zero_area()
        {
            return None;
        }

        const TRACK_WIDTH: f64 = 12.;
        const THUMB_WIDTH: f64 = 6.;
        let rect = axis.rect(rect);
        let rtl = self.rtl();
        let corner = if self
            .position(axis.other())
            .is_some_and(|other| other.range() > 0.5)
        {
            (TRACK_WIDTH - 3.).min(rect.height())
        } else {
            0.
        };
        let tracks_left = axis == ScrollAxis::Vertical && rtl;
        let corner_at_start = axis == ScrollAxis::Horizontal && rtl;
        let (side_start, side_end) = if tracks_left {
            (rect.x0, (rect.x0 + TRACK_WIDTH).min(rect.x1))
        } else {
            ((rect.x1 - TRACK_WIDTH).max(rect.x0), rect.x1)
        };
        let (start, end) = if corner_at_start {
            (rect.y0 + corner, rect.y1)
        } else {
            (rect.y0, rect.y1 - corner)
        };
        let track = Rect::new(side_start, start, side_end, end);
        let length = (track.height() - 4.).max(0.);
        if length <= 0. {
            return None;
        }
        let ratio = f64::from(position.viewport / position.content);
        let thumb_length = (ratio * length).clamp(24_f64.min(length), length);
        let travel = length - thumb_length;
        let fraction = f64::from(position.offset / range);
        let physical_fraction = if corner_at_start {
            1. - fraction
        } else {
            fraction
        };
        let top = start + 2. + physical_fraction * travel;
        let middle = track.center().x;
        let half_width = (THUMB_WIDTH / 2.).min(track.width() / 2.);
        let thumb = Rect::new(
            middle - half_width,
            top,
            middle + half_width,
            top + thumb_length,
        );
        Some(ScrollbarGeometry {
            track: axis.rect(track),
            thumb: axis.rect(thumb),
            travel,
        })
    }

    pub(super) fn scrollbar_at(
        &self,
        rect: Rect,
        point: Point,
    ) -> Option<(ScrollAxis, ScrollbarGeometry)> {
        [ScrollAxis::Vertical, ScrollAxis::Horizontal]
            .into_iter()
            .find_map(|axis| {
                self.scrollbar(axis, rect)
                    .filter(|bar| bar.track.contains(point))
                    .map(|bar| (axis, bar))
            })
    }

    pub(super) fn paint_scrollbar(
        &self,
        axis: ScrollAxis,
        rect: Rect,
        theme: &crate::Theme,
        alpha: f32,
        scene: &mut Scene,
    ) {
        if alpha > 0.
            && let Some(bar) = self.scrollbar(axis, rect)
        {
            let thumb = corner_shape(bar.thumb, CornerRadii::uniform(3.), 0.);
            let color = resolve_color(theme, Color::Muted).multiply_alpha(0.5 * alpha);
            scene.fill(Fill::NonZero, Affine::IDENTITY, color, None, &thumb);
        }
    }
}
