#[path = "../../../tests/support/key.rs"]
mod key_events;
#[path = "../../../tests/support/pointer.rs"]
mod pointer_events;
use plico_renderer::{
    FrameSource, Modifiers, Point, PointerButton, PointerPhase, SemanticAction, SemanticRole,
    UiEvent,
};
use plico_tree::{Size, TreeTester, prelude::*};
#[derive(Default)]
struct Demo {
    value: f64,
    vertical: bool,
    disabled: bool,
    changes: usize,
    shows: usize,
}
impl TreeView for Demo {
    fn show(&mut self, ui: &mut Ui<'_>) {
        self.shows += 1;
        column().padding(20.).gap(10.).show(ui, |ui| {
            text_fmt(format_args!("Value {:.0}", self.value)).show(ui);
            if slider("Volume", &mut self.value, 0.0..=10.0)
                .step(0.5)
                .vertical(self.vertical)
                .disabled(self.disabled)
                .show(ui)
                .changed()
            {
                self.changes += 1;
            }
        });
    }
}
fn key(name: &str) -> UiEvent {
    key_events::press(name, Modifiers::empty())
}
fn pointer(phase: PointerPhase, x: f64, y: f64) -> UiEvent {
    pointer_events::event(
        phase,
        Point { x, y },
        Some(PointerButton::Primary),
        1,
        Modifiers::empty(),
    )
}
fn node(ui: &TreeTester<Demo>) -> plico_renderer::SemanticNode {
    ui.semantics()
        .node_by_role(SemanticRole::Slider, "Volume", None)
        .unwrap()
        .clone()
}
#[test]
fn drag_capture_keyboard_and_assistive_actions_update_controlled_value_once() {
    let mut ui = TreeTester::with_viewport(Demo::default(), Size::new(400., 300.));
    let n = node(&ui);
    let [x0, y0, x1, y1] = n.bounds;
    let y = (y0 + y1) as f64 / 2.;
    ui.source
        .handle_event(pointer(PointerPhase::Down, (x0 + x1) as f64 / 2., y));
    ui.frame();
    assert_eq!(ui.view().value, 5.);
    assert_eq!(ui.view().changes, 1);
    assert_eq!(node(&ui).numeric_value, Some(5.));
    assert!(
        !ui.source
            .handle_event(pointer(PointerPhase::Move, f64::NAN, y))
            .handled
    );
    assert_eq!(ui.view().value, 5.);
    ui.source.handle_event(pointer(PointerPhase::Move, 700., y));
    ui.frame();
    assert_eq!(ui.view().value, 10.);
    ui.source.handle_event(pointer(PointerPhase::Up, 700., y));
    ui.frame();
    ui.source.handle_event(key("Home"));
    ui.frame();
    assert_eq!(ui.view().value, 0.);
    for _ in 0..3 {
        ui.source.handle_event(key("ArrowRight"));
    }
    ui.frame();
    assert_eq!(ui.view().value, 1.5);
    assert!(
        ui.source
            .handle_semantic_action(SemanticAction::SetNumericValue {
                target: n.id,
                value: 3.3
            })
    );
    ui.frame();
    assert_eq!(ui.view().value, 3.5);
    assert!(
        ui.source
            .handle_semantic_action(SemanticAction::Increment { target: n.id })
    );
    ui.frame();
    assert_eq!(ui.view().value, 4.);
    assert!(
        !ui.source
            .handle_semantic_action(SemanticAction::SetNumericValue {
                target: n.id,
                value: f64::NAN
            })
    );
    ui.source.update(|view| view.disabled = true);
    ui.frame();
    assert!(
        !ui.source
            .handle_semantic_action(SemanticAction::Increment { target: n.id })
    );
    assert_eq!(ui.view().value, 4.);
}
#[test]
fn vertical_values_and_paint_only_updates_do_not_relayout() {
    let mut ui = TreeTester::with_viewport(
        Demo {
            vertical: true,
            ..Default::default()
        },
        Size::new(400., 300.),
    );
    let n = node(&ui);
    assert_eq!(n.states.slider_vertical, Some(true));
    let [x0, y0, x1, _] = n.bounds;
    let x = (x0 + x1) as f64 / 2.;
    ui.source
        .handle_event(pointer(PointerPhase::Down, x, y0 as f64 + 8.));
    ui.frame();
    assert_eq!(ui.view().value, 10.);
    ui.source
        .handle_event(pointer(PointerPhase::Cancel, x, y0 as f64 + 8.));
    ui.frame();
    assert!(
        ui.source
            .handle_semantic_action(SemanticAction::Decrement { target: n.id })
    );
    ui.frame();
    assert_eq!(ui.view().value, 9.5);
    assert_eq!(ui.source.tree.last_layout_runs(), 0);
}

#[test]
fn pressed_feedback_runs_in_the_host_without_redeclaring_or_relayout() {
    let mut ui = TreeTester::with_viewport(Demo::default(), Size::new(400., 300.));
    let n = node(&ui);
    let [x0, y0, _, y1] = n.bounds;
    let thumb_width = |ui: &TreeTester<Demo>| {
        use kurbo::Shape as _;
        ui.scene
            .flattened()
            .commands
            .into_iter()
            .find_map(|command| {
                if let plico_renderer::PaintCommand::Stroke { shape, style, .. } = command
                    && style.width == 1.5
                {
                    return Some(shape.into_bez_path().bounding_box().width());
                }
                None
            })
            .unwrap()
    };
    let idle = thumb_width(&ui);
    ui.source.handle_event(pointer(
        PointerPhase::Down,
        x0 as f64 + 8.,
        (y0 + y1) as f64 / 2.,
    ));
    ui.frame();
    assert!(ui.source.has_anim());
    let shows = ui.view().shows;
    ui.advance(std::time::Duration::from_millis(70));
    assert!(thumb_width(&ui) > idle);
    assert_eq!(ui.view().shows, shows);
    assert_eq!(ui.source.tree.last_layout_runs(), 0);
    ui.source.handle_event(pointer(
        PointerPhase::Up,
        x0 as f64 + 8.,
        (y0 + y1) as f64 / 2.,
    ));
    ui.frame();
    ui.advance(std::time::Duration::from_millis(150));
    assert!(!ui.source.has_anim());
    assert_eq!(thumb_width(&ui), idle);
    assert_eq!(ui.view().value, 0.);
}
