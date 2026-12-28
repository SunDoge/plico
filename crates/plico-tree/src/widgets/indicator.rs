//! Retained indicator geometry adapted from MyGO ui/widgets.go and ui/indicators.go
//! at e577a4d7 (MIT; licenses/MyGo-MIT.txt).

use std::{f64::consts::TAU, ops::RangeInclusive};

use crate::widget::prelude::*;
use kurbo::{Arc, Cap, Circle, Line, RoundedRect, Stroke, Vec2};

use crate::{
    fmt,
    widgets::{column, row, text},
};

pub use plico::{MeterLevels, MeterOptions, ProgressOptions};

struct Indicator {
    style: BoxStyle,
    face: Face,
    name: String,
    role: SemanticRole,
    range: Option<[f64; 3]>,
}

#[derive(Clone, Copy, PartialEq)]
enum Face {
    Bar {
        fraction: Option<f32>,
        options: ProgressOptions,
    },
    Segments {
        count: u8,
        filled: u8,
        options: ProgressOptions,
    },
    Ring(Ring),
    Spinner {
        color: Color,
    },
}

impl Widget for Indicator {
    crate::widget::impl_taffy_box_style!(Column);

    fn layout(&mut self, _cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        // During an intrinsic flex measurement a percentage width may be
        // unresolved. Use the track's minimum instead of the unbounded limit.
        let intrinsic_width =
            BoxStyle::resolve_axis(self.style.min_width, constraints.max.width, 0.);
        self.style.resolve_size(constraints, intrinsic_width, 0.)
    }

    fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        let rect = cx.rect();
        if rect.is_zero_area() {
            return;
        }
        match self.face {
            Face::Bar { fraction, options } => {
                let track = capsule(rect);
                fill(cx, scene, &track, options.track);
                let (width, x) = if let Some(fraction) = fraction {
                    let width = rect.width() * f64::from(fraction);
                    (
                        width,
                        if options.reverse {
                            rect.x1 - width
                        } else {
                            rect.x0
                        },
                    )
                } else {
                    let phase = if cx.display_preferences().reduce_motion {
                        0.5
                    } else {
                        let now = cx.now();
                        cx.repaint_at(now.saturating_add(Duration::from_nanos(1)));
                        (now.as_nanos() % 1_400_000_000) as f64 / 1_400_000_000.
                    };
                    let width = rect.width() * 0.3;
                    let phase = if options.reverse { 1. - phase } else { phase };
                    (width, rect.x0 - width + (rect.width() + width) * phase)
                };
                if width > 0. {
                    scene.push_clip(&track);
                    fill(
                        cx,
                        scene,
                        &capsule(Rect::new(x, rect.y0, x + width, rect.y1)),
                        options.fill,
                    );
                    scene.pop_layer();
                }
            }
            Face::Segments {
                count,
                filled,
                options,
            } => {
                let pitch = rect.width() / f64::from(count);
                let gap = 2_f64.min(pitch * 0.25);
                for i in 0..count {
                    let slot = if options.reverse { count - 1 - i } else { i };
                    let left = rect.x0 + f64::from(slot) * pitch;
                    let cell =
                        Rect::new(left + gap * 0.5, rect.y0, left + pitch - gap * 0.5, rect.y1);
                    let ink = if i < filled {
                        options.fill
                    } else {
                        options.track
                    };
                    fill(cx, scene, &RoundedRect::from_rect(cell, 1.5), ink);
                }
            }
            Face::Ring(ring) => ring.paint(cx, scene, rect),
            Face::Spinner { color } => paint_spinner(cx, scene, rect, color),
        }
    }

    fn accessibility(&self, _cx: &AccessCx<'_>, node: &mut SemanticNode) {
        node.role = self.role;
        if !self.name.is_empty() {
            node.label = Some(self.name.clone());
        }
        if let Some([min, max, value]) = self.range {
            node.set_numeric_range(value, min..=max, None);
        }
    }
}

