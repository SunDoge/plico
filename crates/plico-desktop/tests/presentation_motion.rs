use std::time::Duration;

use plico::PinnedRect;
use plico_renderer::{PaintCommand, Point, SemanticRole};
use plico_tree::{Size, TreeTester, prelude::*};

const MOTION: Animation = Animation::tween(Duration::from_millis(240), Easing::Linear);

struct Demo {
    x: f32,
    scale: f32,
    opacity: f32,
    calls: usize,
    clicks: usize,
    clip: bool,
    noise: usize,
    collapsed: bool,
}

impl Default for Demo {
    fn default() -> Self {
        Self {
            x: 0.,
            scale: 1.,
            opacity: 1.,
            calls: 0,
            clicks: 0,
            clip: false,
            noise: 0,
            collapsed: false,
        }
    }
}

impl TreeView for Demo {
    fn show(&mut self, ui: &mut Ui<'_>) {
        self.calls += 1;
        column().size_full().align(Align::Start).show(ui, |ui| {
            column().size(180., 100.).clip(self.clip).show(ui, |ui| {
                column()
                    .absolute(40., 20.)
                    .size(80., 40.)
                    .translate(self.x, 0.)
                    .scale(self.scale)
                    .opacity(self.opacity)
                    .show_animated(ui, MOTION, |ui| {
                        if self.collapsed {
                            column().height(0.).clip(true).shrink(0.).show(ui, |ui| {
                                box_()
                                    .size(5., 12.)
                                    .background(Color::Literal(0xe21467))
                                    .show(ui);
                            });
                        }
                        if button("Target").size(80., 40.).show(ui).clicked() {
                            self.clicks += 1;
                        }
                    });
                for i in 0..self.noise {
                    text("Unchanged").key(i).show(ui);
                }
            });
        });
    }
}

fn tester<A: TreeView>(view: A) -> TreeTester<A> {
    TreeTester::with_viewport(view, Size::new(400., 200.))
}

fn bounds<A: TreeView>(ui: &TreeTester<A>, label: &str) -> [f32; 4] {
    ui.semantics()
        .node_by_role(SemanticRole::Button, label, None)
        .unwrap()
        .bounds
}

#[test]
fn host_motion_updates_nested_paint_hits_and_semantics_without_layout_or_declaration() {
    let mut ui = tester(Demo::default());
    assert_eq!(bounds(&ui, "Target"), [40., 20., 120., 60.]);
    ui.source.update(|view| {
        view.x = 100.;
        view.scale = 2.;
    });
    ui.frame();
    let calls = ui.view().calls;
    ui.advance(Duration::from_millis(120));
    assert_eq!(ui.view().calls, calls);
    assert_eq!(ui.source.tree.last_layout_runs(), 0);
    assert_eq!(bounds(&ui, "Target"), [70., 10., 190., 70.]);
    assert!(ui.scene.flattened().commands.iter().any(|command| {
        matches!(command, PaintCommand::Fill { transform, .. } if transform.as_coeffs()[0] == 1.5 && transform.as_coeffs()[4] == 70.)
    }));
    ui.click_point(170., 40.);
    assert_eq!(ui.view().clicks, 1);
    ui.advance(Duration::from_millis(240));
    assert!(!ui.frame_pending());
}

#[test]
fn transformed_children_obey_ancestor_clip_and_zero_scale_is_not_hittable() {
    let mut ui = tester(Demo {
        clip: true,
        ..Demo::default()
    });
    ui.source.update(|view| view.x = 150.);
    ui.frame();
    ui.advance(Duration::from_millis(240));
    assert!(ui.source.hit_test(Point { x: 210., y: 40. }).is_none());
    ui.click_point(210., 40.);
    assert_eq!(ui.view().clicks, 0);

    ui.source.update(|view| {
        view.clip = false;
        view.scale = 0.;
    });
    ui.frame();
    ui.advance(Duration::from_millis(240));
    assert!(ui.source.hit_test(Point { x: 230., y: 40. }).is_none());
    assert!(ui.scene.flattened().commands.iter().all(|command| {
        !matches!(
            command,
            PaintCommand::GlyphRun { .. } | PaintCommand::Paragraph { .. }
        )
    }));
    assert_eq!(ui.view().clicks, 0);

    ui.source.update(|view| {
        view.x = 0.;
        view.scale = 1.;
    });
    ui.frame();
    ui.advance(Duration::from_millis(240));
    ui.click_point(80., 40.);
    assert_eq!(ui.view().clicks, 1);
}

#[derive(Default)]
struct SemanticOnly {
    selected: bool,
}

impl TreeView for SemanticOnly {
    fn show(&mut self, ui: &mut Ui<'_>) {
        button_base("Choice")
            .selected(self.selected)
            .show_children(ui, |ui| {
                text("Choice").show(ui);
            });
    }
}

