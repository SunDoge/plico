use kurbo::Shape;

use plico_tree::testing::prelude::*;

const SPAN: Duration = Duration::from_millis(200);
const HALF: Duration = Duration::from_millis(100);
const LINEAR: Animation = Animation::tween(SPAN, Easing::Linear);

#[derive(Default)]
struct Card {
    expanded: bool,
    unbound: bool,
    calls: usize,
    spring: bool,
}

impl TreeView for Card {
    #[rustfmt::skip]
    fn show(&mut self, ui: &mut Ui<'_>) {
        self.calls += 1;
        let (x, w, h, pad) = if self.expanded { (120., 200., 100., 24.) } else { (20., 100., 60., 4.) };
        let animation = if self.spring { Animation::SMOOTH } else { LINEAR };
        column().size_full().show(ui, |ui| {
            let card = column().absolute(x, 30.).size(w, h).padding(pad).background(Color::Accent).clip(true)
                .translate(5., 0.).group("Panel");
            let card = if self.unbound { card } else { card.animate_layout(animation).animate_style(animation) };
            card.show(ui, |ui| {
                ui.animate_positions(animation, |ui| {
                    button("Target").size(60., 30.).show(ui);
                });
            });
        });
    }
}

#[test]
fn final_layout_once_then_move_paint_hits_and_semantics_together() {
    let mut ui = TreeTester::new(Card::default());
    let first = ui.expect("Panel");
    assert_eq!(first.bounds, [25., 30., 125., 90.]);
    assert!(!ui.frame_pending());
    ui.update(|card| card.expanded = true);
    let calls = ui.view().calls;
    assert!(ui.source.tree.target_motion_pending(first.id));
    assert_eq!(ui.expect("Panel").bounds, first.bounds);
    assert_eq!(ui.expect("Target").bounds, [29., 34., 89., 64.]);
    ui.advance(HALF);
    assert_eq!(ui.view().calls, calls);
    assert_eq!(ui.source.tree.last_layout_runs(), 0);
    let mid = ui.expect("Panel");
    assert_eq!(mid.bounds, [75., 30., 225., 110.]);
    let target = ui.expect("Target");
    assert_eq!(target.bounds, [89., 44., 149., 74.]);
    assert_eq!(
        ui.source.hit_test(Point { x: 90., y: 45. }).unwrap().raw(),
        target.id
    );
    assert!(ui.scene.any_command(|cmd| {
        matches!(cmd, PaintCommand::Fill { transform, shape, .. }
            if transform.as_coeffs()[4] == 75. && shape.bounding_box().width() == 150.)
    }));
    ui.update(|card| card.expanded = false);
    assert_eq!(ui.expect("Panel").bounds, mid.bounds);
    assert_eq!(ui.expect("Target").bounds, target.bounds);
    ui.advance(SPAN);
    assert_eq!(ui.expect("Panel").bounds, first.bounds);
    assert_eq!(ui.source.tree.last_layout_runs(), 0);
    assert!(!ui.frame_pending());
}

#[test]
fn window_resize_reduced_motion_and_removing_binding_cancel_the_flight() {
    for mode in 0..3 {
        let mut ui = TreeTester::new(Card::default());
        ui.update(|card| card.expanded = true);
        ui.advance(HALF);
        match mode {
            0 => ui.resize(701, 501),
            1 => {
                ui.set_reduced_motion(true);
            }
            _ => {
                ui.update(|card| card.unbound = true);
            }
        }
        let card = ui.expect("Panel");
        assert_eq!(card.bounds, [125., 30., 325., 130.]);
        if mode != 2 {
            assert!(!ui.frame_pending());
        }
    }
}

