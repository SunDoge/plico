//! Run through scripts/wayland-suspend-smoke.sh on an isolated compositor.
#![cfg(target_os = "linux")]
use plico_renderer::{FrameSource, UiEvent, WindowOptions};
use plico_window::{Driver, FrameSample, Host, Key};
use plico_window_wayland::WaylandLoop;
use std::{
    process::Command,
    time::{Duration, Instant},
};

#[derive(Default)]
struct Animation {
    hidden: bool,
    playing: bool,
    presented: usize,
    saw_compositor_presentation: bool,
    waiting_for_surface: bool,
    saw_surface_wait: bool,
    builds: usize,
}
impl Host for Animation {
    fn source(&mut self) -> &mut dyn FrameSource {
        self
    }
    fn frame_presented(&mut self, gpu: &mut plico_wgpu::WgpuWindow, sample: FrameSample) {
        assert!(!self.hidden, "present while suspended");
        assert!(gpu.uses_wayland_clock());
        self.saw_compositor_presentation |= gpu.wayland_presentation().is_some();
        self.waiting_for_surface = !sample.accepted && gpu.surface_acquire_pending();
        if sample.accepted && !gpu.last_present_skipped() {
            self.presented += 1;
        }
    }
}
impl FrameSource for Animation {
    fn base_color(&self) -> peniko::Color {
        peniko::Color::from_rgb8(0, 0, self.builds as u8)
    }
    fn has_anim(&self) -> bool {
        true
    }
    fn inhibit_display_idle(&self) -> bool {
        self.playing
    }
    fn handle_event(&mut self, e: UiEvent) -> plico_renderer::EventResponse {
        if let UiEvent::WindowMetrics(m) = e {
            self.hidden = m.occluded;
        }
        Default::default()
    }
    fn prepare_layout(
        &mut self,
        _: &mut plico_renderer::TextContext,
        _: u32,
        _: u32,
    ) -> Result<(), plico_renderer::FrameSourceError> {
        self.builds += 1;
        Ok(())
    }
}
fn pump(
    driver: &mut WaylandLoop,
    key: Key,
    host: &mut Animation,
    done: impl Fn(&Animation) -> bool,
) {
    let until = Instant::now() + Duration::from_secs(5);
    while !done(host) {
        let timeout = until
            .checked_duration_since(Instant::now())
            .expect("compositor transition timed out");
        driver
            .dispatch(Some(
                driver
                    .timeout(key, host)
                    .map_or(timeout, |t| t.min(timeout)),
            ))
            .unwrap();
        assert!(!driver.tick(key, host).unwrap());
        if host.waiting_for_surface {
            assert_eq!(driver.timeout(key, host), None);
            host.saw_surface_wait = true;
        }
    }
}
fn command(op: &str) {
    assert!(
        Command::new("fakeland")
            .args(["ctl", "window", op, "--window", "title:SuspendProbe"])
            .status()
            .unwrap()
            .success()
    );
}
#[test]
#[ignore = "requires isolated Fakeland"]
fn suspended_window_settles_without_presenting() {
    // Private Vulkan presentation does not use wgpu's deferred surface acquisition.
    if std::env::var("PLICO_WGPU_ASYNC_SURFACE").as_deref() == Ok("1") {
        plico_wgpu::with_external_gpu_queue(|| suspend_probe(true));
    } else {
        suspend_probe(false);
    }
}

fn suspend_probe(expect_deferred: bool) {
    let mut driver = WaylandLoop::connect().unwrap();
    let key = plico_renderer::platform::initial_window_resource_key(0);
    driver
        .open(
            key,
            WindowOptions::new()
                .title("SuspendProbe")
                .decorations(false)
                .initial_inner_size(300, 200),
        )
        .unwrap();
    let mut host = Animation::default();
    pump(&mut driver, key, &mut host, |h| {
        h.presented >= 3 && h.saw_compositor_presentation
    });
    if expect_deferred {
        assert!(host.saw_surface_wait, "no deferred drawable observed");
    }
    eprintln!("idle-phase playing");
    host.playing = true;
    driver.tick(key, &mut host).unwrap();
    eprintln!("idle-phase suspended");
    command("suspend");
    pump(&mut driver, key, &mut host, |h| h.hidden);
    let frames = host.presented;
    let builds = host.builds;
    driver.request_redraw(key);
    driver.tick(key, &mut host).unwrap();
    assert_eq!(host.builds, builds + 1);
    let ([width, height], pixels) = driver.capture(key).unwrap();
    assert!(width > 0 && height > 0);
    assert_eq!(pixels.len(), (width * height * 4) as usize);
    assert_eq!(pixels[3], 255);
    for _ in 0..5 {
        driver.dispatch(Some(Duration::from_millis(20))).unwrap();
        driver.tick(key, &mut host).unwrap();
        assert_ne!(driver.timeout(key, &host), Some(Duration::ZERO));
    }
    assert_eq!(host.builds, builds + 1);
    eprintln!("idle-phase resumed");
    command("resume");
    pump(&mut driver, key, &mut host, |h| {
        !h.hidden && h.presented >= frames + 3
    });
    eprintln!("idle-phase paused");
    host.playing = false;
    driver.tick(key, &mut host).unwrap();
    eprintln!("idle-phase playing-again");
    host.playing = true;
    driver.tick(key, &mut host).unwrap();
    eprintln!("idle-phase closed");
    driver.remove(key);
    driver.dispatch(Some(Duration::ZERO)).unwrap();
}
