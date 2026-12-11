//! Measured weather cues. Sampling this clip does not depend on earlier frames.

use std::time::Duration;

use plico::{Easing, TimelinePass, Tween, at_time};

pub(super) const LENGTH: Duration = Duration::from_millis(2300);
const HOURS: &[(u64, f32)] = &[
    (0, 4.),
    (75, 4.333),
    (300, 5.50),
    (550, 7.00),
    (800, 8.667),
    (1110, 11.167),
    (1330, 12.833),
    (1530, 14.333),
    (1750, 15.833),
    (1890, 17.00),
    (2050, 18.00),
    (2200, 19.00),
    (2270, 19.50),
];
const TEMPERATURE: &[(u64, i32)] = &[
    (0, 4),
    (17, 3),
    (610, 4),
    (775, 5),
    (870, 6),
    (950, 7),
    (1035, 8),
    (1138, 9),
    (1188, 10),
    (1388, 11),
    (1768, 10),
    (1950, 9),
    (2140, 8),
];
const CONDITIONS: &[(u64, &str)] = &[(0, "Cloudy"), (328, "Partly cloudy"), (885, "Windy")];

pub(super) struct WeatherPose {
    pub hour: f32,
    pub temperature: (i32, i32, f32),
    pub condition: (&'static str, &'static str, f32),
}

pub(super) fn sample(timeline: &mut TimelinePass<'_>) -> WeatherPose {
    let hour = forecast_hour(timeline.time());
    let temperature = transition(
        timeline,
        TEMPERATURE,
        150,
        Easing::cubic_bezier(0.34, 0.08, 0.36, 1.),
    );
    let condition = transition(timeline, CONDITIONS, 120, Easing::EaseInOut);
    WeatherPose {
        hour,
        temperature,
        condition,
    }
}

fn forecast_hour(elapsed: Duration) -> f32 {
    let millis = elapsed.as_secs_f64() * 1000.;
    let end = HOURS
        .partition_point(|(at, _)| *at as f64 <= millis)
        .clamp(1, HOURS.len() - 1);
    let start = end - 1;
    let (start_at, from) = HOURS[start];
    let (end_at, to) = HOURS[end];
    let span = (end_at - start_at) as f64;
    let progress = ((millis - start_at as f64) / span).clamp(0., 1.);

    // The recorded scrub is one gesture. Share a tangent at each cue so
    // its velocity remains continuous without overshooting a measured hour.
    let rate = |left: usize, right: usize| {
        let (left_at, left_hour) = HOURS[left];
        let (right_at, right_hour) = HOURS[right];
        f64::from(right_hour - left_hour) / (right_at - left_at) as f64
    };
    let tangent = |index: usize| {
        let before = rate(index.saturating_sub(1).min(HOURS.len() - 2), index.max(1));
        let after = rate(index.min(HOURS.len() - 2), (index + 1).min(HOURS.len() - 1));
        2. * before * after / (before + after)
    };
    let p2 = progress * progress;
    let blend = p2 * (3. - 2. * progress);
    let hour = f64::from(from)
        + f64::from(to - from) * blend
        + tangent(start) * span * progress * (1. - progress).powi(2)
        + tangent(end) * span * p2 * (progress - 1.);
    hour as f32
}

fn transition<T: Copy>(
    timeline: &mut TimelinePass<'_>,
    cues: &[(u64, T)],
    duration: u64,
    ease: Easing,
) -> (T, T, f32) {
    let time = timeline.time().as_millis();
    let index = cues
        .partition_point(|(at, _)| u128::from(*at) <= time)
        .saturating_sub(1);
    let (start, to) = cues[index];
    let from = cues[index.saturating_sub(1)].1;
    let duration = cues
        .get(index + 1)
        .map_or(duration, |&(next, _)| duration.min(next - start));
    let progress = timeline.tween_at(
        Tween::new(0., 1., Duration::from_millis(duration)).easing(ease),
        at_time(Duration::from_millis(start)),
    );
    (from, to, progress)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forecast_scrub_preserves_cues_and_crosses_them_without_changing_speed() {
        let at = |ms: u64| forecast_hour(Duration::from_millis(ms));
        for &(millis, hour) in HOURS {
            assert_eq!(at(millis), hour);
        }
        for &(millis, _) in &HOURS[1..HOURS.len() - 1] {
            let incoming = at(millis) - at(millis - 1);
            let outgoing = at(millis + 1) - at(millis);
            assert!(incoming > 0. && outgoing > 0.);
            assert!((incoming - outgoing).abs() < 0.0001);
        }
        assert!((0..2270).all(|millis| at(millis) < at(millis + 1)));
    }
}
