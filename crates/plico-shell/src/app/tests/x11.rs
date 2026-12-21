use super::*;
use plico_window::Driver;
use plico_window_x11::X11Loop;
#[test]
#[ignore = "requires X11 and Vulkan"]
fn native_resize_uses_latest_extent_and_draws_once_in_single_and_multi_window_paths() {
    struct Source(Arc<Mutex<Vec<(u32, u32)>>>);
    impl FrameSource for Source {
        fn base_color(&self) -> Color {
            Color::BLACK
        }
        fn prepare_layout(
            &mut self,
            _: &mut TextContext,
            w: u32,
            h: u32,
        ) -> Result<(), plico_renderer::FrameSourceError> {
            self.0.lock().unwrap().push((w, h));
            Ok(())
        }
    }
    let mut driver = X11Loop::connect().unwrap();
    let mut sources = Vec::new();
    for index in 0..2 {
        let key = crate::initial_window_resource_key(index);
        driver
            .open(key, WindowOptions::new().initial_inner_size(160, 120))
            .unwrap();
        let mut source = Source(Default::default());
        driver
            .tick(key, &mut (&mut source as &mut dyn FrameSource))
            .unwrap();
        sources.push((key, source));
        assert!(driver.resize(key, 190, 130));
        assert!(driver.resize(key, 220, 140));
        let limit = Instant::now() + std::time::Duration::from_secs(3);
        loop {
            driver
                .dispatch(Some(std::time::Duration::from_millis(20)))
                .unwrap();
            for (k, s) in &mut sources {
                driver.tick(*k, &mut (s as &mut dyn FrameSource)).unwrap();
            }
            let log = sources.last().unwrap().1.0.lock().unwrap();
            if log.last() == Some(&(220, 140)) {
                break;
            }
            assert!(Instant::now() < limit, "{log:?}");
        }
        let size = driver.capture(key).unwrap().0;
        assert!(size[0] >= 220 && size[1] >= 140);
        assert_eq!(
            sources
                .last()
                .unwrap()
                .1
                .0
                .lock()
                .unwrap()
                .iter()
                .filter(|&&s| s == (220, 140))
                .count(),
            1
        );
    }
}
#[cfg(all(target_os = "linux", feature = "wgpu"))]
#[test]
#[ignore = "requires an alpha-capable X11 surface and a working wgpu adapter"]
fn native_underlays_follow_acceptance_skips_and_surface_teardown() {
    use plico_renderer::Scene;
    use plico_renderer::platform::{EmbeddedViewKey, EmbeddedViewPlacement};
    use std::cell::Cell;

    struct SourceProbe {
        key: EmbeddedViewKey,
        mounted: bool,
        invalid: Rc<Cell<bool>>,
        cover_x: Rc<Cell<f64>>,
    }
    impl FrameSource for SourceProbe {
        fn set_embedded_view_underlays(&mut self, views: &[EmbeddedViewKey]) {
            self.mounted = views.contains(&self.key);
        }

        fn composited_embedded_views(&self) -> Vec<EmbeddedViewPlacement> {
            if !self.mounted {
                return Vec::new();
            }
            vec![EmbeddedViewPlacement {
                key: self.key,
                frame: [20., 20., 100., 80.],
                clip: [20., 20., 100., 80.],
                layout_size: [80., 60.],
                radii: [0.; 4],
                corner_smoothing: 1.,
                covers: vec![[self.cover_x.get(), 20., 100., 80.]],
                opacity: 1.,
                interactive: true,
            }]
        }

        fn paint_scene(
            &mut self,
            scene: &mut Scene,

            _: &mut TextContext,
            _: (u32, u32),
            scale: f64,
        ) {
            *scene = Scene::new();
            if self.mounted || self.invalid.get() {
                scene.erase(
                    kurbo::Affine::scale(scale),
                    &kurbo::Rect::new(20., 20., 100., 80.),
                    if self.invalid.get() { -1. } else { 1. },
                );
            }
        }

        fn base_color(&self) -> Color {
            Color::WHITE
        }
    }

    struct RecordingHost {
        key: EmbeddedViewKey,
        ready: Rc<Cell<bool>>,
        updates: Rc<RefCell<Vec<Vec<EmbeddedViewPlacement>>>>,
    }
    impl EmbeddedViewHost for RecordingHost {
        fn mounted_views(&self) -> Vec<EmbeddedViewKey> {
            self.ready.get().then_some(self.key).into_iter().collect()
        }

        fn place_views(&mut self, placements: &[EmbeddedViewPlacement], _: f64) {
            self.updates.borrow_mut().push(placements.to_vec());
        }
    }

    let key = EmbeddedViewKey::from_parts(1, 1).unwrap();
    let invalid = Rc::new(Cell::new(false));
    let ready = Rc::new(Cell::new(true));
    let cover_x = Rc::new(Cell::new(40.));
    let mut app = App::with_options(
        Box::new(SourceProbe {
            key,
            mounted: false,
            invalid: invalid.clone(),
            cover_x: cover_x.clone(),
        }),
        WindowOptions::new()
            .initial_inner_size(160, 120)
            .background(plico_renderer::platform::WindowBackground::Transparent),
    );
    let window = app.window_key;
    let mut driver = X11Loop::connect().unwrap();
    driver.open(window, app.window_options.clone()).unwrap();
    app.native_host = Some(native::Services::attach(&driver, &mut app));
    let updates = Rc::new(RefCell::new(Vec::new()));
    app.embedded_views = Some(embedded_views::EmbeddedViews::new(Box::new(
        RecordingHost {
            key,
            ready: ready.clone(),
            updates: updates.clone(),
        },
    )));
    let mut draw = |app: &mut App| {
        driver.request_redraw(window);
        driver.tick(window, app)
    };
    draw(&mut app).unwrap();
    assert_eq!(updates.borrow().len(), 1);
    cover_x.set(45.);
    invalid.set(true);
    assert!(draw(&mut app).is_err());
    assert_eq!(updates.borrow().len(), 1);
    invalid.set(false);
    draw(&mut app).unwrap();
    assert_eq!(updates.borrow()[1][0].covers[0][0], 45.);
    cover_x.set(55.);
    draw(&mut app).unwrap();
    assert_eq!(updates.borrow()[2][0].covers[0][0], 55.);
    draw(&mut app).unwrap();
    assert_eq!(updates.borrow().len(), 3);
    ready.set(false);
    assert!(app.poll_background_work());
    draw(&mut app).unwrap();
    assert!(updates.borrow()[3].is_empty());
    ready.set(true);
    draw(&mut app).unwrap();
    app.embedded_views.take();
    assert_eq!(updates.borrow().len(), 6);
    assert!(updates.borrow()[5].is_empty());
}
