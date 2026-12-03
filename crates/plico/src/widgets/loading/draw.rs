//! Shared geometric and CSS timing operations from MyGO plugins/loading/draw.go.
use super::{Cap, Easing, LoadingOptions};
use crate::{Color, drawing::Drawing};
use kurbo::{Affine, Arc, BezPath, Point, RoundedRect, Shape, Stroke};
use std::f64::consts::TAU;

pub(super) struct Frame<'a> {
    pub x: f64,
    pub y: f64,
    pub s: f64,
    pub cycles: f64,
    pub still: bool,
    pub options: LoadingOptions,
    pub color: Color,
    pub paint: &'a mut Drawing,
}

pub(super) fn rotate(m: Affine, deg: f64, x: f64, y: f64) -> Affine {
    m * Affine::rotate_about(deg.to_radians(), (x, y))
}

pub(super) fn translate(m: Affine, x: f64, y: f64) -> Affine {
    m * Affine::translate((x, y))
}

pub(super) fn scale(m: Affine, sx: f64, sy: f64, x: f64, y: f64) -> Affine {
    m * Affine::translate((x, y)) * Affine::scale_non_uniform(sx, sy) * Affine::translate((-x, -y))
}

fn bezier(t: f64, x1: f64, y1: f64, x2: f64, y2: f64) -> f64 {
    if t <= 0. || t >= 1. {
        return t;
    }
    let sample = |s: f64, a: f64, b: f64| {
        ((1. - 3. * b + 3. * a) * s * s + (3. * b - 6. * a) * s + 3. * a) * s
    };
    let mut s = t;
    for _ in 0..8 {
        let error = sample(s, x1, x2) - t;
        if error.abs() < 1e-7 {
            return sample(s, y1, y2);
        }
        let slope = 3. * (1. - 3. * x2 + 3. * x1) * s * s + (6. * x2 - 12. * x1) * s + 3. * x1;
        if slope.abs() < 1e-6 {
            break;
        }
        s -= error / slope;
    }
    let (mut lo, mut hi) = (0., 1.);
    for _ in 0..40 {
        s = (lo + hi) / 2.;
        if sample(s, x1, x2) < t {
            lo = s;
        } else {
            hi = s;
        }
    }
    sample(s, y1, y2)
}

pub(super) fn ease_in_out(t: f64) -> f64 {
    bezier(t, 0.42, 0., 0.58, 1.)
}
pub(super) fn ease_out(t: f64) -> f64 {
    bezier(t, 0., 0., 0.58, 1.)
}
pub(super) fn overshoot(t: f64) -> f64 {
    bezier(t, 0.68, -0.75, 0.265, 1.75)
}
pub(super) fn linear(t: f64) -> f64 {
    t
}

pub(super) fn frames(p: f64, ease: fn(f64) -> f64, keys: &[(f64, f64)]) -> f64 {
    for pair in keys.windows(2) {
        let [(a, v), (b, w)] = [pair[0], pair[1]];
        if p <= b {
            return if b <= a {
                w
            } else {
                v + (w - v) * ease((p - a) / (b - a))
            };
        }
    }
    keys.last().expect("at least one animation key").1
}

