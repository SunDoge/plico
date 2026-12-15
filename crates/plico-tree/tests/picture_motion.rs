use std::time::Duration;

use plico::{ImageAsset, SvgAsset};
use plico_renderer::{FrameSource, PaintCommand, SemanticRole, UiEvent, WindowMetrics};
use plico_tree::{TreeTester, prelude::*};

static SHORE: ImageAsset =
    ImageAsset::new(include_bytes!("../../../apps/framebank/assets/shore.jpg"));
static RIDGE: ImageAsset =
    ImageAsset::new(include_bytes!("../../../apps/framebank/assets/ridge.jpg"));
static SQUARE: SvgAsset = SvgAsset::new(
    r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><rect width="10" height="10" fill="currentColor"/></svg>"#,
);
static CIRCLE: SvgAsset = SvgAsset::new(
    r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><circle cx="5" cy="5" r="5" fill="currentColor"/></svg>"#,
);

#[derive(Default)]
struct Demo {
    changed: bool,
    declarations: usize,
}

impl TreeView for Demo {
    fn show(&mut self, ui: &mut Ui<'_>) {
        self.declarations += 1;
        let (photo, symbol, label) = if self.changed {
            (&RIDGE, &CIRCLE, "Circle")
        } else {
            (&SHORE, &SQUARE, "Square")
        };
        column().align(Align::Center).show(ui, |ui| {
            image(photo)
                .size(64., 64.)
                .cover(true)
                .radius(8.)
                .content_transition()
                .show(ui);
            icon(symbol)
                .size(40., 40.)
                .aria_label(label)
                .content_transition()
                .show(ui);
        });
    }
}

fn photo_alphas(tester: &TreeTester<Demo>) -> Vec<f32> {
    tester
        .scene
        .flattened()
        .commands
        .iter()
        .filter_map(|command| match command {
            PaintCommand::Fill {
                brush: peniko::Brush::Image(brush),
                ..
            } => Some(brush.sampler.alpha),
            _ => None,
        })
        .collect()
}

fn icon_scales(tester: &TreeTester<Demo>) -> Vec<f64> {
    tester
        .scene
        .flattened()
        .commands
        .iter()
        .filter_map(|command| match command {
            PaintCommand::FilteredPicture {
                source: plico_renderer::PictureSource::Svg(_),
                transform,
                ..
            } => Some(transform.as_coeffs()[0]),
            _ => None,
        })
        .collect()
}

fn change(tester: &mut TreeTester<Demo>) {
    tester.source.update(|view| view.changed = true);
    tester.frame();
    assert!(tester.frame_pending());
}

#[test]
fn replacements_sample_in_paint_and_clear_after_settling() {
    let mut tester = TreeTester::new(Demo::default());
    assert_eq!(photo_alphas(&tester), [1.]);
    assert_eq!(icon_scales(&tester), [4.]);
    assert!(!tester.frame_pending());
    change(&mut tester);
    // No extra node or duplicate name is exposed for the outgoing icon.
    let semantics = tester.semantics();
    let images: Vec<_> = semantics
        .nodes
        .iter()
        .filter(|node| node.role == SemanticRole::Image)
        .collect();
    assert_eq!(images.len(), 1);
    assert_eq!(images[0].label.as_deref(), Some("Circle"));
    assert_eq!(photo_alphas(&tester), [1.]);

    let declarations = tester.view().declarations;
    tester.advance(Duration::from_millis(60));
    let alphas = photo_alphas(&tester);
    let scales = icon_scales(&tester);
    assert_eq!(alphas.len(), 2);
    assert!((alphas.iter().sum::<f32>() - 1.).abs() < 1e-6);
    assert!(alphas.iter().all(|alpha| (0. ..1.).contains(alpha)));
    assert_eq!(scales.len(), 2);
    assert!(scales.iter().all(|scale| (2. ..4.).contains(scale)));

    tester.advance(Duration::from_secs(1));
    assert_eq!(photo_alphas(&tester), [1.]);
    assert_eq!(icon_scales(&tester), [4.]);
    assert_eq!(tester.view().declarations, declarations);
    assert!(!tester.frame_pending());
}

#[test]
fn reduced_motion_preserves_the_fade_at_full_icon_size() {
    let mut tester = TreeTester::new(Demo::default());
    tester
        .source
        .handle_event(UiEvent::WindowMetrics(WindowMetrics {
            reduced_motion: true,
            ..WindowMetrics::default()
        }));
    tester.frame();
    change(&mut tester);
    tester.advance(Duration::from_millis(60));
    assert_eq!(icon_scales(&tester), [4., 4.]);
    assert_eq!(photo_alphas(&tester).len(), 2);
    assert!(tester.settle_for(40, Duration::from_millis(16)));
}

