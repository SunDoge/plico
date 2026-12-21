//! Retained indicator geometry adapted from MyGO ui/widgets.go and ui/indicators.go
//! at e577a4d7 (MIT; licenses/MyGo-MIT.txt).

use std::{f64::consts::TAU, ops::RangeInclusive, time::Duration};

use kurbo::{Arc, Cap, Circle, Line, Rect, RoundedRect, Stroke, Vec2};
use plico_renderer::{Scene, SemanticNode, SemanticRole};

use crate::{
    fmt,
    style::{BoxStyle, Color, Justify, Length, resolve_color},
    ui::Ui,
    widget::{BoxConstraints, DirtyFlags, LayoutCx, PaintCx, Size, Widget, WidgetSpec},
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
    Ring {
        fraction: f32,
        stroke: f32,
        fill: Color,
        track: Color,
    },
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
            Face::Ring {
                fraction,
                stroke,
                fill,
                track,
            } => {
                let stroke = Stroke::new(f64::from(stroke)).with_caps(Cap::Round);
                let radius = (rect.width().min(rect.height()) * 0.5 - stroke.width * 0.5 - 1.)
                    .max(stroke.width * 0.5);
                let center = rect.center();
                let circle = Circle::new(center, radius);
                scene.stroke_shape(&stroke, resolve_color(cx.theme(), track), &circle);
                let accent = resolve_color(cx.theme(), fill);
                if fraction >= 1. {
                    scene.stroke_shape(&stroke, accent, &circle);
                } else if fraction > 0. {
                    let arc = Arc::new(
                        center,
                        (radius, radius),
                        -TAU / 4.,
                        TAU * f64::from(fraction),
                        0.,
                    );
                    scene.stroke_shape(&stroke, accent, &arc);
                }
            }
            Face::Spinner { color } => paint_spinner(cx, scene, rect, color),
        }
    }

    fn accessibility(&self, _cx: &crate::AccessCx<'_>, node: &mut SemanticNode) {
        node.role = self.role;
        if !self.name.is_empty() {
            node.label = Some(self.name.clone());
        }
        if let Some([min, max, value]) = self.range {
            node.min_numeric_value = Some(min);
            node.max_numeric_value = Some(max);
            node.numeric_value = Some(value);
        }
    }

    crate::impl_widget_any!();
}

impl WidgetSpec for Indicator {
    crate::widget::mount_self!();

    fn update(self, widget: &mut Self) -> (DirtyFlags, ()) {
        let mut dirty = DirtyFlags::empty();
        if widget.style != self.style {
            dirty |= DirtyFlags::LAYOUT | DirtyFlags::PAINT;
        }
        if widget.face != self.face {
            dirty |= DirtyFlags::PAINT;
        }
        if widget.range != self.range || widget.name != self.name || widget.role != self.role {
            dirty |= DirtyFlags::ACCESS;
        }
        *widget = self;
        (dirty, ())
    }
}

fn capsule(rect: Rect) -> RoundedRect {
    RoundedRect::from_rect(rect, rect.height().min(rect.width()) * 0.5)
}

