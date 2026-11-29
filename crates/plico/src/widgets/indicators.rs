//! Indicators ported from MyGO's `ui` package: level meters, unknown-length
//! spinners, star ratings and numeric steppers.
//!
//! They keep MyGO's split between the value the application owns and the
//! drawing the widget derives from it: the meter, rating and stepper read and
//! write caller state, and the spinner samples only the injected frame clock.
use crate::prelude::*;
use crate::text;
use crate::{ShaderAsset, WidgetRole};
use std::time::Duration;

static PROGRESS_RING: ShaderAsset = ShaderAsset::new(
    r#"fn ring_coverage(distance: f32, half_width: f32, aa: f32) -> f32 {
        return 1.0 - smoothstep(half_width - aa, half_width + aa, abs(distance));
    }

    fn circle_coverage(distance: f32, radius: f32, aa: f32) -> f32 {
        return 1.0 - smoothstep(radius - aa, radius + aa, distance);
    }

    fn plico_effect(uv: vec2<f32>) -> vec4<f32> {
        let resolution = max(plico.resolution_time_scale.xy, vec2<f32>(1.0));
        let scale = max(plico.resolution_time_scale.w, 0.001);
        let fraction = clamp(plico.values[0].x, 0.0, 1.0);
        let stroke = max(plico.values[0].y * scale, 1.0);
        let active_color = vec4<f32>(plico.values[0].zw, plico.values[1].xy);
        let track_color = vec4<f32>(plico.values[1].zw, plico.values[2].xy);
        let center = resolution * 0.5;
        let point = uv * resolution - center;
        let half_width = stroke * 0.5;
        let radius = max(min(resolution.x, resolution.y) * 0.5 - half_width - scale, half_width);
        let distance = length(point);
        let aa = max(fwidth(distance), 0.75);
        let track_alpha = ring_coverage(distance - radius, half_width, aa);

        var angle = atan2(point.y, point.x) + 0.5 * 3.141592653589793;
        if angle < 0.0 { angle += 2.0 * 3.141592653589793; }
        let sweep = fraction * 2.0 * 3.141592653589793;
        var active_alpha = select(0.0, track_alpha, angle <= sweep || fraction >= 0.9999);

        if fraction > 0.0 && fraction < 0.9999 {
            let start = vec2<f32>(0.0, -radius);
            let end = vec2<f32>(sin(sweep) * radius, -cos(sweep) * radius);
            active_alpha = max(active_alpha, circle_coverage(length(point - start), half_width, aa));
            active_alpha = max(active_alpha, circle_coverage(length(point - end), half_width, aa));
        }

        let track_premultiplied = vec4<f32>(track_color.rgb * track_color.a, track_color.a) * track_alpha;
        let active_premultiplied = vec4<f32>(active_color.rgb * active_color.a, active_color.a) * active_alpha;
        return active_premultiplied + track_premultiplied * (1.0 - active_premultiplied.a);
    }"#,
);

// MyGO ui/widgets.go::coreProgress at 74c3f26d8725e839a611e7ce0ef38388a906db20,
// MIT; see licenses/MyGo-MIT.txt. One 30% thumb crosses the track every 1.4 seconds.
static PROGRESS_SWEEP: ShaderAsset = ShaderAsset::new(
    r#"fn plico_effect(uv: vec2<f32>) -> vec4<f32> {
        let resolution = max(plico.resolution_time_scale.xy, vec2<f32>(1.0));
        let phase = fract(plico.resolution_time_scale.z / 1.4);
        let center = mix(-0.15, 1.15, phase);
        let x = select(uv.x, 1.0 - uv.x, plico.values[1].x > 0.5);
        let point = (vec2<f32>(x, uv.y) - vec2<f32>(center, 0.5)) * resolution;
        let half = resolution * vec2<f32>(0.15, 0.5);
        let radius = min(half.x, half.y);
        let q = abs(point) - half + radius;
        let distance = length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0) - radius;
        let color = vec4<f32>(plico.values[0]);
        let alpha = color.a * (1.0 - smoothstep(-0.5, 0.5, distance));
        return vec4<f32>(color.rgb * alpha, alpha);
    }"#,
);

pub(super) fn progress_sweep(cx: &mut UiContext, fill: Color, from_right: bool, height: f32) {
    let [r, g, b, a] = shader_color(cx.theme(), fill);
    let reduced_motion = cx.display_preferences().reduce_motion;
    shader(cx, &PROGRESS_SWEEP)
        .width_percent(100.)
        .height(height)
        .time(0.7)
        .values(&[r, g, b, a, f32::from(from_right)])
        .animated(!reduced_motion);
}

