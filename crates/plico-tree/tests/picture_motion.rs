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
            PaintCommand::Svg { transform, .. } => Some(transform.as_coeffs()[0]),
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
