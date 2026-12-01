//! Indicators ported from MyGO's `ui` package: level meters, unknown-length
//! spinners, star ratings and numeric steppers.
//!
//! They keep MyGO's split between the value the application owns and the
//! drawing the widget derives from it: the meter, rating and stepper read and
//! write caller state, and the spinner samples only the injected frame clock.
use crate::prelude::*;
use crate::{ShaderAsset, WidgetRole};
mod rating;
mod stepper;

pub use rating::{rating, rating_labeled};
pub use stepper::{stepper, stepper_labeled};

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
        .clock_period_ms(1400)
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
        let phase = u32(floor((plico.resolution_time_scale.z + 0.0001) / 0.075)) % 12u;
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

/// Palette and presentation for a meter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MeterOptions {
    pub normal: Color,
    pub warning: Color,
    pub critical: Color,
    pub track: Color,
    /// Show a visual label and percentage above the track.
    pub show_heading: bool,
}

impl Default for MeterOptions {
    fn default() -> Self {
        Self {
            normal: Color::Success,
            warning: Color::Warning,
            critical: Color::Danger,
            track: Color::Border,
            show_heading: false,
        }
    }
}

impl MeterLevels {
    fn color(self, value: f64, colors: MeterOptions) -> Color {
        match (self.warning, self.critical) {
            (Some(warning), Some(critical)) if warning == critical => colors.normal,
            (Some(warning), Some(critical)) if critical < warning => {
                if value <= critical {
                    colors.critical
                } else if value <= warning {
                    colors.warning
                } else {
                    colors.normal
                }
            }
            (_, Some(critical)) if value >= critical => colors.critical,
            (Some(warning), _) if value >= warning => colors.warning,
            _ => colors.normal,
        }
    }
}

/// A meter with a visible label and percentage.
pub fn meter(
    cx: &mut UiContext,
    label: &str,
    value: f64,
    range: std::ops::RangeInclusive<f64>,
    levels: MeterLevels,
) {
    meter_with(
        cx,
        label,
        value,
        range,
        levels,
        MeterOptions {
            show_heading: true,
            ..MeterOptions::default()
        },
    );
}

/// A named meter with theme-aware colors. The track fills from logical start.
pub fn meter_with(
    cx: &mut UiContext,
    label: &str,
    value: f64,
    range: std::ops::RangeInclusive<f64>,
    levels: MeterLevels,
    options: MeterOptions,
) {
    use super::composite::{bar_fill, bar_heading, bar_track};
    let (low, high) = (*range.start(), *range.end());
    let fraction = if value.is_finite() && high > low {
        ((value - low) / (high - low)).clamp(0., 1.)
    } else {
        0.
    };
    let direction = cx.inherited.layout.direction;
    let metrics = cx.theme().metrics;
    let height = f32::from(metrics.spacing.max(1)) * 2.;
    column(cx)
        .gap(metrics.space(1))
        .semantic_range(WidgetRole::Meter, label, low, high, value)
        .children(|cx| {
            if options.show_heading {
                bar_heading(cx, label, Some(fraction), direction);
            }
            bar_track(
                cx,
                height,
                f32::from(metrics.space(20)),
                options.track,
                false,
            )
            .children(|cx| {
                bar_fill(cx, height, fraction as f32, levels.color(value, options));
            });
        });
}

/// An unknown-length work indicator (MyGO `Spinner`): twelve muted spokes
/// around a circle, advancing one spoke every 75 ms. The size follows the
/// theme's font size, as MyGO's does. It keeps requesting animation frames
/// while it is declared, so the host repaints it like MyGO's painter-only
/// spin.
///
/// Place the explanatory text beside the spinner; the dots are decorative
/// and carry the progress role. Use [`spinner_with`] to supply a name.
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
    spinner_with(cx, "", size, Color::Muted);
}

/// An unknown-progress indicator with an accessible name, size and color.
pub fn spinner_with(cx: &mut UiContext, label: &str, size: f32, color: Color) {
    let size = if size.is_finite() {
        size.clamp(4., 256.)
    } else {
        18.
    };
    let color = shader_color(cx.theme(), color);
    let reduce_motion = cx.display_preferences().reduce_motion;
    column(cx)
        .width(size)
        .height(size)
        .shrink(0.)
        .semantic_role(WidgetRole::ProgressBar)
        .aria_label(label)
        .children(|cx| {
            shader(cx, &SPINNER)
                .width(size)
                .height(size)
                .radius(size * 0.5)
                .values(&color)
                .animated(!reduce_motion)
                .clock_period_ms(900)
                .frame_interval_ms(75)
                .paused(reduce_motion);
        });
}