#[test]
fn semantic_only_change_does_not_write_paint_or_layout() {
    let mut ui = tester(SemanticOnly::default());
    let before = ui.scene.clone();
    ui.source.update(|view| view.selected = true);
    ui.frame();
    assert_eq!(ui.source.tree.last_paint_runs(), 0);
    assert_eq!(ui.source.tree.last_layout_runs(), 0);
    assert_eq!(ui.source.tree.last_placement_visits(), 0);
    assert_eq!(before.commands, ui.scene.commands);
    assert_eq!(ui.find("Choice").unwrap().states.selected, Some(true));
}

#[test]
fn a_small_transform_only_updates_its_subtree_among_many_static_nodes() {
    let mut ui = tester(Demo {
        noise: 1000,
        ..Demo::default()
    });
    ui.source.update(|view| view.x = 100.);
    ui.frame();
    ui.advance(Duration::from_millis(120));
    // The moving container and its button. The button paints its own label.
    assert_eq!(ui.source.tree.last_placement_visits(), 2);
    assert_eq!(ui.source.tree.last_layout_runs(), 0);
    assert_eq!(bounds(&ui, "Target"), [90., 20., 170., 60.]);
}

#[test]
fn presentation_motion_skips_paint_for_descendants_of_an_empty_clip() {
    let mut ui = tester(Demo {
        collapsed: true,
        ..Demo::default()
    });
    let old = bounds(&ui, "Target");
    let mark = plico_tree::style::resolve_color(ui.source.tree.theme(), Color::Literal(0xe21467));
    assert!(!ui.scene.flattened().commands.iter().any(|command| {
        matches!(command, PaintCommand::Fill { brush: peniko::Brush::Solid(color), .. } if *color == mark)
    }));
    ui.source.update(|view| {
        view.x = 80.;
        view.opacity = 0.5;
    });
    ui.frame();
    ui.advance(Duration::from_millis(120));
    assert_eq!(bounds(&ui, "Target")[0], old[0] + 40.);
    assert_eq!(ui.source.tree.last_layout_runs(), 0);
    assert_eq!(ui.source.tree.last_placement_visits(), 4);
    ui.advance(Duration::from_millis(120));
    assert_eq!(bounds(&ui, "Target")[0], old[0] + 80.);
    assert!(!ui.frame_pending());
}

#[test]
fn pinned_rect_preserves_layout_while_advancing_fractionally() {
    const REST: [f32; 4] = [40.25, 20.5, 80., 40.];

    struct Pinned([f32; 4]);
    impl TreeView for Pinned {
        fn show(&mut self, ui: &mut Ui<'_>) {
            column().size_full().show(ui, |ui| {
                column()
                    .pinned_rect(PinnedRect::new(REST, self.0).unwrap())
                    .show(ui, |ui| {
                        button("Pinned target").size(80., 40.).show(ui);
                    });
            });
        }
    }

    let mut ui = tester(Pinned(REST));
    let rest = bounds(&ui, "Pinned target");
    for shown in [[40.5, 20.625, 100., 50.], [40.625, 20.75, 90., 45.], REST] {
        ui.source.update(|view| view.0 = shown);
        ui.frame();
        assert_eq!(ui.source.tree.last_layout_runs(), 0);
        let left = rest[0] + shown[0] - REST[0];
        let top = rest[1] + shown[1] - REST[1];
        assert_eq!(
            bounds(&ui, "Pinned target"),
            [left, top, left + shown[2], top + shown[3]]
        );
    }
}

#[test]
fn nested_moving_roots_update_their_shared_subtree_once() {
    #[derive(Default)]
    struct Nested(bool);
    impl TreeView for Nested {
        fn show(&mut self, ui: &mut Ui<'_>) {
            let amount = if self.0 { 1. } else { 0. };
            column().size_full().show(ui, |ui| {
                column()
                    .absolute(10., 20.)
                    .size(160., 80.)
                    .translate(80. * amount, 0.)
                    .show_animated(ui, MOTION, |ui| {
                        column()
                            .absolute(8., 12.)
                            .size(80., 40.)
                            .translate(40. * amount, 0.)
                            .show_animated(ui, MOTION, |ui| {
                                button("Nested").size(80., 40.).show(ui);
                            });
                    });
            });
        }
    }

    let mut ui = tester(Nested::default());
    let start = bounds(&ui, "Nested");
    ui.source.update(|view| view.0 = true);
    ui.frame();
    ui.advance(Duration::from_millis(120));
    assert_eq!(bounds(&ui, "Nested")[0], start[0] + 60.);
    assert_eq!(ui.source.tree.last_placement_visits(), 3);
    assert_eq!(ui.source.tree.last_layout_runs(), 0);
}
