//! Paced wgpu software-adapter probe. Pin Lavapipe's ICD externally; this probe
//! never changes driver selection. All animation uses the injected clock.
use plico::ShaderAsset;
use plico_desktop::{EffectPayload, EffectQueue, EffectRequest, WindowOptions};
use plico_tree::prelude::*;
use std::time::Duration;

#[path = "support/paced.rs"]
mod paced;
use paced::Paced;
static EFFECT: ShaderAsset = ShaderAsset::new(
    "fn plico_effect(uv: vec2<f32>) -> vec4<f32> { let wave = 0.5 + 0.5 * sin(uv.x * 12.0 - plico.resolution_time_scale.z * 2.0); return vec4<f32>(0.1, wave * 0.6 + 0.2, 0.9, 1.0); }",
);

#[derive(usage_rs::Cli)]
struct Options {
    /// idle, geometry (no text), animation (static text), scroll, both, or shader.
    #[usage(long, default = "animation")]
    workload: String,
    #[usage(long, default = "10")]
    seconds: u64,
}
struct Demo {
    workload: String,
    labels: Vec<String>,
    start: Option<Duration>,
    duration: Duration,
    close: bool,
    effects: EffectQueue,
}
impl TreeView for Demo {
    fn take_effect(&mut self) -> Option<EffectRequest> {
        if std::mem::take(&mut self.close) {
            self.effects
                .push(EffectPayload::window(plico_desktop::WindowCommand::Close));
        }
        self.effects.pop()
    }
    #[rustfmt::skip]
    fn show(&mut self, ui: &mut Ui<'_>) {
        let now = ui.now();
        let elapsed = now.saturating_sub(*self.start.get_or_insert(now));
        let active = self.workload != "idle";
        self.close = active && elapsed >= self.duration;
        if active && !self.close {
            ui.request_animation_frame();
        }
        let seconds = elapsed.as_secs_f64();
        let animation = matches!(self.workload.as_str(), "geometry" | "animation" | "both");
        let scrolls = matches!(self.workload.as_str(), "scroll" | "both");
        column().size_full().padding(24.).gap(16.).show(ui, |ui| {
            row().height(100.).gap(18.).show(ui, |ui| {
                for index in 0..3 {
                    column().key(index).size(220., 80.).padding(12.).gap(12.).radius(10.).background(Color::Panel)
                        .border(1., Color::Border).show(ui, |ui| {
                            let value = if animation {
                                0.5 + 0.45 * (seconds * 2. + f64::from(index)).sin()
                            } else {
                                0.5
                            };
                            box_().size((190. * value) as f32, 8.).radius(4.).background(Color::Accent).show(ui);
                            row().gap(6.).show(ui, |ui| {
                                for dot in 0..8 {
                                    let opacity = if animation {
                                        0.25 + 0.75 * (seconds * 5. - f64::from(dot)).sin().max(0.)
                                    } else {
                                        1.
                                    };
                                    box_().key(dot).size(8., 8.).radius(4.).opacity(opacity as f32)
                                        .background(Color::Accent).show(ui);
                                }
                            });
                        });
                }
            });
            if self.workload == "shader" {
                shader(&EFFECT).size(680., 48.).animated(!self.close).show(ui).expect("valid shader");
            }
            let list = scroll().height(0.).grow(1.).gap(6.).padding(12.).background(Color::Panel).radius(12.);
            let list = if scrolls { list.scroll_to((160. + 140. * (seconds * 0.8).sin()) as f32) } else { list };
            list.show(ui, |ui| {
                for (index, label) in self.labels.iter().enumerate() {
                    row().key(index).height(24.).shrink(0.).gap(12.).align(Align::Center).show(ui, |ui| {
                        box_().size(12., 12.).radius(3.).background(Color::Accent).show(ui);
                        if self.workload != "geometry" {
                            text(label).font_size(15.).show(ui);
                        }
                    });
                }
            });
        });
    }
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let options = Options::parse();
    if !["idle", "geometry", "animation", "scroll", "both", "shader"]
        .contains(&options.workload.as_str())
    {
        return Err("invalid workload".into());
    }
    let _trace = plico_shell::telemetry::init_tracing();
    tracing::info!(renderer="wgpu",workload=%options.workload,"probe.start");
    let active = options.workload != "idle";
    let app = Demo {
        workload: options.workload,
        labels: (0..40)
            .map(|i| format!("Row {i:02} · 中文 / 日本語 · cached desktop content"))
            .collect(),
        start: None,
        duration: Duration::from_secs(options.seconds),
        close: false,
        effects: EffectQueue::default(),
    };
    let source = TreeSource::with_clock(app, plico::SystemClock::default());
    plico_desktop::run_source(
        Paced::new(source, active),
        WindowOptions::new()
            .title("Plico CPU fallback comparison")
            .initial_inner_size(800, 700),
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use plico_renderer::{FrameSource, Scene, TextContext};
    use plico_tree::widgets::ScrollWidget;
    #[test]
    fn each_workload_builds_valid_ui_across_clock_ticks() {
        for workload in ["idle", "geometry", "animation", "scroll", "both", "shader"] {
            let clock = plico::VirtualClock::default();
            let app = Demo {
                workload: workload.into(),
                labels: (0..40).map(|i| format!("Row {i}")).collect(),
                start: None,
                duration: Duration::from_secs(10),
                close: false,
                effects: EffectQueue::default(),
            };
            let mut source = TreeSource::with_clock(app, clock.clone());
            let mut text = TextContext::new();
            let mut scene = Scene::new();
            for frame in 0..3 {
                let (nodes, _, _) = source
                    .render_frame(&mut scene, &mut text, (800, 700), 1.)
                    .unwrap();
                assert!(nodes > 20);
                assert_eq!(source.has_anim(), workload != "idle");
                let expected = if matches!(workload, "scroll" | "both") {
                    (160. + 140. * (0.017 * f64::from(frame) * 0.8).sin()) as f32
                } else {
                    0.
                };
                assert!(
                    source
                        .tree
                        .find_widget::<ScrollWidget>(|list| (list.offset() - expected).abs() < 0.01)
                        .is_some()
                );
                clock.advance(Duration::from_millis(17)).unwrap();
            }
        }
    }
}
