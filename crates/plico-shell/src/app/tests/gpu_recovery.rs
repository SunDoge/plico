use super::*;
use plico_renderer::source::GpuContext;
use plico_wgpu::ExternalGpuContext;
use winit::platform::x11::EventLoopBuilderExtX11;

#[test]
#[ignore = "requires X11 and a working wgpu adapter; run separately from other event-loop tests"]
fn redraw_republishes_gpu_context_before_building_the_recovered_frame() {
    #[derive(Default)]
    struct Seen {
        contexts: Vec<wgpu::Device>,
        frames: Vec<wgpu::Device>,
        async_polls: usize,
    }

    struct Source(Arc<Mutex<Seen>>);

    impl FrameSource for Source {
        fn set_gpu_context(&mut self, context: Option<GpuContext>) {
            if let Some(context) = context {
                let gpu = context.downcast_ref::<ExternalGpuContext>().unwrap();
                self.0.lock().unwrap().contexts.push(gpu.device.clone());
            }
        }

        fn prepare_layout(
            &mut self,
            _: &mut TextContext,
            _: u32,
            _: u32,
        ) -> Result<(), plico_renderer::FrameSourceError> {
            let mut seen = self.0.lock().unwrap();
            let gpu = seen.contexts.last().unwrap().clone();
            seen.frames.push(gpu);
            Ok(())
        }

        fn base_color(&self) -> Color {
            Color::BLACK
        }

        fn poll_async(&mut self) -> bool {
            self.0.lock().unwrap().async_polls += 1;
            false
        }
    }

    struct Probe(Arc<Mutex<Seen>>);

    impl ApplicationHandler for Probe {
        fn can_create_surfaces(&mut self, event_loop: &dyn ActiveEventLoop) {
            let mut app = App::with_size(Box::new(Source(self.0.clone())), 96, 64);
            app.set_wake_callback(Arc::new(|| {}));
            app.create_surface(event_loop).unwrap();
            app.redraw();
            let shell = app.state.as_mut().unwrap();
            assert!(shell.renderer.read_retained_rgba().is_some());
            let window_id = shell.window().id();

            let old = self.0.lock().unwrap().contexts[0].clone();
            old.destroy();
            old.poll(wgpu::PollType::wait_indefinitely()).unwrap();
            assert!(app.drain_proxy_wake_up());
            assert!(!app.drain_proxy_wake_up());
            assert_eq!(self.0.lock().unwrap().async_polls, 0);

            let failed_at = Instant::now();
            let retry_at = failed_at + std::time::Duration::from_secs(1);
            app.gpu_recovery.failed(failed_at);
            assert_eq!(
                app.service_frame_wake(event_loop, failed_at).frame,
                FrameWake::Deadline(retry_at),
            );
            app.redraw();
            assert_eq!(self.0.lock().unwrap().frames.len(), 1);
            assert!(app.recover_gpu(retry_at));
            app.redraw();
            let shell = app.state.as_mut().unwrap();
            assert_eq!(shell.window().id(), window_id);
            assert!(shell.renderer.read_retained_rgba().is_some());
            let seen = self.0.lock().unwrap();
            assert_eq!(seen.contexts.len(), 2);
            assert_ne!(seen.contexts[1], old);
            assert_eq!(seen.frames, seen.contexts);
            event_loop.exit();
        }
        fn window_event(&mut self, _: &dyn ActiveEventLoop, _: WindowId, _: WindowEvent) {}
    }

    let seen = Arc::new(Mutex::new(Seen::default()));
    let mut builder = EventLoop::builder();
    builder.with_x11().with_any_thread(true);
    builder
        .build()
        .unwrap()
        .run_app(Probe(seen.clone()))
        .unwrap();
    assert_eq!(seen.lock().unwrap().frames.len(), 2);
}
