use std::f64::consts::{FRAC_PI_2, PI};

use kurbo::{Affine, BezPath, Cap, Join, Point, Rect, Stroke};
use peniko::Fill;
use plico_renderer::Scene;

use super::DiscreteControl;
use crate::{
    style::{Color, Metrics, resolve_color},
    widget::{PaintCx, Size},
};

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Face {
    Rating {
        count: u8,
        side: f64,
        gap: f64,
        unstyled: bool,
    },
    Stepper,
}

impl Face {
    pub(super) fn size(self, metrics: Metrics) -> Size {
        match self {
            Self::Rating {
                count, side, gap, ..
            } => Size::new(
                (f64::from(count) * side + f64::from(count.saturating_sub(1)) * gap) as f32,
                side as f32,
            ),
            Self::Stepper => {
                let space = f32::from(metrics.spacing);
                Size::new(space * 5., space * 7.)
            }
        }
    }

    pub(super) fn hit(self, rect: Rect, point: Point, rtl: bool) -> Option<u8> {
        if !rect.contains(point) {
            return None;
        }
        match self {
            Self::Rating {
                count, side, gap, ..
            } => {
                let pitch = side + gap;
                let index = (point.x / pitch).floor() as u8;
                if index >= count || point.x - f64::from(index) * pitch >= side {
                    None
                } else {
                    Some(if rtl { count - index } else { index + 1 })
                }
            }
            Self::Stepper => Some(u8::from(point.y < rect.height() * 0.5)),
        }
    }

    pub(super) fn paint(self, cx: &PaintCx<'_>, scene: &mut Scene, control: &DiscreteControl) {
        let rect = cx.rect();
        match self {
            Self::Rating { unstyled: true, .. } => {}
            Self::Rating {
                count, side, gap, ..
            } => {
                let hovered = control.hovered.filter(|_| cx.hovered());
                let filled = hovered.unwrap_or(control.range.value as u8);
                let ink = resolve_color(cx.theme(), Color::Warning)
                    .multiply_alpha(if hovered.is_some() { 0.6 } else { 1. });
                let muted = resolve_color(cx.theme(), Color::Muted);
                let stroke = Stroke::new(1.2);
                for index in 0..count {
                    let physical = if control.rtl {
                        count - 1 - index
                    } else {
                        index
                    };
                    let path = star(f64::from(physical) * (side + gap), side);
                    if index < filled {
                        scene.fill(Fill::NonZero, Affine::IDENTITY, ink, None, &path);
                    } else {
                        scene.stroke(&stroke, Affine::IDENTITY, muted, None, &path);
                    }
                }
            }
            Self::Stepper => paint_stepper(cx, scene, control),
        }
        if cx.focused() && !control.pointer_focus && !rect.is_zero_area() {
            let shape = plico_renderer::corner_shape::corner_shape(
                rect.inset(2.),
                plico_renderer::style::CornerRadii::uniform(control.style.radius + 2.),
                control.style.corner_smoothing,
            );
            scene.stroke(
                &Stroke::new(1.5),
                Affine::IDENTITY,
                resolve_color(cx.theme(), Color::Focus),
                None,
                &shape,
            );
        }
    }
}

fn star(left: f64, size: f64) -> BezPath {
    let mut path = BezPath::with_capacity(11);
    for index in 0..10 {
        let radius = size * if index % 2 == 0 { 0.48 } else { 0.2 };
        let (sin, cos) = (f64::from(index) * PI / 5. - FRAC_PI_2).sin_cos();
        let point = (left + size * 0.5 + radius * cos, size * 0.54 + radius * sin);
        if index == 0 {
            path.move_to(point);
        } else {
            path.line_to(point);
        }
    }
    path.close_path();
    path
}

fn paint_stepper(cx: &PaintCx<'_>, scene: &mut Scene, control: &DiscreteControl) {
    let rect = cx.rect();
    let style = crate::BoxStyle {
        background: Some(Color::Surface),
        border_width: 1.,
        border_color: Some(Color::Border),
        ..control.style
    };
    cx.paint_box(scene, &style);
    // Clip the hover fill inside the border.
    let inside = plico_renderer::corner_shape::corner_shape(
        rect.inset(-1.),
        plico_renderer::style::CornerRadii::uniform((control.style.radius - 1.).max(0.)),
        control.style.corner_smoothing,
    );
    scene.push_clip_layer(Affine::IDENTITY, &inside);
    let half = rect.height() * 0.5;
    let stroke = Stroke::new(1.5)
        .with_caps(Cap::Round)
        .with_join(Join::Round);
    for up in [true, false] {
        let y = if up { rect.y0 } else { rect.y0 + half };
        let part = Rect::new(rect.x0, y, rect.x1, y + half);
        let hot = cx.hovered() && control.hovered == Some(u8::from(up));
        if hot {
            let color = if cx.pressed() && control.pressed == control.hovered {
                Color::ControlPressed
            } else {
                Color::ControlHover
            };
            scene.fill(
                Fill::NonZero,
                Affine::IDENTITY,
                resolve_color(cx.theme(), color),
                None,
                &part,
            );
        }
        let center = part.center();
        let d = half * 0.22;
        let dy = if up { d * 0.5 } else { -d * 0.5 };
        let mut arrow = BezPath::with_capacity(3);
        arrow.move_to((center.x - d, center.y + dy));
        arrow.line_to((center.x, center.y - dy));
        arrow.line_to((center.x + d, center.y + dy));
        let enabled =
            control.range.normalize_stepper(control.stepped(up, 1.)) != control.range.value;
        let ink = if enabled {
            resolve_color(cx.theme(), Color::Foreground)
        } else {
            resolve_color(cx.theme(), Color::Muted).multiply_alpha(0.5)
        };
        scene.stroke(&stroke, Affine::IDENTITY, ink, None, &arrow);
    }
    scene.pop_layer();
}
