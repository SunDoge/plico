use crate::WidgetRole;
use crate::prelude::*;
use std::time::Duration;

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
    let direction = cx.inherited.layout.direction;
    cx.value_control_with(
        label,
        value,
        numeric.min..=numeric.max,
        numeric.step,
        WidgetRole::SpinButton,
        crate::FlexDirection::Column,
        |mut style| {
            style.width = Some(metrics.space(5).into());
            style.layout.direction = direction;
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
