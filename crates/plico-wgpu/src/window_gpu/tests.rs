use super::*;
use crate::{WgpuWindow, window::SurfaceHost};
use peniko::Color;
use plico_renderer::Scene;
use std::time::{Duration, Instant};
use winit::{
    application::ApplicationHandler,
    event::WindowEvent,
    event_loop::{ActiveEventLoop, EventLoop},
    platform::x11::EventLoopBuilderExtX11,
    window::{Window, WindowAttributes, WindowId},
};

fn create_window(event_loop: &dyn ActiveEventLoop) -> Arc<dyn Window> {
    Arc::from(
        event_loop
            .create_window(
                WindowAttributes::default()
                    .with_visible(false)
                    .with_surface_size(winit::dpi::PhysicalSize::new(96, 64)),
            )
            .unwrap(),
    )
}

fn run_on_x11(test: impl FnOnce(&dyn ActiveEventLoop) + 'static) {
    struct Probe<F>(Option<F>, Rc<std::cell::Cell<bool>>);
    impl<F: FnOnce(&dyn ActiveEventLoop)> ApplicationHandler for Probe<F> {
        fn can_create_surfaces(&mut self, event_loop: &dyn ActiveEventLoop) {
            self.0.take().unwrap()(event_loop);
            self.1.set(true);
            event_loop.exit();
        }

        fn window_event(&mut self, _: &dyn ActiveEventLoop, _: WindowId, _: WindowEvent) {}
    }
    let mut builder = EventLoop::builder();
    builder.with_x11().with_any_thread(true);
    let ran = Rc::new(std::cell::Cell::new(false));
    builder
        .build()
        .unwrap()
        .run_app(Probe(Some(test), ran.clone()))
        .unwrap();
    assert!(ran.get());
}

