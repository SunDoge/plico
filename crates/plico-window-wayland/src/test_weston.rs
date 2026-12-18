//! Smoke test for real compositor presentation independent of the protocol fixtures.
use super::*;
use peniko::kurbo;
use plico_renderer::{FrameSource, UiEvent, WindowMetrics, WindowOptions};
use plico_window::FrameSample;
use std::{
    fs,
    os::unix::net::UnixStream,
    process::{Child, Command, Stdio},
};

struct Weston {
    child: Child,
    dir: tempfile::TempDir,
}

impl Weston {
    fn start(scale: u8) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let config = dir.path().join("weston.ini");
        let mut settings = "[shell]\npanel-position=none\n".to_owned();
        if let Ok(client) = std::env::var("WESTON_TEST_SHELL_CLIENT") {
            settings.push_str(&format!("client={client}\n"));
        }
        fs::write(&config, settings).unwrap();
        let child =
            Command::new(std::env::var_os("WESTON_TEST_BIN").unwrap_or_else(|| "weston".into()))
                .env("XDG_RUNTIME_DIR", dir.path())
                .env_remove("DISPLAY")
                .env_remove("WAYLAND_DISPLAY")
                .env_remove("WAYLAND_SOCKET")
                .args([
                    "--backend=headless-backend.so",
                    "--renderer=pixman",
                    "--width=640",
                    "--height=480",
                    "--socket=plico-ci",
                    "--idle-time=0",
                ])
                .arg(format!("--scale={scale}"))
                .arg("--config")
                .arg(config)
                .arg("--log")
                .arg(dir.path().join("weston.log"))
                .stdin(Stdio::null())
                .spawn()
                .expect("start Weston headless");
        Self { child, dir }
    }

    fn connect(&mut self) -> WaylandLoop {
        let deadline = Instant::now() + Duration::from_secs(5);
        let socket = self.dir.path().join("plico-ci");
        loop {
            if let Ok(socket) = UnixStream::connect(&socket) {
                return WaylandLoop::from_connection(Connection::from_socket(socket).unwrap())
                    .unwrap();
            }
            assert!(
                self.child.try_wait().unwrap().is_none(),
                "Weston exited during startup"
            );
            assert!(
                Instant::now() < deadline,
                "Weston did not open its display socket"
            );
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

impl Drop for Weston {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        if std::thread::panicking()
            && let Ok(log) = fs::read_to_string(self.dir.path().join("weston.log"))
        {
            let lines: Vec<_> = log.lines().rev().take(30).collect();
            for line in lines.into_iter().rev() {
                eprintln!("{line}");
            }
        }
    }
}

#[derive(Default)]
struct Probe {
    metrics: Option<WindowMetrics>,
    feedback_after: Option<Instant>,
    presented: bool,
    adapter: Option<String>,
    submissions: usize,
    animate: bool,
    last_feedback: Option<Instant>,
    feedback_count: usize,
}

impl FrameSource for Probe {
    fn base_color(&self) -> peniko::Color {
        peniko::Color::from_rgb8(30, 60, 90)
    }

    fn has_anim(&self) -> bool {
        self.animate || !self.presented
    }

    fn paint_scene(
        &mut self,
        scene: &mut plico_renderer::Scene,
        _: &mut plico_renderer::TextContext,
        _: (u32, u32),
        _: f64,
    ) {
        if self.animate {
            let red = if self.submissions.is_multiple_of(2) {
                200
            } else {
                100
            };
            scene.fill(
                peniko::Fill::NonZero,
                kurbo::Affine::IDENTITY,
                peniko::Color::from_rgb8(red, 0, 0),
                None,
                &kurbo::Rect::new(20., 20., 26., 26.),
            );
        }
    }

    fn handle_event(&mut self, event: UiEvent) -> plico_renderer::EventResponse {
        if let UiEvent::WindowMetrics(metrics) = event {
            self.metrics = Some(metrics);
        }
        Default::default()
    }
}

impl Host for Probe {
    fn source(&mut self) -> &mut dyn FrameSource {
        self
    }

    fn frame_presented(&mut self, gpu: &mut plico_wgpu::WgpuWindow, sample: FrameSample) {
        self.submissions += usize::from(sample.accepted && !gpu.last_present_skipped());
        if self.adapter.is_none() {
            let adapter = gpu.adapter_info();
            self.adapter = Some(format!("{} ({:?})", adapter.name, adapter.backend));
        }
        if let Some((instant, _)) = gpu.wayland_presentation() {
            self.presented |= self.feedback_after.is_some_and(|after| instant >= after);
            if self.last_feedback != Some(instant) {
                self.last_feedback = Some(instant);
                self.feedback_count += 1;
            }
        }
    }
}

fn check_size(
    driver: &mut WaylandLoop,
    key: Key,
    probe: &mut Probe,
    width: u32,
    height: u32,
    scale: Option<f64>,
) {
    let started = Instant::now();
    let deadline = started + Duration::from_secs(10);
    probe.feedback_after = Some(started);
    probe.presented = false;
    loop {
        let remaining = deadline.checked_duration_since(Instant::now()).unwrap_or_else(|| {
            panic!(
                "window did not present at {width}×{height}, expected scale {scale:?}; last metrics: {:?}, adapter: {:?}, feedback received: {}",
                probe.metrics, probe.adapter, probe.presented,
            )
        });
        let timeout = driver
            .timeout(key, probe)
            .map_or(remaining, |at| at.min(remaining));
        driver.dispatch(Some(timeout)).unwrap();
        assert!(!driver.tick(key, probe).unwrap());
        if probe.presented
            && probe.metrics.is_some_and(|metrics| {
                (metrics.logical_width, metrics.logical_height) == (width, height)
                    && scale.is_none_or(|expected| metrics.scale_factor == expected)
            })
        {
            break;
        }
    }
    let metrics = probe.metrics.unwrap();
    let pixels = |logical| (f64::from(logical) * metrics.scale_factor).round() as u32;
    let (size, rgba) = driver.capture(key).unwrap();
    assert_eq!(size, [pixels(width), pixels(height)]);
    assert_eq!(rgba.len(), (size[0] * size[1] * 4) as usize);
    assert_eq!(&rgba[..4], &[30, 60, 90, 255]);
    eprintln!(
        "Presented {width}×{height} at {}× ({}×{} pixels) on {}",
        metrics.scale_factor,
        size[0],
        size[1],
        probe.adapter.as_deref().unwrap(),
    );
}

#[test]
#[ignore = "requires a Weston installation and Vulkan adapter"]
fn window_presents_at_output_scale_after_resize_and_recreation() {
    for scale in [1, 2] {
        let mut weston = Weston::start(scale);
        let mut driver = weston.connect();
        exercise_window(&mut driver, Some(f64::from(scale)));
    }
}

#[test]
#[ignore = "opens a small window in the current Wayland session and requires presentation feedback"]
fn current_session_presents_after_resize_and_recreation() {
    let expected_scale = std::env::var("PLICO_TEST_OUTPUT_SCALE")
        .ok()
        .map(|value| value.parse().expect("numeric PLICO_TEST_OUTPUT_SCALE"));
    let mut driver = WaylandLoop::connect().unwrap();
    exercise_window(&mut driver, expected_scale);
}

#[test]
#[ignore = "opens an animated window in the current Wayland session"]
fn current_session_presents_continuously() {
    let mut driver = WaylandLoop::connect().unwrap();
    let key = plico_renderer::platform::initial_window_resource_key(0);
    driver
        .open(
            key,
            WindowOptions::new()
                .title("Plico Wayland animation test")
                .decorations(false)
                .activate_on_show(false)
                .initial_inner_size(160, 100),
        )
        .unwrap();
    let mut probe = Probe {
        animate: true,
        ..Probe::default()
    };
    let deadline = Instant::now() + Duration::from_secs(8);
    while probe.feedback_count < 120 {
        let remaining = deadline
            .checked_duration_since(Instant::now())
            .unwrap_or_else(|| {
                panic!(
                    "presentation stalled: submitted {}, observed {} distinct feedback timestamps",
                    probe.submissions, probe.feedback_count,
                )
            });
        let timeout = driver
            .timeout(key, &probe)
            .map_or(remaining, |at| at.min(remaining));
        driver.dispatch(Some(timeout)).unwrap();
        assert!(!driver.tick(key, &mut probe).unwrap());
    }
    eprintln!(
        "Observed {} feedback timestamps for {} submissions",
        probe.feedback_count, probe.submissions
    );
}

fn exercise_window(driver: &mut WaylandLoop, scale: Option<f64>) {
    let key = plico_renderer::platform::initial_window_resource_key(0);
    let options = WindowOptions::new()
        .title("Plico Wayland presentation test")
        .decorations(false)
        .activate_on_show(false)
        .initial_inner_size(160, 100);
    driver.open(key, options.clone()).unwrap();
    let mut probe = Probe::default();
    check_size(driver, key, &mut probe, 160, 100, scale);
    // A later output scale notification can legitimately re-submit the scene.
    if scale == Some(1.) {
        assert_eq!(
            probe.submissions, 1,
            "the static first frame carries feedback"
        );
    }

    assert!(driver.resize(key, 192, 120));
    check_size(driver, key, &mut probe, 192, 120, scale);

    driver.remove(key);
    driver.open(key, options).unwrap();
    check_size(driver, key, &mut Probe::default(), 160, 100, scale);
}