// AppKit/MyGO-style twelve-spoke activity indicator. Keeping the complete
// trail in one analytic surface avoids twelve tiny absolute nodes and gives
// every spoke equal rounded coverage at fractional backing scales.
static SPINNER: ShaderAsset = ShaderAsset::new(
    r#"fn capsule_coverage(point: vec2<f32>, direction: vec2<f32>, inner: f32,
        outer: f32, half_width: f32) -> f32 {
        let along = clamp(dot(point, direction), inner, outer);
        let distance = length(point - direction * along) - half_width;
        return 1.0 - smoothstep(-0.75, 0.75, distance);
    }

    fn plico_effect(uv: vec2<f32>) -> vec4<f32> {
        let resolution = max(plico.resolution_time_scale.xy, vec2<f32>(1.0));
        let point = uv * resolution - resolution * 0.5;
        let side = min(resolution.x, resolution.y);
        let inner = side * 0.22;
        let outer = side * 0.46;
        let half_width = max(side * 0.045, 0.75);
        let phase = u32(floor(fract(plico.resolution_time_scale.z / 0.9) * 12.0)) % 12u;
        let color = vec4<f32>(plico.values[0]);
        var alpha = 0.0;
        for (var index = 0u; index < 12u; index += 1u) {
            let angle = f32(index) * 6.283185307179586 / 12.0;
            let direction = vec2<f32>(sin(angle), -cos(angle));
            let age = (phase + 12u - index) % 12u;
            let trail = 1.0 - f32(age) / 12.0 * 0.85;
            alpha = max(alpha, capsule_coverage(point, direction, inner, outer, half_width) * trail);
        }
        let out_alpha = color.a * alpha;
        return vec4<f32>(color.rgb * out_alpha, out_alpha);
    }"#,
);

fn shader_color(theme: Theme, color: Color) -> [f32; 4] {
    theme
        .resolve_rgba(color)
        .to_be_bytes()
        .map(|channel| f32::from(channel) / 255.)
}

/// A determinate circular progress track rendered as one analytic GPU surface.
///
/// Unlike a ring assembled from rotated rectangles or dots, this keeps even
/// coverage at fractional DPI and gives the active arc round caps. The value
/// is clamped to `0..=1`; non-finite values show an empty track.
pub fn progress_ring(cx: &mut UiContext, value: f32) {
    let size = cx.theme().metrics.font_size as f32 * 2.5;
    progress_ring_sized(cx, value, size, 2.5, Color::Accent, Color::Border);
}

/// [`progress_ring`] with explicit geometry and theme-aware colors.
pub fn progress_ring_sized(
    cx: &mut UiContext,
    value: f32,
    size: f32,
    stroke: f32,
    color: Color,
    track: Color,
) {
    let value = if value.is_finite() {
        value.clamp(0., 1.)
    } else {
        0.
    };
    let size = if size.is_finite() {
        size.clamp(4., 512.)
    } else {
        36.
    };
    let stroke = if stroke.is_finite() {
        stroke.clamp(1., size * 0.5)
    } else {
        2.5
    };
    let active = shader_color(cx.theme(), color);
    let track = shader_color(cx.theme(), track);
    shader(cx, &PROGRESS_RING)
        .width(size)
        .height(size)
        .shrink(0.)
        .radius(size * 0.5)
        .values(&[
            value, stroke, active[0], active[1], active[2], active[3], track[0], track[1],
            track[2], track[3],
        ])
        .paused(true);
}

/// The levels from which a [`meter`] shows that its value is worse, in the
/// meter's own units. The bar is `Success` colored below them, `Warning`
/// from [`warning`](Self::warning) and `Danger` from
/// [`critical`](Self::critical); a critical level below the warning level
/// makes low values the bad ones, as a battery's.
///
/// `None` leaves that level unused, so `MeterLevels::default()` shows the
/// success color throughout (MyGO passes a nil `*MeterLevels` for none).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MeterLevels {
    /// The value from which the meter turns warning colored.
    pub warning: Option<f64>,
    /// The value from which the meter turns danger colored.
    pub critical: Option<f64>,
}

