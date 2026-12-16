use kurbo::Shape;
use std::time::Duration;

use plico_renderer::{PaintCommand, Point};
use plico_tree::{TreeTester, prelude::*};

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
    fn show(&mut self, ui: &mut Ui<'_>) {
        self.calls += 1;
        let (x, w, h, pad) = if self.expanded {
            (120., 200., 100., 24.)
        } else {
            (20., 100., 60., 4.)
        };
        let animation = if self.spring {
            Animation::SMOOTH
        } else {
            LINEAR
        };
        column().size_full().show(ui, |ui| {
            let card = column()
                .absolute(x, 30.)
                .size(w, h)
                .padding(pad)
                .background(Color::Accent)
                .clip(true)
                .translate(5., 0.)
                .group("Panel");
            let card = if self.unbound {
                card
            } else {
                card.animate_layout(animation).animate_style(animation)
            };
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
    let first = ui.find("Panel").unwrap();
    assert_eq!(first.bounds, [25., 30., 125., 90.]);
    assert!(!ui.frame_pending());
    ui.source.update(|card| card.expanded = true);
    ui.frame();
    let calls = ui.view().calls;
    assert!(ui.source.tree.target_motion_pending(first.id));
    assert_eq!(ui.find("Panel").unwrap().bounds, first.bounds);
    assert_eq!(ui.find("Target").unwrap().bounds, [29., 34., 89., 64.]);
    ui.advance(HALF);
    assert_eq!(ui.view().calls, calls);
    assert_eq!(ui.source.tree.last_layout_runs(), 0);
    let mid = ui.find("Panel").unwrap();
    assert_eq!(mid.bounds, [75., 30., 225., 110.]);
    let target = ui.find("Target").unwrap();
    assert_eq!(target.bounds, [89., 44., 149., 74.]);
    assert_eq!(
        ui.source.hit_test(Point { x: 90., y: 45. }).unwrap().raw(),
        target.id
    );
    assert!(ui.scene.flattened().commands.into_iter().any(|cmd| {
        matches!(cmd, PaintCommand::Fill { transform, shape, .. }
            if transform.as_coeffs()[4] == 75. && shape.bounding_box().width() == 150.)
    }));
    ui.source.update(|card| card.expanded = false);
    ui.frame();
    assert_eq!(ui.find("Panel").unwrap().bounds, mid.bounds);
    assert_eq!(ui.find("Target").unwrap().bounds, target.bounds);
    ui.advance(SPAN);
    assert_eq!(ui.find("Panel").unwrap().bounds, first.bounds);
    assert_eq!(ui.source.tree.last_layout_runs(), 0);
    assert!(!ui.frame_pending());
}

#[test]
fn window_resize_reduced_motion_and_removing_binding_cancel_the_flight() {
    for mode in 0..3 {
        let mut ui = TreeTester::new(Card::default());
        ui.source.update(|card| card.expanded = true);
        ui.frame();
        ui.advance(HALF);
        match mode {
            0 => ui.resize(701, 501),
            1 => {
                ui.source
                    .tree
                    .set_display_preferences(plico::DisplayPreferences {
                        reduce_motion: true,
                        ..Default::default()
                    });
                ui.frame();
            }
            _ => {
                ui.source.update(|card| card.unbound = true);
                ui.frame();
            }
        }
        let card = ui.find("Panel").unwrap();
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
    ui.source.update(|card| card.expanded = true);
    ui.frame();
    ui.advance(Duration::from_millis(50));
    let mid = ui.find("Panel").unwrap().bounds;
    assert!(mid[0] > 25.);
    ui.source.update(|card| card.expanded = false);
    ui.frame();
    assert_eq!(ui.find("Panel").unwrap().bounds, mid);
    ui.advance(Duration::from_millis(1));
    assert!(ui.find("Panel").unwrap().bounds[0] > mid[0]);
    assert!(ui.settle_for(200, Duration::from_millis(16)));
    assert_eq!(ui.find("Panel").unwrap().bounds, [25., 30., 125., 90.]);
}

struct List(Vec<&'static str>);

impl TreeView for List {
    #[component]
    fn show(&mut self, ui: &mut Ui<'_>) {
        column().show(ui, |ui| {
            ui.animate_positions(LINEAR, |items| {
                for label in &self.0 {
                    button(*label).key(label).size(90., 40.).show(items);
                }
            });
        });
    }
}

#[test]
fn reorder_and_remove_use_stable_keys_and_drop_pending_motion() {
    let mut ui = TreeTester::new(List(vec!["A", "B", "C"]));
    let first = ui.find("A").unwrap();
    ui.source.update(|list| list.0 = vec!["C", "B", "A", "D"]);
    ui.frame();
    assert_eq!(ui.find("A").unwrap().bounds, first.bounds);
    assert_eq!(ui.find("D").unwrap().bounds[1], 120.);
    ui.advance(HALF);
    assert_eq!(ui.find("A").unwrap().id, first.id);
    assert_eq!(ui.find("A").unwrap().bounds[1], 40.);
    assert_eq!(ui.source.tree.last_layout_runs(), 0);
    ui.source.update(|list| list.0.clear());
    ui.frame();
    assert!(!ui.frame_pending());
    assert!(ui.find("A").is_none());
}

#[test]
fn scroll_is_independent_of_local_layout_motion() {
    struct Content(f32, f32);
    impl TreeView for Content {
        fn show(&mut self, ui: &mut Ui<'_>) {
            scroll().size(240., 140.).scroll_to(self.0).show(ui, |ui| {
                box_().height(self.1).show(ui);
                column()
                    .size(120., 40.)
                    .animate_layout(LINEAR)
                    .group("Row")
                    .show(ui, |_| {});
                box_().height(500.).show(ui);
            });
        }
    }
    let mut ui = TreeTester::with_viewport(Content(0., 60.), plico_tree::Size::new(240., 140.));
    ui.source.update(|v| v.0 = 20.);
    ui.frame();
    let row = ui.find("Row").unwrap();
    assert_eq!(row.bounds[1], 40.);
    assert!(!ui.source.tree.target_motion_pending(row.id));
    ui.source.update(|v| v.1 = 100.);
    ui.frame();
    assert_eq!(ui.find("Row").unwrap().bounds[1], 40.);
    ui.advance(HALF);
    assert_eq!(ui.find("Row").unwrap().bounds[1], 60.);
    ui.source.update(|v| v.0 = 25.);
    ui.frame();
    assert_eq!(ui.find("Row").unwrap().bounds[1], 55.);
    ui.advance(HALF);
    assert_eq!(ui.find("Row").unwrap().bounds[1], 75.);
}

#[test]
fn centered_wrapper_motion_is_included_once_in_box_paint() {
    struct Centered(f32);
    impl TreeView for Centered {
        fn show(&mut self, ui: &mut Ui<'_>) {
            column().size_full().align(Align::Center).show(ui, |ui| {
                row().show(ui, |ui| {
                    box_()
                        .size(self.0, 30.)
                        .background(Color::Accent)
                        .animate_layout(LINEAR)
                        .show(ui);
                });
            });
        }
    }
    let mut ui = TreeTester::new(Centered(80.));
    let edge = |ui: &TreeTester<Centered>| {
        ui.scene
            .flattened()
            .commands
            .into_iter()
            .find_map(|command| {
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
    ui.source.update(|v| v.0 = 160.);
    ui.frame();
    assert_eq!(edge(&ui), (360., 440.));
    ui.advance(HALF);
    assert_eq!(edge(&ui), (340., 460.));
    assert_eq!(ui.source.tree.last_layout_runs(), 0);
    ui.advance(HALF);
    assert_eq!(edge(&ui), (320., 480.));
}
