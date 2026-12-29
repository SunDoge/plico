use kurbo::{Point, Rect, Shape};

use plico_tree::testing::prelude::*;

#[derive(Default)]
struct Demo {
    checked: bool,
    locked: bool,
    metrics: Metrics,
    gap: Option<f32>,
    actions: usize,
}

impl TreeView for Demo {
    #[rustfmt::skip]
    fn show(&mut self, ui: &mut Ui<'_>) {
        let spacing = f32::from(ui.theme().metrics.space(2));
        column().align(Align::Start).gap(8.).show(ui, |ui| {
            let gap = ui.animate_to(self.gap.unwrap_or(spacing),
                Animation::tween(Duration::from_millis(140), Easing::EaseOut));
            if switch("Editable", &mut self.checked).disabled(self.locked).gap(gap).show(ui).changed() {
                self.actions += 1;
            }
            checkbox("Locked", &mut self.checked).disabled(true).show(ui);
        });
    }

    fn theme(&self) -> Theme {
        Theme {
            metrics: self.metrics,
            ..Theme::light()
        }
    }
}

fn setup() -> TreeTester<Demo> {
    TreeTester::with_viewport(Demo::default(), (400., 240.))
}

fn indicator(test: &TreeTester<Demo>, label: &str) -> Rect {
    let widget = test.expect(label).rect();
    test.scene
        .find_command_map(|command| match command {
            PaintCommand::Fill {
                transform, shape, ..
            } => {
                let shape = transform.transform_rect_bbox(shape.bounding_box());
                (shape.width() > 0. && shape.x0 == widget.x0 && widget.contains(shape.center()))
                    .then_some(shape)
            }
            _ => None,
        })
        .expect("expected toggle track")
}

fn label_origin(test: &TreeTester<Demo>, label: &str) -> Point {
    let widget = test.expect(label).rect();
    test.scene
        .find_command_map(|command| match command {
            PaintCommand::GlyphRun { transform, .. } => {
                let origin = *transform * Point::ORIGIN;
                widget.contains(origin).then_some(origin)
            }
            _ => None,
        })
        .expect("expected toggle label")
}

#[test]
fn keyboard_and_semantic_actions_apply_final_disabled_config_and_toggle_once() {
    let mut test = setup();
    test.press_key("Tab");
    let editable = test.node_id(SemanticRole::Switch, "Editable");
    test.assert_focused(editable);
    test.press_key("Space");
    assert!(test.view().checked);
    assert_eq!(test.view().actions, 1);
    let semantics = test.semantics();
    let locked = semantics.expect_node(SemanticRole::CheckBox, "Locked");
    assert!(locked.disabled);
    assert_eq!(locked.states.checked, Some(SemanticToggleState::On));
    assert!(!test.handle_action(SemanticAction::Click { target: locked.id }));
    test.press_key("Tab");
    test.assert_focused(editable);
    test.update(|view| view.locked = true);
    assert!(test.source.focused().is_none());
    test.press_key("Space");
    assert_eq!(test.view().actions, 1);
}

#[test]
fn density_changes_indicator_and_label_geometry_together() {
    let mut test = setup();
    test.set_reduced_motion(true);
    let full = indicator(&test, "Editable");
    assert_eq!(full.size(), kurbo::Size::new(36., 20.));
    assert_eq!(label_origin(&test, "Editable").x - full.x0, 44.);
    assert_eq!(indicator(&test, "Locked").width(), 16.);
    test.update(|view| view.metrics = Metrics::compact());
    assert_eq!(indicator(&test, "Editable").size(), full.size());
    assert_eq!(indicator(&test, "Locked").width(), 16.);
    test.update(|view| view.metrics.spacing = 3);
    let compact = indicator(&test, "Editable");
    assert_eq!(compact.size(), kurbo::Size::new(27., 15.));
    assert_eq!(label_origin(&test, "Editable").x - compact.x0, 33.);
    assert!((15.0..36.0).contains(&test.expect("Editable").rect().height()));
    assert_eq!(indicator(&test, "Locked").width(), 12.);
    assert!(!test.frame_pending());
}

#[test]
fn animated_gap_keeps_the_indicator_anchored_to_padding() {
    let mut test = setup();
    let track = indicator(&test, "Editable");
    let start = label_origin(&test, "Editable").x;
    test.update(|view| view.gap = Some(20.));
    assert_eq!(label_origin(&test, "Editable").x, start);
    test.advance(Duration::from_millis(70));
    let mid = label_origin(&test, "Editable").x;
    assert!(mid > start && mid < track.x1 + 20.);
    assert_eq!(indicator(&test, "Editable"), track);
    test.advance(Duration::from_millis(70));
    assert_eq!(label_origin(&test, "Editable").x, track.x1 + 20.);
    assert!(!test.frame_pending());
}