#[test]
#[ignore = "requires X11 and a wgpu adapter; run separately from other event-loop tests"]
fn windows_share_one_device_and_keep_independent_frames() {
    run_on_x11(|event_loop| {
        let mut first = WgpuWindow::new(create_window(event_loop), false).unwrap();
        let mut second = WgpuWindow::new(create_window(event_loop), false).unwrap();
        assert!(Rc::ptr_eq(&first.device, &second.device));
        assert!(!Arc::ptr_eq(&first.surface, &second.surface));
        assert_eq!(first.renderer.pipeline_compilations(), 1);
        assert_eq!(second.renderer.pipeline_compilations(), 0);

        let mut quad = crate::Quad::new([0.0, 0.0, 8.0, 8.0], [1.0, 0.0, 0.0, 1.0]);
        quad.material = true;
        let default_pixels = second
            .renderer
            .render(&[quad], [8, 8], [0.0; 4], 0.0)
            .unwrap();
        let material =
            "fn plico_material(m: Material) -> vec4f { return vec4f(0.0, 0.0, 1.0, 1.0); }";
        assert!(pollster::block_on(first.renderer.set_material(material)).unwrap());
        let custom_pixels = first
            .renderer
            .render(&[quad], [8, 8], [0.0; 4], 0.0)
            .unwrap();
        assert_ne!(custom_pixels, default_pixels);
        assert_eq!(
            second
                .renderer
                .render(&[quad], [8, 8], [0.0; 4], 0.0)
                .unwrap(),
            default_pixels
        );
        assert!(pollster::block_on(first.renderer.set_material(crate::DEFAULT_MATERIAL)).unwrap());
        assert_eq!(first.renderer.pipeline_compilations(), 2);
        assert_eq!(
            first
                .renderer
                .render(&[quad], [8, 8], [0.0; 4], 0.0)
                .unwrap(),
            default_pixels
        );

        let mut plus_scene = Scene::new();
        let area = kurbo::Rect::new(0.0, 0.0, 8.0, 8.0);
        plus_scene.push_layer(
            peniko::Compose::Plus,
            0.5,
            kurbo::Affine::IDENTITY,
            &area,
            None,
        );
        plus_scene.fill(
            peniko::Fill::NonZero,
            kurbo::Affine::IDENTITY,
            Color::WHITE,
            None,
            &area,
        );
        plus_scene.pop_layer();
        let blended = first
            .renderer
            .render_scene(&plus_scene, [8, 8], [0.0; 4], false)
            .unwrap();
        assert_eq!(
            second
                .renderer
                .render_scene(&plus_scene, [8, 8], [0.0; 4], false)
                .unwrap(),
            blended
        );
        let erase = [crate::Draw::Erase(&quad)];
        let erased = first
            .renderer
            .render_items(&erase, [8, 8], [1.0; 4], 0.0)
            .unwrap();
        assert_eq!(
            second
                .renderer
                .render_items(&erase, [8, 8], [1.0; 4], 0.0)
                .unwrap(),
            erased
        );
        assert_eq!(first.renderer.pipeline_compilations(), 4);
        assert_eq!(second.renderer.pipeline_compilations(), 0);

        let scene = Scene::new();
        let red = Color::from_rgba8(255, 0, 0, 255);
        let blue = Color::from_rgba8(0, 0, 255, 255);
        assert!(first.present_initial(&scene, red).unwrap());
        assert!(second.present_initial(&scene, blue).unwrap());
        let (_, first_pixels) = first.read_retained_rgba().unwrap().unwrap();
        let (_, second_pixels) = second.read_retained_rgba().unwrap().unwrap();
        assert_eq!(&first_pixels[..4], &[255, 0, 0, 255]);
        assert_eq!(&second_pixels[..4], &[0, 0, 255, 255]);

        let pixel = [20, 100, 180, 255];
        let image = crate::image::ImageQuad::new(
            crate::Quad::new([0., 0., 8., 8.], [1.; 4]),
            peniko::ImageData {
                data: peniko::Blob::new(Arc::new(pixel.to_vec())),
                format: peniko::ImageFormat::Rgba8,
                alpha_type: peniko::ImageAlphaType::AlphaPremultiplied,
                width: 1,
                height: 1,
            },
        );
        let render_image = |renderer: &mut Renderer| {
            assert_eq!(
                renderer
                    .render_items(&[crate::Draw::Image(&image)], [8, 8], [0.; 4], 0.)
                    .unwrap(),
                pixel.repeat(64)
            );
        };
        render_image(&mut first.renderer);
        render_image(&mut second.renderer);

        let previous = Rc::downgrade(&first.device);
        let first_surface = Arc::downgrade(&first.surface);
        let second_surface = Arc::downgrade(&second.surface);
        let first_wakes = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let second_wakes = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        for (window, wakes) in [(&mut first, &first_wakes), (&mut second, &second_wakes)] {
            let wakes = wakes.clone();
            window.set_surface_wake(Arc::new(move || {
                wakes.fetch_add(1, Ordering::Relaxed);
            }));
        }
        let mut text = plico_renderer::TextContext::new();
        #[cfg(feature = "system-text")]
        first.configure_text(&mut text).unwrap();
        let prior_text = text.cache_generation();
        second.device.device.destroy();
        let mut third = WgpuWindow::new(create_window(event_loop), false).unwrap();
        assert!(first.device_lost());
        assert!(second.device_lost());
        assert!(first_wakes.load(Ordering::Relaxed) >= 1);
        assert!(second_wakes.load(Ordering::Relaxed) >= 1);
        assert!(first.take_surface_ready());
        assert!(second.take_surface_ready());
        assert!(second.present(&scene, blue).is_err());
        assert!(!Rc::ptr_eq(&second.device, &third.device));
        assert!(third.present_initial(&scene, red).unwrap());

        for (window, surface, color, expected) in [
            (&mut first, first_surface, blue, [0, 0, 255, 255]),
            (&mut second, second_surface, red, [255, 0, 0, 255]),
        ] {
            assert!(window.recover_device().unwrap());
            assert!(!window.recover_device().unwrap());
            assert!(Rc::ptr_eq(&window.device, &third.device));
            assert!(Arc::ptr_eq(&window.surface, &surface.upgrade().unwrap()));
            assert!(window.read_retained_rgba().unwrap().is_none());
            let deadline = Instant::now() + Duration::from_secs(3);
            while !window.present(&scene, color).unwrap() {
                assert!(window.surface_acquire_pending() && Instant::now() < deadline);
                std::thread::sleep(Duration::from_millis(1));
            }
            let (_, pixels) = window.read_retained_rgba().unwrap().unwrap();
            assert_eq!(&pixels[..4], &expected);
            render_image(&mut window.renderer);
        }
        #[cfg(feature = "system-text")]
        {
            first.configure_text(&mut text).unwrap();
            assert_ne!(prior_text, text.cache_generation());
        }
        #[cfg(not(feature = "system-text"))]
        let _ = (prior_text, &mut text);
        assert!(previous.upgrade().is_none());
        drop(first);
        assert!(second.present(&scene, red).unwrap());
        drop(second);

        let last_device = Rc::downgrade(&third.device);
        let last_pool = Rc::downgrade(&third.gpu_pool);
        drop(third);
        assert!(last_device.upgrade().is_none());
        assert!(last_pool.upgrade().is_none());
    });
}

#[test]
#[ignore = "manual window initialization benchmark; requires X11 and a wgpu adapter"]
fn profile_secondary_window_device_reuse() {
    run_on_x11(|event_loop| {
        let primary = WgpuWindow::new(create_window(event_loop), false).unwrap();
        let mut samples = [Vec::new(), Vec::new(), Vec::new()];
        let measure = |mode: usize| -> Duration {
            let native: Arc<dyn SurfaceHost> = Arc::new(create_window(event_loop));
            let start = Instant::now();
            let pool = if mode == 0 {
                Rc::new(WindowGpuPool::new())
            } else {
                WindowGpuPool::current()
            };
            pool.rebuild_pipelines.set(mode == 1);
            let secondary = WgpuWindow::from_host_in_pool(native, false, false, pool).unwrap();
            let elapsed = start.elapsed();
            assert_eq!(Rc::ptr_eq(&primary.device, &secondary.device), mode != 0);
            assert_eq!(
                secondary.renderer.pipeline_compilations(),
                usize::from(mode != 2)
            );
            assert_eq!(primary.adapter_info(), secondary.adapter_info());
            elapsed
        };
        for mode in 0..3 {
            measure(mode);
        }
        for round in 0..12 {
            for offset in 0..3 {
                let mode = (round + offset) % 3;
                samples[mode].push(measure(mode));
            }
        }
        for entries in &mut samples {
            entries.sort_unstable();
        }
        eprintln!(
            "{} ({:?}), 96×64 secondary window initialization p50: independent {:.3?}, shared device {:.3?}, shared device and pipelines {:.3?}",
            primary.adapter_info().name,
            primary.adapter_info().backend,
            samples[0][6],
            samples[1][6],
            samples[2][6],
        );
    });
}