#[test]
fn spring_reversal_keeps_momentum() {
    let mut ui = TreeTester::new(Card {
        spring: true,
        ..Default::default()
    });
    ui.update(|card| card.expanded = true);
    ui.advance(Duration::from_millis(50));
    let mid = ui.expect("Panel").bounds;
    assert!(mid[0] > 25.);
    ui.update(|card| card.expanded = false);
    assert_eq!(ui.expect("Panel").bounds, mid);
    ui.advance(Duration::from_millis(1));
    assert!(ui.expect("Panel").bounds[0] > mid[0]);
    assert!(ui.settle_for(200, Duration::from_millis(16)));
    assert_eq!(ui.expect("Panel").bounds, [25., 30., 125., 90.]);
}

#[component]
#[rustfmt::skip]
fn reorderable(labels: &mut Vec<&'static str>, ui: &mut Ui<'_>) {
    column().show(ui, |ui| {
        ui.animate_positions(LINEAR, |items| {
            for label in labels.iter() {
                button(*label).key(label).size(90., 40.).show(items);
            }
        });
    });
}

#[test]
fn reorder_and_remove_use_stable_keys_and_drop_pending_motion() {
    let mut ui = TreeTester::new(TestState::new(vec!["A", "B", "C"], reorderable));
    let first = ui.expect("A");
    ui.set_model(vec!["C", "B", "A", "D"]);
    assert_eq!(ui.expect("A").bounds, first.bounds);
    assert_eq!(ui.expect("D").bounds[1], 120.);
    ui.advance(HALF);
    assert_eq!(ui.expect("A").id, first.id);
    assert_eq!(ui.expect("A").bounds[1], 40.);
    assert_eq!(ui.source.tree.last_layout_runs(), 0);
    ui.set_model(vec![]);
    assert!(!ui.frame_pending());
    assert!(ui.find("A").is_none());
}

#[test]
fn scroll_is_independent_of_local_layout_motion() {
    struct Content(f32, f32);
    impl TreeView for Content {
        #[rustfmt::skip]
        fn show(&mut self, ui: &mut Ui<'_>) {
            scroll().size(240., 140.).scroll_to(self.0).show(ui, |ui| {
                box_().height(self.1).show(ui);
                column().size(120., 40.).animate_layout(LINEAR).group("Row").show_empty(ui);
                box_().height(500.).show(ui);
            });
        }
    }
    let mut ui = TreeTester::with_viewport(Content(0., 60.), (240., 140.));
    ui.update(|v| v.0 = 20.);
    let row = ui.expect("Row");
    assert_eq!(row.bounds[1], 40.);
    assert!(!ui.source.tree.target_motion_pending(row.id));
    ui.update(|v| v.1 = 100.);
    assert_eq!(ui.expect("Row").bounds[1], 40.);
    ui.advance(HALF);
    assert_eq!(ui.expect("Row").bounds[1], 60.);
    ui.update(|v| v.0 = 25.);
    assert_eq!(ui.expect("Row").bounds[1], 55.);
    ui.advance(HALF);
    assert_eq!(ui.expect("Row").bounds[1], 75.);
}

#[test]
fn centered_wrapper_motion_is_included_once_in_box_paint() {
    #[rustfmt::skip]
    fn draw_centered(width: &mut f32, ui: &mut Ui<'_>) {
        column().size_full().align(Align::Center).child(
            row().child(box_().size(*width, 30.).background(Color::Accent).animate_layout(LINEAR))).show(ui);
    }
    let mut ui = TreeTester::render_with((800., 600.), 80., draw_centered);
    let edge = |ui: &TreeTester<TestState<f32>>| {
        ui.scene
            .find_command_map(|command| {
                if let PaintCommand::Fill {
                    shape, transform, ..
                } = command
                {
                    let rect = transform.transform_rect_bbox(shape.bounding_box());
                    if rect.height() == 30. {
                        return Some((rect.x0, rect.x1));
                    }
                }
                None
            })
            .unwrap()
    };
    assert_eq!(edge(&ui), (360., 440.));
    ui.set_model(160.);
    assert_eq!(edge(&ui), (360., 440.));
    ui.advance(HALF);
    assert_eq!(edge(&ui), (340., 460.));
    assert_eq!(ui.source.tree.last_layout_runs(), 0);
    ui.advance(HALF);
    assert_eq!(edge(&ui), (320., 480.));
}