impl WidgetSpec for Indicator {
    retain_fields!(Self {
        STYLE => style;
        PAINT => face;
        ACCESS => range, name, role;
    });
}

fn capsule(rect: Rect) -> RoundedRect {
    RoundedRect::from_rect(rect, rect.height().min(rect.width()) * 0.5)
}

fn fill(cx: &PaintCx<'_>, scene: &mut Scene, shape: &RoundedRect, color: Color) {
    scene.fill_shape(cx.color(color), shape);
}

fn paint_spinner(cx: &mut PaintCx<'_>, scene: &mut Scene, rect: Rect, color: Color) {
    let lead = if cx.display_preferences().reduce_motion {
        0
    } else {
        let now = cx.now();
        let ms = (now.as_millis() % 900) as u64;
        let since_millisecond = Duration::from_nanos(u64::from(now.subsec_nanos() % 1_000_000));
        cx.repaint_at(
            (now - since_millisecond).saturating_add(Duration::from_millis(75 - ms % 75)),
        );
        ms / 75
    };
    let side = rect.width().min(rect.height());
    let center = rect.center();
    let color = cx.color(color);
    let stroke = Stroke::new(side * 0.09).with_caps(Cap::Round);
    for index in 0..12 {
        let angle = index as f64 * TAU / 12.;
        let ray = Vec2::new(angle.sin(), -angle.cos());
        let line = Line::new(center + ray * side * 0.22, center + ray * side * 0.46);
        let age = (lead + 12 - index) % 12;
        let color = color.multiply_alpha(1. - age as f32 / 12. * 0.85);
        scene.stroke_shape(&stroke, color, &line);
    }
}

fn circle_style(size: f32) -> BoxStyle {
    let size = if size.is_finite() {
        size.clamp(4., 512.)
    } else {
        36.
    };
    BoxStyle::default().square(size).shrink(0.)
}

#[rustfmt::skip]
fn bar(
    ui: &mut Ui<'_>,
    label: &str,
    face: Face,
    role: SemanticRole,
    range: Option<[f64; 3]>,
    heading: Option<Option<f32>>,
) {
    let metrics = ui.theme().metrics;
    let spacing = f32::from(metrics.spacing.max(1));
    let label_size = f32::from(metrics.label_size);
    let meter = role == SemanticRole::Meter;
    let track = Indicator {
        style: BoxStyle::default().size(FULL, if meter { spacing * 2. } else { spacing * 1.5 })
            .min_width(if meter { Length::Px(spacing * 20.) } else { Length::Auto }).shrink(0.),
        face,
        name: label.into(),
        role,
        range,
    };
    let Some(fraction) = heading else {
        ui.widget(track);
        return;
    };
    ui.scope(|ui| {
        column().width_full().gap(spacing).show(ui, |ui| {
            row().width_full().justify(Justify::SpaceBetween).show(ui, |ui| {
                text(label).font_size(label_size).show(ui);
                if let Some(fraction) = fraction {
                    fmt!("{:.0}%", fraction * 100.).font_size(label_size).color(Color::Muted).show(ui);
                }
            });
            ui.widget(track);
        });
    });
}

fn normalized_progress(value: f32) -> Option<f32> {
    if !value.is_finite() {
        Some(0.)
    } else {
        (value >= 0.).then_some(value.min(1.))
    }
}

/// A named progress track. A finite negative fraction indicates unknown duration.
#[derive(plico::Defaults)]
#[required(label, fraction)]
#[must_use]
pub struct ProgressBar<'a> {
    label: &'a str,
    fraction: Option<f32>,
    heading: bool,
    options: ProgressOptions,
}

pub fn progress_bar(label: &str, value: f32) -> ProgressBar<'_> {
    ProgressBar::with_defaults(label, normalized_progress(value))
}

