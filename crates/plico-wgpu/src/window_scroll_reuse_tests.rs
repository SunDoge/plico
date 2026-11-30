use super::*;
use crate::scene::scroll_reuse_tests::{ScrollingCards, wheel};
use kurbo::{Affine, Rect};
use plico_renderer::{FrameSource, PaintScene, TextContext};
use std::sync::atomic::{AtomicBool, Ordering};
use winit::{
    application::ApplicationHandler,
    event::WindowEvent,
    event_loop::{ActiveEventLoop, EventLoop},
    platform::x11::EventLoopBuilderExtX11,
    window::{WindowAttributes, WindowId},
};

#[test]
#[ignore = "requires an X11 display and working wgpu adapter (can run under Xvfb)"]
fn native_window_scroll_reuse_matches_full_pixels() {
    struct Probe(Arc<AtomicBool>);
    impl ApplicationHandler for Probe {
        fn can_create_surfaces(&mut self, event_loop: &dyn ActiveEventLoop) {
            let window: Arc<dyn Window> = Arc::from(
                event_loop
                    .create_window(
                        WindowAttributes::default()
                            .with_surface_size(winit::dpi::PhysicalSize::new(320, 240)),
                    )
                    .unwrap(),
            );
            let actual = window.surface_size();
            let size = [actual.width, actual.height];
            let mut window = WgpuWindow::new(window, false).unwrap();
            window.damage_enabled = true;
            window.set_experimental_scroll_reuse(true);
            let mut submitted = Vec::new();
            let mut content = Scene::new();
            let height = f64::from(size[1]);
            let width = f64::from(size[0]);
            let clip = Rect::new(12., 16., width - 12., height - 14.);
            for row in 0..20 {
                let y = f64::from(row) * 18.;
                content.fill(
                    peniko::Fill::NonZero,
                    Affine::IDENTITY,
                    Color::from_rgba8(16, 69 + row, 154, 210),
                    None,
                    &Rect::new(17., y, width - 22., y + 14.).to_rounded_rect(3.),
                );
            }
            for (offset, expected_shift) in [
                (0.25, false),
                (6.25, true),
                (9.25, true),
                (9.5, false),
                (2.5, true),
            ] {
                let mut scene = Scene::new();
                scene.fill(
                    peniko::Fill::NonZero,
                    Affine::IDENTITY,
                    Color::from_rgb8(240, 245, 250),
                    None,
                    &Rect::new(0., 0., width, height),
                );
                scene.push_clip_layer(Affine::IDENTITY, &clip);
                scene.append_cached_scene(content.clone(), Affine::translate((0., -offset)));
                scene.pop_layer();
                scene.fill(
                    peniko::Fill::NonZero,
                    Affine::IDENTITY,
                    Color::from_rgb8(15, 20, 30),
                    None,
                    &Rect::new(0., 0., width, 10.),
                );
                assert!(window.present(&scene, Color::WHITE).unwrap());
                assert_eq!(
                    window.renderer.batch_stats().scroll_copy_pixels > 0,
                    expected_shift,
                    "offset {offset}, skipped={}, coverage={}",
                    window.last_present_skipped(),
                    window.last_damage_coverage(),
                );
                let (presented_size, pixels) = window.read_retained_rgba().unwrap().unwrap();
                assert_eq!(presented_size, size);
                submitted.push((offset, scene, pixels));
            }
            // Compare with the same device and its AA/color rounding.
            for (offset, scene, pixels) in submitted {
                let full = window.capture_rgba(&scene, size, Color::WHITE).unwrap();
                assert!(pixels == full, "offset {offset}");
            }
            let mut source = plico_runtime::Source::new(ScrollingCards);
            let mut text = TextContext::new();
            window.configure_text(&mut text).unwrap();
            let mut scene = Scene::new();
            let mut submitted = Vec::new();
            let mut shifted = 0;
            for delta in [0., 2., 3., 4., 6., -2., -3., 0.5, 4.] {
                if delta != 0. {
                    source.handle_event(wheel(delta));
                }
                source
                    .render_frame(&mut scene, &mut text, (size[0], size[1]), 1.)
                    .unwrap();
                assert!(window.present(&scene, Color::WHITE).unwrap());
                shifted += usize::from(window.renderer.batch_stats().scroll_copy_pixels > 0);
                let (_, pixels) = window.read_retained_rgba().unwrap().unwrap();
                submitted.push((delta, scene.clone(), pixels));
            }
            assert!(
                shifted > 0,
                "ordinary wheel input did not reuse window pixels"
            );
            for (delta, scene, pixels) in submitted {
                let full = window.capture_rgba(&scene, size, Color::WHITE).unwrap();
                assert!(pixels == full, "wheel delta {delta}");
            }
            eprintln!("native layout scroll reused {shifted}/8 wheel updates");
            eprintln!("native scroll adapter={:?}", window.adapter_info());
            self.0.store(true, Ordering::SeqCst);
            event_loop.exit();
        }

        fn window_event(&mut self, _: &dyn ActiveEventLoop, _: WindowId, _: WindowEvent) {}
    }

    let mut builder = EventLoop::builder();
    builder.with_x11().with_any_thread(true);
    let done = Arc::new(AtomicBool::new(false));
    builder
        .build()
        .unwrap()
        .run_app(Probe(done.clone()))
        .unwrap();
    assert!(done.load(Ordering::SeqCst));
}
