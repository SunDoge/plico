use super::*;
use plico_renderer::source::GpuContext;
use plico_wgpu::ExternalGpuContext;
use plico_window::Driver;

#[test]
#[ignore = "requires X11 and a working wgpu adapter; run separately from other event-loop tests"]
fn redraw_republishes_gpu_context_before_building_the_recovered_frame() {
    plico_wgpu::with_external_gpu_queue(verify_external_recovery);
}

fn verify_external_recovery() {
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

    let seen = Arc::new(Mutex::new(Seen::default()));
    let mut source = Source(seen.clone());
    let mut driver = plico_window_x11::X11Loop::connect().unwrap();
    let key = crate::initial_window_resource_key(0);
    driver
        .open(key, WindowOptions::new().initial_inner_size(96, 64))
        .unwrap();
    let id = driver.raw_handle(key);
    driver
        .tick(key, &mut (&mut source as &mut dyn FrameSource))
        .unwrap();
    assert!(driver.capture(key).is_ok());
    let old = seen.lock().unwrap().contexts[0].clone();
    old.destroy();
    old.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    driver
        .tick(key, &mut (&mut source as &mut dyn FrameSource))
        .unwrap();
    assert_eq!(driver.raw_handle(key), id);
    assert!(driver.capture(key).is_ok());
    let seen = seen.lock().unwrap();
    assert_eq!(seen.contexts.len(), 2);
    assert_ne!(seen.contexts[1], old);
    assert_eq!(seen.frames, seen.contexts);
}