impl ProgressBar<'_> {
    plico::builder_setters! {
        /// Also display the label and percentage above the track.
        heading(visible: bool) => heading = visible;
        options(options: ProgressOptions);
        reverse(reverse: bool) => options.reverse = reverse;
    }

    pub fn colors(mut self, fill: Color, track: Color) -> Self {
        self.options.fill = fill;
        self.options.track = track;
        self
    }

    pub fn show(self, ui: &mut Ui<'_>) {
        let Self {
            label,
            fraction,
            heading,
            options,
        } = self;
        bar(
            ui,
            label,
            Face::Bar { fraction, options },
            SemanticRole::ProgressBar,
            fraction.map(|value| [0., 1., f64::from(value)]),
            heading.then_some(fraction),
        );
    }
}

leaf_component!(ProgressBar<'_> => ());

/// Circular determinate progress with an optional segmented track.
#[must_use]
pub struct ProgressRing<'a> {
    label: &'a str,
    size: f32,
    ring: Ring,
}

#[derive(Clone, Copy, PartialEq, plico::Defaults)]
#[required(fraction)]
struct Ring {
    fraction: f32,
    #[initial(2.5)]
    stroke: f32,
    #[initial(Color::Accent)]
    fill: Color,
    #[initial(Color::Border)]
    track: Color,
    steps: u16,
    #[initial(1.)]
    gap: f32,
}

pub fn progress_ring<'a>(value: f32, size: f32) -> ProgressRing<'a> {
    ProgressRing {
        label: "",
        size,
        ring: Ring::with_defaults(normalized_progress(value).unwrap_or(0.)),
    }
}

