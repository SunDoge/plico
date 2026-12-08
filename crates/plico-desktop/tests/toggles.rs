use std::time::Duration;

use kurbo::{Point, Rect, Shape};
use plico::{Animation, DisplayPreferences, Easing};
use plico_renderer::{
    FrameSource, PaintCommand, SemanticAction, SemanticRole, SemanticToggleState,
};
use plico_tree::{Size, TreeTester, prelude::*};

#[derive(Default)]
struct Demo {
    checked: bool,
    locked: bool,
    metrics: Metrics,
    gap: Option<f32>,
    actions: usize,
}

impl TreeView for Demo {
    fn show(&mut self, ui: &mut Ui<'_>) {
        let spacing = f32::from(ui.theme().metrics.space(2));
        column().align(Align::Start).gap(8.).show(ui, |ui| {
            let gap = ui.animate_to(
                self.gap.unwrap_or(spacing),
                Animation::tween(Duration::from_millis(140), Easing::EaseOut),
            );
            if switch("Editable", &mut self.checked)
                .disabled(self.locked)
                .gap(gap)
                .show(ui)
                .changed()
            {
                self.actions += 1;
            }
            checkbox("Locked", &mut self.checked)
                .disabled(true)
                .show(ui);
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
    TreeTester::with_viewport(Demo::default(), Size::new(400., 240.))
}

fn bounds(test: &TreeTester<Demo>, label: &str) -> Rect {
    let [x0, y0, x1, y1] = test.find(label).unwrap().bounds.map(f64::from);
    Rect::new(x0, y0, x1, y1)
}

fn indicator(test: &TreeTester<Demo>, label: &str) -> Rect {
    let widget = bounds(test, label);
    test.scene
        .flattened()
        .commands
        .iter()
        .find_map(|command| match command {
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
    let widget = bounds(test, label);
    test.scene
        .flattened()
        .commands
        .iter()
        .find_map(|command| match command {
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
    let editable = test
        .semantics()
        .node_by_role(SemanticRole::Switch, "Editable", None)
        .unwrap()
        .id;
    assert_eq!(test.semantics().focus, Some(editable));
    test.press_key("Space");
    assert!(test.view().checked);
    assert_eq!(test.view().actions, 1);
    let semantics = test.semantics();
    let locked = semantics
        .node_by_role(SemanticRole::CheckBox, "Locked", None)
        .unwrap();
    assert!(locked.disabled);
    assert_eq!(locked.states.checked, Some(SemanticToggleState::On));
    assert!(
        !test
            .source
            .handle_semantic_action(SemanticAction::Click { target: locked.id })
    );
    test.press_key("Tab");
    assert_eq!(test.semantics().focus, Some(editable));
    test.source.update(|view| view.locked = true);
    test.frame();
    assert!(test.source.focused().is_none());
    test.press_key("Space");
    assert_eq!(test.view().actions, 1);
}

#[test]
fn density_changes_indicator_and_label_geometry_together() {
    let mut test = setup();
    test.source
        .tree
        .set_display_preferences(DisplayPreferences {
            reduce_motion: true,
            ..DisplayPreferences::default()
        });
    test.frame();
    let full = indicator(&test, "Editable");
    assert_eq!(full.size(), kurbo::Size::new(36., 20.));
    assert_eq!(label_origin(&test, "Editable").x - full.x0, 44.);
    assert_eq!(indicator(&test, "Locked").width(), 16.);
    test.source.update(|view| view.metrics = Metrics::compact());
    test.frame();
    assert_eq!(indicator(&test, "Editable").size(), full.size());
    assert_eq!(indicator(&test, "Locked").width(), 16.);
    test.source.update(|view| view.metrics.spacing = 3);
    test.frame();
    let compact = indicator(&test, "Editable");
    assert_eq!(compact.size(), kurbo::Size::new(27., 15.));
    assert_eq!(label_origin(&test, "Editable").x - compact.x0, 33.);
    assert!((15.0..36.0).contains(&bounds(&test, "Editable").height()));
    assert_eq!(indicator(&test, "Locked").width(), 12.);
    assert!(!test.frame_pending());
}

#[test]
fn animated_gap_keeps_the_indicator_anchored_to_padding() {
    let mut test = setup();
    let track = indicator(&test, "Editable");
    let start = label_origin(&test, "Editable").x;
    test.source.update(|view| view.gap = Some(20.));
    test.frame();
    assert_eq!(label_origin(&test, "Editable").x, start);
    test.advance(Duration::from_millis(70));
    let mid = label_origin(&test, "Editable").x;
    assert!(mid > start && mid < track.x1 + 20.);
    assert_eq!(indicator(&test, "Editable"), track);
    test.advance(Duration::from_millis(70));
    assert_eq!(label_origin(&test, "Editable").x, track.x1 + 20.);
    assert!(!test.frame_pending());
}
