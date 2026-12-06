use super::*;

const OPTIONS: [bool; 4] = [false, true, true, false];
const WARMUP: usize = 4;
const SAMPLES: usize = 8;

struct Run {
    gpu: WgpuWindow,
    device: wgpu::Device,
    frames: Vec<Scene>,
    mode: usize,
    frame: usize,
    retries: usize,
    copied: usize,
    present_samples: Vec<Duration>,
    serial_samples: Vec<Duration>,
}

impl Run {
    fn begin(&mut self) {
        self.gpu.set_experimental_scroll_reuse(OPTIONS[self.mode]);
        self.gpu.invalidate_presentation();
        self.frame = 0;
        self.retries = 0;
        self.copied = 0;
        self.present_samples.clear();
        self.serial_samples.clear();
    }

    fn draw(&mut self) -> bool {
        let scene = &self.frames[self.frame % self.frames.len()];
        let start = Instant::now();
        if !self.gpu.present(scene, Color::WHITE).unwrap() {
            self.retries += 1;
            return true;
        }

        let after_present = start.elapsed();
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .unwrap();
        if self.frame >= WARMUP {
            self.present_samples.push(after_present);
            self.serial_samples.push(start.elapsed());
            self.copied += usize::from(self.gpu.renderer.batch_stats().scroll_copy_pixels > 0);
        }
        self.frame += 1;
        if self.frame < WARMUP + SAMPLES {
            return true;
        }

        let enabled = OPTIONS[self.mode];
        assert_eq!(self.copied > 0, enabled);
        self.present_samples.sort_unstable();
        self.serial_samples.sort_unstable();
        eprintln!(
            "reuse={enabled} present p50={:?} p95={:?} present+GPU wait p50={:?} p95={:?}, copied={}/{SAMPLES}, retries={}",
            self.present_samples[SAMPLES / 2],
            self.present_samples[SAMPLES * 95 / 100],
            self.serial_samples[SAMPLES / 2],
            self.serial_samples[SAMPLES * 95 / 100],
            self.copied,
            self.retries,
        );
        self.mode += 1;
        if self.mode == OPTIONS.len() {
            return false;
        }
        self.begin();
        true
    }
}

fn profile_frames(size: winit::dpi::PhysicalSize<u32>) -> Vec<Scene> {
    let clip = Rect::new(
        8.,
        8.,
        f64::from(size.width - 8),
        f64::from(size.height - 8),
    );
    let mut body = Scene::new();
    for column in 0..(size.width + 96).div_ceil(70) {
        for row in 0..(size.height + 64).div_ceil(44) {
            let x = f64::from(column) * 70.;
            let y = f64::from(row) * 44.;
            let card = Rect::new(x + 4., y + 4., x + 66., y + 40.);
            body.draw_box_shadow(
                Affine::IDENTITY,
                card + kurbo::Vec2::new(0., 2.),
                Color::from_rgba8(22, 39, 65, 90),
                4.,
                2.,
            );
            body.fill(
                peniko::Fill::NonZero,
                Affine::IDENTITY,
                Color::from_rgb8(190, 201, 210 + ((column + row) % 20) as u8),
                None,
                &card.to_rounded_rect(4.),
            );
        }
    }
    (0..32)
        .map(|step| moved_scene(&body, clip, (-3. * f64::from(step), -2. * f64::from(step))))
        .collect()
}

#[test]
#[ignore = "manual native X11 window timing comparison"]
fn profile_native_diagonal_scroll_copy() {
    if let Ok(filter) = tracing_subscriber::EnvFilter::try_from_default_env() {
        let _ = tracing_subscriber::fmt()
            .with_env_filter(filter)
            .with_ansi(false)
            .try_init();
    }
    struct Probe {
        run: Option<Run>,
        next_frame: Instant,
        watchdog: Instant,
    }

    impl ApplicationHandler for Probe {
        fn can_create_surfaces(&mut self, event_loop: &dyn ActiveEventLoop) {
            let native: Arc<dyn Window> = Arc::from(
                event_loop
                    .create_window(
                        WindowAttributes::default()
                            .with_surface_size(winit::dpi::PhysicalSize::new(1280, 800)),
                    )
                    .unwrap(),
            );
            let size = native.surface_size();
            let mut gpu = WgpuWindow::new(native.clone(), false).unwrap();
            gpu.set_damage_tracking(true);
            eprintln!(
                "native {:?}, {}×{}, swapchain {:?}",
                gpu.adapter_info().name,
                size.width,
                size.height,
                gpu.config.present_mode,
            );
            let mut run = Run {
                device: gpu.renderer.external_gpu_context().device,
                gpu,
                frames: profile_frames(size),
                mode: 0,
                frame: 0,
                retries: 0,
                copied: 0,
                present_samples: Vec::with_capacity(SAMPLES),
                serial_samples: Vec::with_capacity(SAMPLES),
            };
            run.begin();
            self.run = Some(run);
        }

        fn window_event(&mut self, _: &dyn ActiveEventLoop, _: WindowId, _: WindowEvent) {}

        fn about_to_wait(&mut self, event_loop: &dyn ActiveEventLoop) {
            if let Some(run) = &mut self.run {
                let now = Instant::now();
                assert!(
                    now < self.watchdog,
                    "native profile timed out, mode {}, frame {}, retries {}",
                    run.mode,
                    run.frame,
                    run.retries,
                );
                if now >= self.next_frame {
                    if !run.draw() {
                        self.run = None;
                        event_loop.exit();
                        return;
                    }
                    self.next_frame = now + Duration::from_micros(16_667);
                }
                event_loop.set_control_flow(ControlFlow::WaitUntil(self.next_frame));
            }
        }
    }

    EventLoop::builder()
        .with_x11()
        .with_any_thread(true)
        .build()
        .unwrap()
        .run_app(Probe {
            run: None,
            next_frame: Instant::now(),
            watchdog: Instant::now() + Duration::from_secs(90),
        })
        .unwrap();
}
