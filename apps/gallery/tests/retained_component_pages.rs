use gallery::{Page, retained_gallery::RetainedGallery};
use plico_renderer::{FrameSource, SemanticAction, SemanticRole};
use plico_tree::TreeTester;

fn page(page: Page) -> TreeTester<RetainedGallery> {
    let mut gallery = RetainedGallery::default();
    gallery.shell.navigation.go(page);
    let mut tester = TreeTester::new(gallery);
    tester.resize(1600, 1000);
    tester
}

fn activate(tester: &mut TreeTester<RetainedGallery>, role: SemanticRole, label: &str) {
    let target = tester
        .semantics()
        .node_by_role(role, label, None)
        .unwrap()
        .id;
    assert!(
        tester
            .source
            .handle_semantic_action(SemanticAction::Click { target })
    );
    tester.frame();
}

fn set_value(tester: &mut TreeTester<RetainedGallery>, label: &str, value: f64) {
    let target = tester
        .semantics()
        .node_by_role(SemanticRole::Slider, label, None)
        .unwrap()
        .id;
    assert!(
        tester
            .source
            .handle_semantic_action(SemanticAction::SetNumericValue { target, value })
    );
    tester.frame();
}

#[test]
fn component_kit_preserves_both_corner_geometries() {
    let mut tester = page(Page::ComponentKit);
    activate(&mut tester, SemanticRole::Tab, "Corners");
    set_value(&mut tester, "Corner smoothing", 0.35);

    use plico::drawing::Rect;
    use plico_renderer::{
        ContinuousBox, PaintCommand, corner_shape::corner_shape, style::CornerRadii,
    };
    let scene = tester.scene.flattened();
    let rect = Rect::new(0., 0., 300., 160.);
    let circular = corner_shape(rect, CornerRadii::uniform(28.), 0.);
    let continuous = ContinuousBox {
        rect,
        radius: 28.,
        smoothing: 0.35,
        width: 0.,
    };
    let fills = || {
        scene.commands.iter().filter_map(|command| match command {
            PaintCommand::Fill { shape, .. } => Some(shape),
            _ => None,
        })
    };
    assert!(fills().any(|shape| *shape == circular));
    assert!(fills().any(|shape| shape.continuous_geometry() == Some(continuous)));
}

#[test]
fn cui_calendar_uses_a_round_selected_day() {
    let tester = page(Page::CuiShowcase);
    let semantics = tester.semantics();
    let day = semantics
        .node_by_role(SemanticRole::Button, "17", None)
        .unwrap();
    let [left, top, right, bottom] = day.bounds;
    assert_eq!((right - left, bottom - top), (28., 28.));
    assert_eq!(day.states.selected, Some(true));
    use plico::drawing::Rect;
    use plico_renderer::{PaintCommand, PrimitiveShape};
    let bounds = Rect::new(left.into(), top.into(), right.into(), bottom.into());
    assert!(tester.scene.flattened().commands.iter().any(|command| {
        matches!(command, PaintCommand::Fill { transform, shape, .. }
            if matches!(shape.primitive(), Some(PrimitiveShape::RoundedRect(rect))
                if rect.radii().as_single_radius() == Some(14.)
                    && transform.transform_rect_bbox(rect.rect()) == bounds))
    }));
}

#[test]
fn cui_reselecting_the_active_segment_keeps_layout_and_text_geometry() {
    let mut tester = page(Page::CuiShowcase);
    let before = tester
        .semantics()
        .node_by_role(SemanticRole::RadioButton, "Team only", None)
        .unwrap()
        .clone();
    assert_eq!(before.states.selected, Some(true));
    activate(&mut tester, SemanticRole::RadioButton, "Team only");
    let after = tester
        .semantics()
        .node_by_role(SemanticRole::RadioButton, "Team only", None)
        .unwrap()
        .clone();
    assert_eq!((after.id, after.bounds), (before.id, before.bounds));
    assert_eq!(tester.source.tree.last_layout_runs(), 0);
}