fn fill(cx: &PaintCx<'_>, scene: &mut Scene, shape: &RoundedRect, color: Color) {
    scene.fill_shape(resolve_color(cx.theme(), color), shape);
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
    let color = resolve_color(cx.theme(), color);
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
    BoxStyle {
        width: Length::Px(size),
        height: Length::Px(size),
        shrink: 0.,
        ..BoxStyle::default()
    }
}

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
        style: BoxStyle {
            width: Length::Percent(100.),
            min_width: if meter {
                Length::Px(spacing * 20.)
            } else {
                Length::Auto
            },
            height: Length::Px(if meter { spacing * 2. } else { spacing * 1.5 }),
            shrink: 0.,
            ..BoxStyle::default()
        },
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
            row()
                .width_full()
                .justify(Justify::SpaceBetween)
                .show(ui, |ui| {
                    text(label).font_size(label_size).show(ui);
                    if let Some(fraction) = fraction {
                        fmt!("{:.0}%", fraction * 100.)
                            .font_size(label_size)
                            .color(Color::Muted)
                            .show(ui);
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

/// A named completion indicator. A finite negative value shows activity of unknown length.
pub fn progress(ui: &mut Ui<'_>, label: &str, value: f32) {
    progress_with(ui, label, value, ProgressOptions::default());
}

/// Labeled completion indicator with configurable colors and direction.
pub fn progress_with(ui: &mut Ui<'_>, label: &str, value: f32, options: ProgressOptions) {
    progress_impl(ui, label, value, options, true);
}

/// A completion track with an accessible name and no visible heading.
pub fn progress_bar(ui: &mut Ui<'_>, label: &str, value: f32, options: ProgressOptions) {
    progress_impl(ui, label, value, options, false);
}

fn progress_impl(
    ui: &mut Ui<'_>,
    label: &str,
    value: f32,
    options: ProgressOptions,
    heading: bool,
) {
    let fraction = normalized_progress(value);
    bar(
        ui,
        label,
        Face::Bar { fraction, options },
        SemanticRole::ProgressBar,
        fraction.map(|value| [0., 1., f64::from(value)]),
        heading.then_some(fraction),
    );
}

/// Circular determinate progress with a retained vector track.
pub fn progress_ring(ui: &mut Ui<'_>, value: f32, size: f32) {
    progress_ring_sized(ui, value, size, 2.5, Color::Accent, Color::Border);
}

/// Circular progress indicator with a custom stroke width and colors.
pub fn progress_ring_sized(
    ui: &mut Ui<'_>,
    value: f32,
    size: f32,
    stroke: f32,
    fill: Color,
    track: Color,
) {
    progress_ring_named(ui, "", value, size, stroke, fill, track);
}

/// Determinate ring with an accessible name.
pub fn progress_ring_named(
    ui: &mut Ui<'_>,
    label: &str,
    value: f32,
    size: f32,
    stroke: f32,
    fill: Color,
    track: Color,
) {
    let fraction = normalized_progress(value).unwrap_or(0.);
    let style = circle_style(size);
    let stroke = if stroke.is_finite() { stroke } else { 2.5 };
    let stroke = stroke.clamp(1., BoxStyle::resolve_axis(style.width, 0., 0.) * 0.5);
    ui.widget(Indicator {
        style,
        face: Face::Ring {
            fraction,
            stroke,
            fill,
            track,
        },
        name: label.to_owned(),
        role: SemanticRole::ProgressBar,
        range: Some([0., 1., fraction.into()]),
    });
}

/// Twelve-spoke activity indicator in the theme's muted color.
pub fn spinner(ui: &mut Ui<'_>, size: f32) {
    spinner_with(ui, "", size, Color::Muted);
}

/// A named activity indicator with explicit diameter and color.
pub fn spinner_with(ui: &mut Ui<'_>, label: &str, size: f32, color: Color) {
    ui.widget(Indicator {
        style: circle_style(size),
        face: Face::Spinner { color },
        name: label.into(),
        role: SemanticRole::ProgressBar,
        range: None,
    });
}

/// Level indicator with a label, percentage and thresholds in the meter's units.
pub fn meter(
    ui: &mut Ui<'_>,
    label: &str,
    value: f64,
    range: RangeInclusive<f64>,
    levels: MeterLevels,
) {
    meter_with(
        ui,
        label,
        value,
        range,
        levels,
        MeterOptions {
            show_heading: true,
            ..Default::default()
        },
    );
}

/// Level indicator with explicit presentation and accessible numeric bounds.
pub fn meter_with(
    ui: &mut Ui<'_>,
    label: &str,
    value: f64,
    range: RangeInclusive<f64>,
    levels: MeterLevels,
    options: MeterOptions,
) {
    Gauge {
        label,
        value,
        range,
        levels,
        options,
        segments: 0,
    }
    .show(ui);
}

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
            reverse: ui.env::<plico::Direction>() == Some(&plico::Direction::Rtl),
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