#[test]
fn a_shared_image_reverses_at_the_presented_position_without_redeclaring() {
    use plico::SpringOptions;
    use plico_renderer::PaintCommand;
    use plico_tree::widgets::SharedImage;

    #[derive(Default)]
    struct Route {
        shared: SharedImage,
        detail: bool,
        shift: f32,
        declarations: usize,
    }

    impl TreeView for Route {
        fn show(&mut self, ui: &mut Ui<'_>) {
            self.declarations += 1;
            column().size_full().show(ui, |ui| {
                let picture = image(&SHORE).cover(true).shared_element(&self.shared);
                if self.detail {
                    picture.absolute(250., 100.).size(360., 240.).show(ui);
                } else {
                    picture
                        .absolute(20. + self.shift, 40.)
                        .size(120., 90.)
                        .show(ui);
                }
                box_()
                    .absolute(135., 40.)
                    .size(120., 90.)
                    .background(Color::Accent)
                    .show(ui);
            });
        }
    }

    fn clip_bounds(t: &TreeTester<Route>) -> kurbo::Rect {
        use kurbo::Shape;
        t.scene
            .flattened()
            .commands
            .iter()
            .find_map(|command| match command {
                PaintCommand::PushClip { clip, transform } => {
                    Some(transform.transform_rect_bbox(clip.bounding_box()))
                }
                _ => None,
            })
            .unwrap()
    }

    let mut t = TreeTester::new(Route::default());
    t.source.update(|view| view.shift = 18.);
    t.frame();
    let thumbnail = clip_bounds(&t);
    assert_eq!(thumbnail.x0, 38.);
    t.source.update(|view| {
        view.shared.retarget(SpringOptions::SMOOTH);
        view.detail = true;
    });
    t.frame();
    assert_eq!(clip_bounds(&t), thumbnail);
    assert!(t.frame_pending());
    let declarations = t.view().declarations;
    t.advance(Duration::from_millis(70));
    let moving = clip_bounds(&t);
    assert!(moving.x0 > thumbnail.x0 && moving.x0 < 250.);
    let scene = t.scene.flattened();
    let clip = scene
        .commands
        .iter()
        .position(|command| matches!(command, PaintCommand::PushClip { .. }))
        .unwrap();
    let sibling = scene
        .commands
        .iter()
        .rposition(|command| {
            matches!(
                command,
                PaintCommand::Fill {
                    brush: peniko::Brush::Solid(_),
                    ..
                }
            )
        })
        .unwrap();
    assert!(clip > sibling, "the flight paints above ordinary siblings");
    assert_eq!(t.view().declarations, declarations);

    t.source.update(|view| {
        view.shared.retarget(SpringOptions::SMOOTH);
        view.detail = false;
    });
    t.frame();
    assert!((clip_bounds(&t).x0 - moving.x0).abs() < 0.01);
    assert!(t.frame_pending());
    assert!(t.settle_for(120, Duration::from_millis(16)));
    assert_eq!(clip_bounds(&t), thumbnail);

    t.source.handle_event(UiEvent::WindowMetrics(WindowMetrics {
        reduced_motion: true,
        ..WindowMetrics::default()
    }));
    t.source.update(|view| {
        view.shared.retarget(SpringOptions::SMOOTH);
        view.detail = true;
    });
    t.frame();
    assert_eq!(clip_bounds(&t), kurbo::Rect::new(250., 100., 610., 340.));
    assert!(!t.frame_pending());
}

#[test]
fn svg_spin_uses_the_paint_clock_across_redeclarations() {
    struct Spinner {
        period: Duration,
        declarations: usize,
    }
    impl TreeView for Spinner {
        fn show(&mut self, ui: &mut Ui<'_>) {
            self.declarations += 1;
            icon(&SQUARE)
                .size(24., 24.)
                .rotate(30.)
                .spin(self.period)
                .show(ui);
        }
    }
    fn ticks(t: &TreeTester<Spinner>) -> u16 {
        t.scene
            .flattened()
            .commands
            .iter()
            .find_map(|cmd| match cmd {
                PaintCommand::FilteredPicture {
                    source:
                        plico_renderer::PictureSource::SpinningSvg(_, ticks)
                        | plico_renderer::PictureSource::RotatedSvg(_, ticks),
                    ..
                } => Some(*ticks),
                _ => None,
            })
            .unwrap()
    }
    let mut t = TreeTester::new(Spinner {
        period: Duration::from_secs(1),
        declarations: 0,
    });
    let initial = t.view().declarations;
    assert_eq!(ticks(&t), 30 * 16);
    assert!(t.frame_pending());
    t.advance(Duration::from_millis(250));
    assert_eq!(ticks(&t), 120 * 16);
    assert_eq!(t.view().declarations, initial);
    assert_eq!(t.source.tree.last_layout_runs(), 0);
    t.source.update(|_| {});
    t.frame();
    assert_eq!(ticks(&t), 120 * 16);
    t.advance(Duration::from_millis(750));
    assert_eq!(ticks(&t), 30 * 16);
    t.source.update(|view| view.period = Duration::ZERO);
    t.frame();
    assert!(!t.frame_pending());
    t.source.handle_event(UiEvent::WindowMetrics(WindowMetrics {
        reduced_motion: true,
        ..WindowMetrics::default()
    }));
    t.source.update(|view| view.period = Duration::from_secs(1));
    t.frame();
    assert_eq!(ticks(&t), 30 * 16);
    assert!(!t.frame_pending());
}