impl MeterLevels {
    fn color(self, value: f64) -> Color {
        match (self.warning, self.critical) {
            // A critical level below the warning level: low values are bad.
            (Some(warning), Some(critical)) if critical < warning => {
                if value <= critical {
                    Color::Danger
                } else if value <= warning {
                    Color::Warning
                } else {
                    Color::Success
                }
            }
            (Some(warning), Some(critical)) => {
                if value >= critical {
                    Color::Danger
                } else if value >= warning {
                    Color::Warning
                } else {
                    Color::Success
                }
            }
            (Some(warning), None) => {
                if value >= warning {
                    Color::Warning
                } else {
                    Color::Success
                }
            }
            (None, Some(critical)) => {
                if value >= critical {
                    Color::Danger
                } else {
                    Color::Success
                }
            }
            (None, None) => Color::Success,
        }
    }
}

/// A bar showing `value` between the bounds of `range` (MyGO `Meter`): the
/// label on the left, the percentage of the range on the right, and a fill
/// colored by `levels`. Non-finite values show an empty bar.
///
/// MyGO draws only the bar and takes its name from `.Label(...)`; Plico's
/// `progress` shows the label and the percentage, and this meter follows
/// that convention so the value stays readable without assistive technology.
/// The container carries the meter role, accessible name and bounded value.
///
/// ```text
/// meter(cx, "Disk", used, 0.0..=size, MeterLevels {
///     warning: Some(0.8 * size),
///     critical: Some(0.95 * size),
/// });
/// ```
pub fn meter(
    cx: &mut UiContext,
    label: &str,
    value: f64,
    range: std::ops::RangeInclusive<f64>,
    levels: MeterLevels,
) {
    let (low, high) = (*range.start(), *range.end());
    let fraction = if value.is_finite() && high > low {
        ((value - low) / (high - low)).clamp(0., 1.)
    } else {
        0.
    };
    let color = levels.color(value);
    let m = cx.theme().metrics;
    column(cx)
        .gap(m.space(1))
        .semantic_range(WidgetRole::Meter, label, low, high, value)
        .children(|cx| {
            row(cx)
                .gap(m.space(2))
                .wrap(true)
                .semantic_hidden(true)
                .children(|cx| {
                    text(cx, label).font_size(m.label_size).grow(1.);
                    text!(cx, "{:.0}%", fraction * 100.)
                        .font_size(m.label_size)
                        .color(Color::Muted);
                });
            row(cx)
                .height(m.spacing.max(1) as f32 * 2.)
                .width_percent(100.)
                .radius(m.radius as f32)
                .background(Color::Control)
                .semantic_hidden(true)
                .children(|cx| {
                    let _ = column(cx)
                        .width_percent(fraction as f32 * 100.)
                        .height_percent(100.)
                        .radius(m.radius as f32)
                        .background(color)
                        .children(|_cx| {});
                });
        });
}

/// A row of `max` stars, `*value` of them filled (MyGO `Rating`).
///
/// A click on a star sets the rating to that star, and a click on the
/// already-set star clears it to zero, as MyGO does. The whole rating is one
/// slider focus stop: arrows change it by one, Home clears it and End chooses
/// the maximum. Hovering previews the stars that a click would choose. Values
/// above `max` are clamped; zero means no rating. Returns whether the value
/// changed this frame.
///
/// ```text
/// if rating(cx, &mut stars, 5) { save(); }
/// ```
pub fn rating(cx: &mut UiContext, value: &mut u8, max: u8) -> bool {
    rating_labeled(cx, "Rating", value, max)
}

/// [`rating`] with an application-specific accessible name.
pub fn rating_labeled(cx: &mut UiContext, label: &str, value: &mut u8, max: u8) -> bool {
    let max = max.max(1);
    let before = *value;
    let metrics = cx.theme().metrics;
    let star = f32::from(metrics.font_size) * 1.25;
    let gap = f32::from(metrics.spacing) * 0.5;
    let width = f32::from(max) * star + f32::from(max - 1) * gap;
    let direction = cx.inherited.layout.direction;
    let mut numeric = f64::from(before.min(max));
    cx.value_control_with(
        label,
        &mut numeric,
        0. ..=f64::from(max),
        1.,
        WidgetRole::Slider,
        FlexDirection::Row,
        |mut style| {
            style.layout.direction = direction;
            style.width = Some(width);
            style.height = Some(star);
            style.min_height = Some(star);
            style.gap = gap;
            style.radius = f32::from(metrics.radius);
            style.shrink = 0.;
            style
        },
        |cx, current| {
            let mut hovered = None;
            for number in 1..=max {
                let star_hit = button_base(cx, format!("{number} of {max} stars"))
                    .key(number as u64)
                    .width(star)
                    .height(star)
                    .shrink(0.)
                    .padding(0.)
                    .tab_stop(false)
                    .semantic_hidden(true)
                    .children(|cx| cx.hovered());
                if star_hit.inner {
                    hovered = Some(number);
                }
                if star_hit.response.clicked() {
                    let target = f64::from(number);
                    *current = if *current == target { 0. } else { target };
                }
            }
            let shown = hovered.unwrap_or(*current as u8);
            let opacity = if hovered.is_some() { 0.6 } else { 1. };
            let mut face = crate::drawing::Drawing::default();
            for index in 0..max {
                let physical = if direction == Direction::Rtl {
                    max - 1 - index
                } else {
                    index
                };
                let path = rating_star(
                    f64::from(f32::from(physical) * (star + gap)),
                    f64::from(star),
                );
                if index < shown {
                    face.fill_with_opacity(path, Color::Warning, opacity);
                } else {
                    face.stroke(path, Color::Muted, 1.2);
                }
            }
            cx.draw(face);
        },
    );
    *value = numeric as u8;
    *value != before
}

