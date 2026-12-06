//! Measure compositor-paced present calls through the native window renderer.
use super::{SIZE, fixtures};
use crate::WgpuWindow;
use peniko::Color;
use plico_renderer::Scene;
use std::{
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use winit::{
    application::ApplicationHandler,
    dpi::PhysicalSize,
    event::WindowEvent,
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    platform::wayland::EventLoopBuilderExtWayland,
    window::{Window, WindowAttributes, WindowId},
};

const WARMUP: usize = 24;
const SAMPLES: usize = 144;

struct Probe {
    window: Option<(Arc<dyn Window>, WgpuWindow)>,
    scenes: Vec<Scene>,
    frames: usize,
    failures: usize,
    started: Instant,
    last_present: Option<Instant>,
    samples: Vec<Duration>,
    intervals: Vec<Duration>,
    result: Arc<Mutex<Option<(usize, usize)>>>,
}

fn milliseconds_p95(samples: &mut [Duration]) -> f64 {
    samples.sort_unstable();
    samples[(samples.len() * 95).div_ceil(100) - 1].as_secs_f64() * 1e3
}

impl ApplicationHandler for Probe {
    fn can_create_surfaces(&mut self, event_loop: &dyn ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let window: Arc<dyn Window> = Arc::from(
            event_loop
                .create_window(
                    WindowAttributes::default()
                        .with_title("Plico window scroll profile")
                        .with_surface_size(PhysicalSize::new(SIZE[0], SIZE[1])),
                )
                .unwrap(),
        );
        let gpu = WgpuWindow::new_with_wayland_clock(window.clone(), false).unwrap();
        assert!(gpu.uses_wayland_clock(), "the profile requires Wayland");
        eprintln!("window_scroll adapter={:?}", gpu.adapter_info());
        window.request_redraw();
        self.window = Some((window, gpu));
    }

    fn window_event(&mut self, event_loop: &dyn ActiveEventLoop, id: WindowId, event: WindowEvent) {
        let Some((window, gpu)) = &mut self.window else {
            return;
        };
        if id != window.id() || !matches!(event, WindowEvent::RedrawRequested) {
            return;
        }
        let start = Instant::now();
        let scene = &self.scenes[self.frames % self.scenes.len()];
        let accepted = if self.frames == 0 {
            gpu.present_initial(scene, Color::WHITE)
        } else {
            gpu.present(scene, Color::WHITE)
        }
        .unwrap();
        let end = Instant::now();
        if accepted {
            assert!(!gpu.last_present_skipped());
            if self.frames >= WARMUP {
                self.samples.push(end - start);
                self.intervals.push(end - self.last_present.unwrap());
            }
            self.frames += 1;
            self.last_present = Some(end);
        } else {
            self.failures += 1;
        }
        if self.samples.len() < SAMPLES {
            window.request_redraw();
            return;
        }

        let interval_seconds = self
            .intervals
            .iter()
            .map(Duration::as_secs_f64)
            .sum::<f64>();
        let extent = window.surface_size();
        eprintln!(
            "window_scroll extent={}x{} submitted={} pending={} submit_rate={:.2} call_p95_ms={:.3} interval_p95_ms={:.3}",
            extent.width,
            extent.height,
            self.samples.len(),
            self.failures,
            self.intervals.len() as f64 / interval_seconds,
            milliseconds_p95(&mut self.samples),
            milliseconds_p95(&mut self.intervals),
        );
        *self.result.lock().unwrap() = Some((self.samples.len(), self.failures));
        event_loop.exit();
    }

    fn about_to_wait(&mut self, event_loop: &dyn ActiveEventLoop) {
        let deadline = self.started + Duration::from_secs(15);
        if Instant::now() >= deadline {
            event_loop.exit();
        } else {
            event_loop.set_control_flow(ControlFlow::WaitUntil(deadline));
        }
    }
}

#[test]
#[ignore = "manual profile on a visible Wayland display and a working wgpu adapter"]
fn profile_native_wayland_scroll() {
    let _ = tracing_subscriber::fmt()
        .without_time()
        .with_ansi(false)
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .with_writer(std::io::stderr)
        .try_init();
    let result = Arc::new(Mutex::new(None));
    let mut builder = EventLoop::builder();
    builder.with_any_thread(true);
    builder
        .build()
        .unwrap()
        .run_app(Probe {
            window: None,
            scenes: fixtures(6.25, SIZE),
            frames: 0,
            failures: 0,
            started: Instant::now(),
            last_present: None,
            samples: Vec::new(),
            intervals: Vec::new(),
            result: result.clone(),
        })
        .unwrap();
    assert_eq!(
        result.lock().unwrap().map(|(frames, _)| frames),
        Some(SAMPLES)
    );
}