impl<'a> ProgressRing<'a> {
    plico::builder_setters! {
        label(label: &'a str);
        stroke(width: f32) => ring.stroke = width;
        /// Preserve gaps between steps as the filled arc advances.
        steps(count: u16) => ring.steps = count.clamp(1, 32);
        /// One uses standard spacing. Zero joins adjacent segments.
        gap(gap: f32) => ring.gap = if gap.is_finite() { gap.clamp(0., 1.) } else { 1. };
    }

    pub fn colors(mut self, fill: Color, track: Color) -> Self {
        self.ring.fill = fill;
        self.ring.track = track;
        self
    }

    pub fn show(self, ui: &mut Ui<'_>) {
        let Self {
            label,
            size,
            mut ring,
        } = self;
        let style = circle_style(size);
        let stroke = if ring.stroke.is_finite() {
            ring.stroke
        } else {
            2.5
        };
        ring.stroke = stroke.clamp(1., BoxStyle::resolve_axis(style.width, 0., 0.) * 0.5);
        ui.widget(Indicator {
            style,
            face: Face::Ring(ring),
            name: if label.is_empty() && ring.steps > 0 {
                format!("{:.0}% complete", 100. * ring.fraction)
            } else {
                label.to_owned()
            },
            role: SemanticRole::ProgressBar,
            range: Some([0., 1., ring.fraction.into()]),
        });
    }
}

leaf_component!(ProgressRing<'_> => ());

impl Ring {
    fn paint(self, cx: &PaintCx<'_>, scene: &mut Scene, rect: Rect) {
        let stroke = Stroke::new(f64::from(self.stroke)).with_caps(Cap::Round);
        let center = rect.center();
        let half = rect.width().min(rect.height()) * 0.5;
        let track = cx.color(self.track);
        let fill = cx.color(self.fill);
        let value = f64::from(self.fraction);
        if self.steps == 0 {
            let radius = (half - stroke.width * 0.5 - 1.).max(stroke.width * 0.5);
            let circle = Circle::new(center, radius);
            scene.stroke_shape(&stroke, track, &circle);
            if value >= 1. {
                scene.stroke_shape(&stroke, fill, &circle);
            } else if value > 0. {
                let arc = Arc::new(center, (radius, radius), -TAU / 4., TAU * value, 0.);
                scene.stroke_shape(&stroke, fill, &arc);
            }
            return;
        }

        let radius = half - stroke.width * 0.5 - 0.3;
        if radius <= 0. {
            return;
        }
        let steps = f64::from(self.steps);
        let stride = TAU / steps;
        let gap = (7. / radius).min(stride * 0.32) * f64::from(self.gap);
        for index in 0..self.steps {
            let angle = -TAU / 4. + stride * f64::from(index) + gap * 0.5;
            let arc = |portion| {
                Arc::new(
                    center,
                    (radius, radius),
                    angle,
                    (stride - gap) * portion,
                    0.,
                )
            };
            scene.stroke_shape(&stroke, track, &arc(1.));
            let filled = (value * steps - f64::from(index)).clamp(0., 1.);
            if filled > 0. {
                scene.stroke_shape(&stroke, fill, &arc(filled));
            }
        }
    }
}

/// Twelve-spoke activity indicator in the theme's muted color.
#[must_use]
#[derive(plico::Defaults)]
#[required(size)]
pub struct Spinner<'a> {
    label: &'a str,
    size: f32,
    #[initial(Color::Muted)]
    color: Color,
}

pub fn spinner<'a>(size: f32) -> Spinner<'a> {
    Spinner::with_defaults(size)
}

impl<'a> Spinner<'a> {
    plico::builder_setters! {
        label(label: &'a str);
        color(color: Color);
    }

    pub fn show(self, ui: &mut Ui<'_>) {
        ui.widget(Indicator {
            style: circle_style(self.size),
            face: Face::Spinner { color: self.color },
            name: self.label.into(),
            role: SemanticRole::ProgressBar,
            range: None,
        });
    }
}

leaf_component!(Spinner<'_> => ());

/// A read-only level indicator. Thresholds and accessibility use the original
/// units even when the visible fill is quantized into a few discrete steps.
#[must_use]
pub struct Gauge<'a> {
    label: &'a str,
    value: f64,
    range: RangeInclusive<f64>,
    levels: MeterLevels,
    options: MeterOptions,
    segments: u8,
}

pub fn gauge(label: &str, value: f64, range: RangeInclusive<f64>) -> Gauge<'_> {
    Gauge {
        label,
        value,
        range,
        levels: MeterLevels::default(),
        options: MeterOptions {
            show_heading: true,
            ..Default::default()
        },
        segments: 0,
    }
}

impl Gauge<'_> {
    plico::builder_setters! {
        levels(levels: MeterLevels);
        options(options: MeterOptions);
        heading(visible: bool) => options.show_heading = visible;
        /// Use a continuous track for fewer than two segments.
        segments(segments: u8);
    }
    pub fn show(self, ui: &mut Ui<'_>) {
        let Self {
            label,
            value,
            range,
            levels,
            options,
            segments,
        } = self;
        let (min, max) = (*range.start(), *range.end());
        let range = (min.is_finite() && max.is_finite() && max > min && value.is_finite())
            .then(|| [min, max, value.clamp(min, max)]);
        let fraction = range.map_or(0., |[min, max, value]| {
            let span = max - min;
            let ratio = if span.is_finite() {
                (value - min) / span
            } else {
                (value * 0.5 - min * 0.5) / (max * 0.5 - min * 0.5)
            };
            ratio as f32
        });
        let presentation = ProgressOptions {
            fill: levels.color(value, options),
            track: options.track,
            reverse: ui.direction().is_rtl(),
        };
        let face = if segments >= 2 {
            Face::Segments {
                count: segments,
                filled: (fraction * f32::from(segments)).round() as u8,
                options: presentation,
            }
        } else {
            Face::Bar {
                fraction: Some(fraction),
                options: presentation,
            }
        };
        bar(
            ui,
            label,
            face,
            SemanticRole::Meter,
            range,
            options.show_heading.then_some(Some(fraction)),
        );
    }
}

leaf_component!(Gauge<'_> => ());
