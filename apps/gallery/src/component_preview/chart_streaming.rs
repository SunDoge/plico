//! Three live waveforms, sampled at 1 kHz and reduced to each plot column's extrema.
//! @family Charts
// Adapted from MyGO examples/chart-streaming/main.go at 2b2ff53d (see third_party).
use std::{cell::RefCell, time::Duration};

use plico::{
    chart::{self, Axes, Curve, Linear, MinMaxIndex},
    drawing::{Drawing, Rect},
    prelude::*,
};

const WINDOW: u64 = 15_000;
const COLORS: [Color; 3] = [
    Color::Literal(0x288cf0),
    Color::Literal(0xf06446),
    Color::Literal(0x32be6e),
];

#[derive(Default)]
struct Channel {
    points: Vec<[f32; 2]>,
    index: MinMaxIndex,
    reduced: Vec<[f32; 2]>,
}

#[derive(Default)]
struct Waveforms {
    channels: [Channel; 3],
    origin: u64,
    next: u64,
}

impl Waveforms {
    fn draw(&mut self, elapsed: Duration, width: f32, height: f32, scale: f64) -> Drawing {
        let elapsed_ms = elapsed.as_millis() as u64;
        let target = elapsed_ms + WINDOW;
        if target - self.origin > 2 * WINDOW {
            self.origin = elapsed_ms;
            self.next = elapsed_ms;
            for channel in &mut self.channels {
                channel.index.reset();
                channel.points.clear();
            }
        }
        // Keep fractional coordinates relative to the retained window so a
        // long-running session maintains sub-millisecond scrolling precision.
        let sub_ms = (elapsed.subsec_nanos() % 1_000_000) as f32 / 1_000_000.;
        let lo = (elapsed_ms - self.origin) as f32 + sub_ms;
        let domain = lo..=lo + (WINDOW - 1) as f32;
        let bounds = Rect::new(0., 0., f64::from(width), f64::from(height));
        let mut drawing = Drawing::default();
        for (k, channel) in self.channels.iter_mut().enumerate() {
            if self.next < target {
                channel.points.extend(
                    (self.next..target).map(|i| [(i - self.origin) as f32, sample(i, k as u64)]),
                );
                channel.index.update(&channel.points);
            }
            channel.index.query(
                &mut channel.reduced,
                &channel.points,
                domain.clone(),
                (f64::from(width) * scale).ceil() as usize,
            );
            drawing.stroke(
                chart::line(bounds, &channel.reduced, Curve::Linear),
                COLORS[k],
                2.,
            );
        }
        self.next = target;
        drawing
    }
}

fn sample(i: u64, k: u64) -> f32 {
    let noise = i
        .wrapping_mul(6_364_136_223_846_793_005)
        .wrapping_add((k + 1) * 1_442_695_040_888_963_407);
    let t = i as f64 / 1000.;
    let mut v =
        0.22 * (t * (k + 1) as f64 * 7.).sin() + 0.08 * ((noise >> 48) as f64 / 65_535. - 0.5);
    if i % 997 == k * 31 {
        v += 0.22;
    }
    (0.2 + k as f64 * 0.3 + v * 0.55) as f32
}

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    let now = cx.now();
    let started = cx.state(|| Some(now));
    let previous = cx.state(|| Duration::ZERO);
    let elapsed = previous.get()
        + started.get().map_or(Duration::ZERO, |start| now.saturating_sub(start));
    if button(cx).text(if started.get().is_some() { "Pause" } else { "Resume" }).clicked() {
        if started.get().is_some() {
            previous.set(elapsed);
            started.set(None);
        } else {
            started.set(Some(now));
        }
    }
    if started.get().is_some() {
        cx.request_animation_frame();
    }
    let history = cx.state(|| RefCell::new(Waveforms::default()));
    let xt = Linear::new(-15., 0.).ticks_with(5, |v| format!("{v:.0}s"));
    let yt = Linear::new(0., 1.).ticks(5);
    chart::plot(
        cx,
        Axes {
            left: &yt,
            bottom: &xt,
            ..Axes::default()
        },
    ).height(195.).gap(8.).configure(|layout| layout.width_percent(100.).padding_x(18.)).area_with_labels(
        |cx, _, tick| {
            text(cx, &tick.label).font_size(11).no_wrap();
        },
        |area| {
            area.aria_label("Three live waveforms").clip(true).children(|cx| {
                for (i, tick) in yt.iter().enumerate() {
                    cx.keyed(i, |cx| {
                        chart::rule_y(cx, tick.at, 1.).background(Color::Border).end();
                    });
                }
                if let Some([w, h]) = cx.layout_size() {
                    cx.draw(history.read().borrow_mut().draw(elapsed, w, h, cx.device_scale()));
                }
            })
        },
    );
    text!(cx, "1 kHz per channel · {:.3} s", elapsed.as_secs_f64());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn indexed_waveforms_match_direct_sampling_through_rollovers() {
        let mut history = Waveforms::default();
        for micros in [0, 500, 17_000, 16_000_000, 40_000_500] {
            let elapsed = Duration::from_micros(micros);
            let scale = if micros % 1000 == 0 { 1. } else { 1.75 };
            history.draw(elapsed, 120., 80., scale);
            let lo = (micros / 1000 - history.origin) as f32 + (micros % 1000) as f32 / 1000.;
            for (k, channel) in history.channels.iter().enumerate() {
                assert!(channel.points.len() <= 2 * WINDOW as usize);
                assert_eq!(channel.points.len() as u64, history.next - history.origin);
                let normalized: Vec<_> = channel
                    .points
                    .iter()
                    .map(|&[x, y]| {
                        assert_eq!(y, sample(history.origin + x as u64, k as u64));
                        [(x - lo) / (WINDOW - 1) as f32, y]
                    })
                    .collect();
                let mut expected = Vec::new();
                chart::min_max(&mut expected, &normalized, (120. * scale).ceil() as usize);
                assert_eq!(channel.reduced, expected);
            }
        }
    }
}
