//! MyGO chart-streaming example, at 2b2ff53d (MIT; see licenses/MyGo-MIT.txt).
use plico::{
    Color,
    chart::{self, Curve, MinMaxIndex},
    drawing::{Drawing, Rect},
};
use std::time::Duration;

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
pub(crate) struct Waveforms {
    channels: [Channel; 3],
    origin: u64,
    next: u64,
}

impl Waveforms {
    pub(crate) fn draw(
        &mut self,
        elapsed: Duration,
        width: f32,
        height: f32,
        scale: f64,
    ) -> Drawing {
        let mut drawing = Drawing::default();
        self.draw_into(elapsed, width, height, scale, &mut drawing);
        drawing
    }

    pub(crate) fn draw_into(
        &mut self,
        elapsed: Duration,
        width: f32,
        height: f32,
        scale: f64,
        drawing: &mut Drawing,
    ) {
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