// MyGO ui/indicators.go::starPath at 74c3f26d8725e839a611e7ce0ef38388a906db20,
// MIT; see licenses/MyGo-MIT.txt.
fn rating_star(left: f64, size: f64) -> crate::drawing::BezPath {
    use std::f64::consts::{FRAC_PI_2, PI};
    let mut path = crate::drawing::BezPath::with_capacity(11);
    for index in 0..10 {
        let radius = size * if index % 2 == 0 { 0.48 } else { 0.2 };
        let angle = f64::from(index) * PI / 5. - FRAC_PI_2;
        let (sin, cos) = angle.sin_cos();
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

/// An unknown-length work indicator (MyGO `Spinner`): twelve muted dots
/// around a circle, each fading in turn every 900 ms. The size follows the
/// theme's font size, as MyGO's does. It keeps requesting animation frames
/// while it is declared, so the host repaints it like MyGO's painter-only
/// spin.
///
/// Place the explanatory text beside the spinner; the dots are decorative
/// and carry the progress role. MyGO strokes rotated spokes and names the
/// control with `.Label(...)`; Plico has no per-container accessible-name
/// API yet, so no label is attached here.
///
/// ```text
/// row(cx).gap(8) + |cx| {
///     spinner(cx);
///     text(cx, "Loading messages…").color(Color::Muted);
/// };
/// ```
pub fn spinner(cx: &mut UiContext) {
    spinner_sized(cx, cx.theme().metrics.font_size as f32 * 1.25);
}

/// A spinner with an explicit logical-pixel diameter.
pub fn spinner_sized(cx: &mut UiContext, size: f32) {
    let size = if size.is_finite() {
        size.clamp(4., 256.)
    } else {
        18.
    };
    let color = shader_color(cx.theme(), Color::Muted);
    let reduce_motion = cx.display_preferences().reduce_motion;
    column(cx)
        .width(size)
        .height(size)
        .shrink(0.)
        .semantic_role(WidgetRole::ProgressBar)
        .children(|cx| {
            shader(cx, &SPINNER)
                .width(size)
                .height(size)
                .radius(size * 0.5)
                .values(&color)
                .animated(!reduce_motion)
                .paused(reduce_motion);
        });
}

/// The chevron-up for [`stepper`]'s increment arrow (Lucide `chevron-up`).
pub(super) const CHEVRON_UP: SvgAsset = SvgAsset::new(
    r#"<svg
  xmlns="http://www.w3.org/2000/svg"
  width="24"
  height="24"
  viewBox="0 0 24 24"
  fill="none"
  stroke="currentColor"
  stroke-width="2"
  stroke-linecap="round"
  stroke-linejoin="round"
>
  <path d="m18 15-6-6-6 6" />
</svg>
"#,
);

// Chevrons use the same proportions as the two paths in MyGO's Stepper.
const STEP_UP: SvgAsset = SvgAsset::new(
    r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 14 14"><path d="M3.92 8.54 7 5.46l3.08 3.08" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round" stroke-linecap="round"/></svg>"#,
);
const STEP_DOWN: SvgAsset = SvgAsset::new(
    r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 14 14"><path d="M3.92 5.46 7 8.54l3.08-3.08" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round" stroke-linecap="round"/></svg>"#,
);

const STEP_HOLD_DELAY: Duration = Duration::from_millis(400);
const STEP_REPEAT: Duration = Duration::from_millis(80);

#[derive(Clone, Copy, Debug, PartialEq)]
struct StepHold {
    started: Duration,
    applied: u32,
}

/// A pair of arrows stepping a controlled number between inclusive bounds.
/// A press steps immediately. Holding starts repeat steps after the initial
/// delay. Keyboard users focus the whole control and use the arrows or
/// Home/End. The accessibility tree exposes one spin button with a range.
///
/// See [`stepper_labeled`] to name the control for assistive technology.
#[track_caller]
pub fn stepper(
    cx: &mut UiContext,
    value: &mut f64,
    range: std::ops::RangeInclusive<f64>,
    step: f64,
) -> bool {
    stepper_labeled(cx, "Stepper", value, range, step)
}

/// [`stepper`] with an application-specific accessible name.
#[track_caller]
pub fn stepper_labeled(
    cx: &mut UiContext,
    label: &str,
    value: &mut f64,
    range: std::ops::RangeInclusive<f64>,
    step: f64,
) -> bool {
    let before = *value;
    let start = if range.start().is_finite() {
        *range.start()
    } else {
        0.
    };
    let end = if range.end().is_finite() {
        *range.end()
    } else {
        start
    };
    let mut numeric = crate::NumericRange {
        min: start.min(end),
        max: start.max(end),
        value: before,
        high: None,
        step: if step.is_finite() { step.abs() } else { 0. },
        vertical: false,
        reversed: false,
    };
    if !(numeric.max - numeric.min).is_finite() {
        numeric.max = numeric.min;
    }
    numeric.value = if before.is_finite() {
        before.clamp(numeric.min, numeric.max)
    } else {
        numeric.min
    };
    *value = numeric.value;
    let metrics = cx.theme().metrics;
    let height = f32::from(metrics.spacing) * 3.5;
    cx.value_control_with(
        label,
        value,
        numeric.min..=numeric.max,
        numeric.step,
        WidgetRole::SpinButton,
        crate::FlexDirection::Column,
        |mut style| {
            style.width = Some(metrics.space(5).into());
            style.shrink = 0.;
            style.radius = metrics.radius.into();
            style.border_width = 1.;
            style.border_color = Color::Border;
            style.background = Some(Color::Surface);
            style.clip = true;
            style
        },
        |cx, value| {
            for (up, icon) in [(true, &STEP_UP), (false, &STEP_DOWN)] {
                cx.keyed(u64::from(up), |cx| {
                    stepper_arrow(cx, value, numeric, up, height, icon)
                });
            }
        },
    );
    *value != before
}

fn stepper_arrow(
    cx: &mut UiContext,
    value: &mut f64,
    numeric: crate::NumericRange,
    up: bool,
    height: f32,
    icon: &SvgAsset,
) {
    let can = numeric.step > 0.
        && if up {
            *value < numeric.max
        } else {
            *value > numeric.min
        };
    let delta = if up { numeric.step } else { -numeric.step };
    let response = button_base(cx, if up { "Increase" } else { "Decrease" })
        .width_percent(100.)
        .height(height)
        .padding(0.)
        .min_height(0.)
        .radius(0.)
        .tab_stop(false)
        .semantic_hidden(true)
        .align(Align::Center)
        .justify(Justify::Center)
        .hover_background(Color::ControlHover)
        .pressed_background(Color::ControlPressed)
        .children(|cx| {
            svg(cx, icon)
                .size(height, height)
                .color(if can { Color::Foreground } else { Color::Muted })
                .opacity(if can { 1. } else { 0.5 });
            let state = cx.state(|| None::<StepHold>);
            if !cx.pressed() {
                let was_holding = state.get().is_some();
                state.set(None);
                return was_holding;
            }
            if !can {
                return state.get().is_some();
            }

            let now = cx.now();
            let mut hold = state.get().unwrap_or(StepHold {
                started: now,
                applied: 0,
            });
            let delay = hold.started.saturating_add(STEP_HOLD_DELAY);
            let repeated = now.saturating_sub(delay).as_millis() / STEP_REPEAT.as_millis();
            let due = u32::try_from(repeated + 1).unwrap_or(u32::MAX);
            let steps = due.saturating_sub(hold.applied);
            if steps > 0 {
                *value = numeric.normalize_stepper(*value + delta * f64::from(steps));
                hold.applied = due;
            }
            if *value != numeric.normalize_stepper(*value + delta) {
                cx.request_rebuild_at(delay.saturating_add(STEP_REPEAT.saturating_mul(due)));
            }
            state.set(Some(hold));
            true
        });
    if response.response.clicked() && can && !response.inner {
        *value = numeric.normalize_stepper(*value + delta);
    }
}
