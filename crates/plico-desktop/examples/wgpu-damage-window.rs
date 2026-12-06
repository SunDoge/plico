//! Paced real-window wgpu damage A/B probe. Compare PLICO_WGPU_DAMAGE=0/1.
//! Runs for 18 seconds at a 60 Hz deadline; measure after window/font warmup.
use plico_desktop::{EffectPayload, EffectQueue, EffectRequest, WindowCommand, WindowOptions};
use plico_tree::prelude::*;
use std::time::Duration;

#[path = "support/paced.rs"]
mod paced;
use paced::Paced;

#[derive(Default)]
struct Demo {
    start: Option<Duration>,
    close: bool,
    effects: EffectQueue,
    frames: u32,
}

impl TreeView for Demo {
    fn take_effect(&mut self) -> Option<EffectRequest> {
        if std::mem::take(&mut self.close) {
            self.effects
                .push(EffectPayload::window(WindowCommand::Close));
        }
        self.effects.pop()
    }

    #[rustfmt::skip]
    fn show(&mut self, ui: &mut Ui<'_>) {
        let now = ui.now();
        let elapsed = now.saturating_sub(*self.start.get_or_insert(now));
        self.frames += 1;
        if self.frames <= 2 || self.frames.is_multiple_of(60) {
            println!("frame={} elapsed={:.3}", self.frames, elapsed.as_secs_f64());
        }
        self.close = elapsed >= Duration::from_secs(18);
        if self.close {
            println!("frames={}", self.frames);
        } else {
            ui.request_animation_frame();
        }
        let seconds = elapsed.as_secs_f64();
        column().size_full().padding(24.).gap(24.).show(ui, |ui| {
            text("Progress & spinners").font_size(24.).show(ui);
            for (index, label) in ["Download", "Indexing", "Upload"].into_iter().enumerate() {
                ui.keyed(index, |ui| {
                    progress(ui, label, (0.5 + 0.45 * (seconds + index as f64).sin()) as f32);
                });
            }
            row().gap(32.).show(ui, |ui| {
                for index in 0..3 {
                    ui.keyed(index, |ui| spinner(ui, seconds + f64::from(index)));
                }
            });
            for row_index in 0..10 {
                row().key(row_index).gap(24.).show(ui, |ui| {
                    for col in 0..4 {
                        fmt!("Item {} · 中文 / 日本語", row_index * 4 + col).key(col).show(ui);
                    }
                });
            }
        });
    }
}

#[track_caller]
#[rustfmt::skip]
fn spinner(ui: &mut Ui<'_>, seconds: f64) {
    row().size(36., 36.).show(ui, |ui| {
        for index in 0..8 {
            let angle = f64::from(index) * std::f64::consts::TAU / 8.;
            let alpha = (0.25 + 0.75 * (seconds * 5. - angle).sin().max(0.)) as f32;
            box_().key(index).absolute(
                (15. + 13. * angle.cos()) as f32,
                (15. + 13. * angle.sin()) as f32,
            ).size(6., 6.).radius(3.).background(Color::Accent).opacity(alpha).show(ui);
        }
    });
}

fn main() -> Result<(), plico_desktop::DesktopError> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()),
        )
        .init();
    let source = TreeSource::with_clock(Demo::default(), plico::SystemClock::default());
    plico_desktop::run_source(
        Paced::new(source, true),
        WindowOptions::new()
            .title("Plico wgpu damage probe")
            .initial_inner_size(1280, 800),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use plico_renderer::{FrameSource, Scene, TextContext};
    use plico_tree::TreeTester;

    #[test]
    fn animation_probe_advances_and_requests_real_frames() {
        let mut ui = TreeTester::new(Demo::default());
        assert!(ui.frame_pending());
        let before = ui.view().frames;
        ui.advance(Duration::from_millis(100));
        assert!(ui.view().frames > before);
        assert!(ui.frame_pending());
        ui.advance(Duration::from_secs(19));
        assert!(!ui.frame_pending());
        assert!(ui.source.take_effect().is_some());
    }

    #[test]
    fn retained_animation_probe_keeps_raf_across_native_frames() {
        let clock = plico::VirtualClock::default();
        let mut source = TreeSource::with_clock(Demo::default(), clock.clone());
        let mut text = TextContext::new();
        let mut scene = Scene::new();
        for frame in 0..60 {
            clock.advance(Duration::from_millis(16)).unwrap();
            source
                .render_frame(&mut scene, &mut text, (720, 500), 1.75)
                .unwrap();
            assert!(source.has_anim(), "frame {frame}");
            assert_eq!(source.view().frames, frame + 1);
        }
    }
}