impl Frame<'_> {
    pub fn at(&self, step: usize, count: usize) -> f64 {
        let offset = if count == 0 {
            0.
        } else {
            1. - step as f64 / count as f64
        };
        (self.cycles + offset).rem_euclid(1.)
    }
    pub fn turn(&self, p: f64, reverse: bool) -> f64 {
        let p = if reverse { 1. - p } else { p };
        match self.options.easing {
            Easing::Linear => p,
            Easing::EaseInOut => ease_in_out(p),
            Easing::Stacked => p + ease_in_out(p),
        }
    }
    pub fn spin(&self, reverse: bool, rest: f64) -> f64 {
        if self.still {
            rest
        } else {
            self.turn(self.at(0, 0), reverse) * TAU
        }
    }
    pub fn fade(&self, step: usize, count: usize, dim: f64, rest: f64) -> f64 {
        if self.still {
            rest
        } else {
            1. + (dim - 1.) * self.at(step, count)
        }
    }
    pub fn center(&self) -> (f64, f64) {
        (self.x + self.s * 0.5, self.y + self.s * 0.5)
    }
    pub fn view(&self, n: f64) -> Affine {
        Affine::translate((self.x, self.y)) * Affine::scale(self.s / n)
    }
    pub fn fill(&mut self, m: Affine, path: BezPath, alpha: f64) {
        self.paint
            .fill_with_opacity(m * path, self.color, alpha as f32);
    }
    pub fn fill_transformed(&mut self, m: Affine, path: BezPath, alpha: f64) {
        self.paint
            .fill_transformed_path(path, m, self.color, alpha as f32);
    }
    pub fn stroke_path(&mut self, m: Affine, path: BezPath, width: f64, alpha: f64) {
        let outline = self.stroke_outline(path, width);
        self.fill(m, outline, alpha);
    }
    fn stroke_outline(&self, path: BezPath, width: f64) -> BezPath {
        let style = Stroke::new(width).with_caps(self.stroke_cap());
        kurbo::stroke(path, &style, &Default::default(), 0.025)
    }

    fn stroke_cap(&self) -> kurbo::Cap {
        match self.options.cap {
            Cap::Flat => kurbo::Cap::Butt,
            Cap::Round => kurbo::Cap::Round,
        }
    }
    #[allow(clippy::too_many_arguments)]
    pub fn stroke(
        &mut self,
        m: Affine,
        cx: f64,
        cy: f64,
        r: f64,
        w: f64,
        a0: f64,
        sweep: f64,
        alpha: f64,
    ) {
        if sweep <= 0. {
            return;
        }
        let arc = Arc::new(Point::new(cx, cy), (r, r), a0, sweep, 0.);
        let cap = self.stroke_cap();
        self.paint.transformed(m, |paint| {
            paint.stroke_arc(arc, self.color, alpha as f32, w, cap);
        });
    }
    #[allow(clippy::too_many_arguments)]
    pub fn rounded(
        &mut self,
        m: Affine,
        x: f64,
        y: f64,
        w: f64,
        h: f64,
        r: f64,
        bw: f64,
        alpha: f64,
    ) {
        if w <= 0. || h <= 0. || alpha <= 0. || m.determinant().abs() < 1e-12 {
            return;
        }
        let [a, b, c, d, tx, ty] = m.as_coeffs();
        if w == h && r >= w * 0.5 {
            let scale = a.hypot(b);
            let stroke_width = if bw > 0. && bw * 2. < w { bw } else { 0. };
            if (c.hypot(d) - scale).abs() <= scale * 1e-9
                && (a * c + b * d).abs() <= scale * scale * 1e-9
            {
                let center = m * Point::new(x + w / 2., y + h / 2.);
                let radius = w * scale / 2.;
                let stroke_width = stroke_width * scale;
                let mid = radius - stroke_width / 2.;
                let circ = RoundedRect::new(
                    center.x - mid,
                    center.y - mid,
                    center.x + mid,
                    center.y + mid,
                    mid,
                );
                if stroke_width > 0. {
                    self.paint.stroke_rounded_rect_with_opacity(
                        circ,
                        self.color,
                        alpha as f32,
                        stroke_width,
                    );
                } else {
                    self.paint
                        .fill_rounded_rect_with_opacity(circ, self.color, alpha as f32);
                }
                return;
            }
            if stroke_width > 0. {
                let center = Point::new(x + w / 2., y + h / 2.);
                let radius = (w - stroke_width) / 2.;
                let circle = kurbo::Circle::new(center, radius)
                    .bounding_box()
                    .to_rounded_rect(radius);
                self.paint.transformed(m, |paint| {
                    paint.stroke_rounded_rect_with_opacity(
                        circle,
                        self.color,
                        alpha as f32,
                        stroke_width,
                    );
                });
                return;
            }
        }
        if bw == 0. && b == 0. && c == 0. && a == d && a > 0. {
            let rect = RoundedRect::new(
                a * x + tx,
                a * y + ty,
                a * (x + w) + tx,
                a * (y + h) + ty,
                a * r,
            );
            self.paint
                .fill_rounded_rect_with_opacity(rect, self.color, alpha as f32);
            return;
        }
        let shape = RoundedRect::new(x, y, x + w, y + h, r);
        if bw == 0. {
            self.paint.transformed(m, |paint| {
                paint.fill_rounded_rect_with_opacity(shape, self.color, alpha as f32);
            });
            return;
        }
        let mut path = shape.to_path(0.025);
        if bw > 0. && w > 2. * bw && h > 2. * bw {
            let hole = RoundedRect::new(x + bw, y + bw, x + w - bw, y + h - bw, (r - bw).max(0.))
                .to_path(0.025);
            path.extend(hole.reverse_subpaths());
        }
        self.fill(m, path, alpha);
    }
    pub fn dot(&mut self, m: Affine, cx: f64, cy: f64, r: f64, alpha: f64) {
        self.rounded(m, cx - r, cy - r, 2. * r, 2. * r, r, 0., alpha);
    }
    pub fn hoop(&mut self, m: Affine, cx: f64, cy: f64, out: f64, inner: f64, alpha: f64) {
        self.rounded(
            m,
            cx - out,
            cy - out,
            2. * out,
            2. * out,
            out,
            (out - inner).max(0.),
            alpha,
        );
    }
    #[allow(clippy::too_many_arguments)]
    pub fn capsule(&mut self, m: Affine, x0: f64, y0: f64, x1: f64, y1: f64, w: f64, alpha: f64) {
        let (dx, dy) = (x1 - x0, y1 - y0);
        self.rounded(
            rotate(m, dy.atan2(dx).to_degrees(), x0, y0),
            x0 - w / 2.,
            y0 - w / 2.,
            dx.hypot(dy) + w,
            w,
            w / 2.,
            0.,
            alpha,
        );
    }
}
