use std::time::Duration;

use gallery::component_preview::{ComponentPreview, PreviewView};
use plico_renderer::{FrameSource, PaintCommand, PrimitiveShape, UiEvent, WindowMetrics};
use plico_tree::{Theme, TreeTester};

fn pill(ui: &TreeTester<PreviewView>) -> (f64, f64) {
    ui.scene
        .flattened()
        .commands
        .iter()
        .find_map(|command| {
            let PaintCommand::Fill {
                shape, transform, ..
            } = command
            else {
                return None;
            };
            let Some(PrimitiveShape::RoundedRect(rect)) = shape.primitive() else {
                return None;
            };
            if shape.snaps_to_pixels() || rect.height() != 47. {
                return None;
            }
            let x = (*transform * plico::drawing::Point::new(rect.rect().x0, 0.)).x;
            Some((x, rect.width()))
        })
        .expect("fractional tab pill")
}

#[test]
fn streak_tabs_retarget_without_a_jump_and_paint_without_layout() {
    let preview = ComponentPreview::from_slug("tabs--sakuga-streak").unwrap();
    let mut ui = TreeTester::new(preview.tree_view(Theme::light()).unwrap());
    let before = pill(&ui);
    assert_eq!(before.1, 76.);
    ui.click("Files");
    assert_eq!(pill(&ui), before);
    assert!(ui.has_text("Project files"));

    ui.advance(Duration::from_millis(55));
    let in_flight = pill(&ui);
    assert!(in_flight.0 > before.0 && in_flight.1 > before.1);
    assert_eq!(ui.source.tree.last_layout_runs(), 0);
    assert!(ui.frame_pending());

    ui.press_key("ArrowRight");
    assert_eq!(pill(&ui), in_flight);
    assert!(ui.has_text("Project notes"));
    ui.advance(Duration::from_millis(17));
    assert_ne!(pill(&ui), in_flight);
    assert_eq!(ui.source.tree.last_layout_runs(), 0);

    ui.source
        .handle_event(UiEvent::WindowMetrics(WindowMetrics {
            reduced_motion: true,
            ..WindowMetrics::default()
        }));
    ui.frame();
    assert_eq!(pill(&ui), (before.0 + 148., 76.));
    assert!(!ui.frame_pending());
}
