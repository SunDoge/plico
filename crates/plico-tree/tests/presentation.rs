use plico_renderer::{PaintCommand, SemanticRole};
use plico_tree::{TreeTester, prelude::*};

#[derive(Default)]
struct Presented {
    moved: bool,
    clicks: u32,
}

impl TreeView for Presented {
    fn show(&mut self, ui: &mut Ui<'_>) {
        column().size_full().show(ui, |ui| {
            let (x, scale) = if self.moved { (40., 1.5) } else { (0., 1.) };
            row()
                .absolute(50., 60.)
                .width(120.)
                .height(60.)
                .translate(x, 0.)
                .scale(scale)
                .group("Card")
                .show(ui, |ui| {
                    if button("Target")
                        .width_full()
                        .height_full()
                        .show(ui)
                        .clicked()
                    {
                        self.clicks += 1;
                    }
                });
        });
    }
}

#[test]
fn presentation_reuses_local_scene_and_moves_semantics_and_pointer_hits() {
    let mut ui = TreeTester::new(Presented::default());
    let before = ui.semantics();
    let card = before
        .node_by_role(SemanticRole::Group, "Card", None)
        .unwrap();
    let id = card.id;
    assert_eq!(card.bounds, [50., 60., 170., 120.]);

    ui.source.update(|view| view.moved = true);
    ui.frame();
    let snapshot = ui.semantics();
    let card = snapshot
        .node_by_role(SemanticRole::Group, "Card", None)
        .unwrap();
    assert_eq!(card.id, id);
    assert_eq!(card.bounds, [60., 45., 240., 135.]);
    assert_eq!(ui.source.tree.last_layout_runs(), 0);
    assert_eq!(ui.source.tree.last_paint_runs(), 2);
    let scaled = ui.scene.flattened().commands.into_iter().any(|command| {
        matches!(command, PaintCommand::Fill { transform, .. }
            if transform.as_coeffs()[0] == 1.5 && transform.as_coeffs()[4] == 60.)
    });
    assert!(
        scaled,
        "scaled scene should land at the same left edge as the semantics"
    );
    ui.click_point(230., 110.);
    assert_eq!(ui.view().clicks, 1);
    ui.click_point(55., 85.);
    assert_eq!(ui.view().clicks, 1);
}

struct MotionCard {
    target: f32,
    shown: bool,
    animate: bool,
    declarations: usize,
}

impl Default for MotionCard {
    fn default() -> Self {
        Self {
            target: 1.,
            shown: true,
            animate: true,
            declarations: 0,
        }
    }
}

impl TreeView for MotionCard {
    fn show(&mut self, ui: &mut Ui<'_>) {
        use std::time::Duration;
        self.declarations += 1;
        if !self.shown {
            return;
        }
        column().size_full().show(ui, |ui| {
            let card = column()
                .key("card")
                .absolute(60., 30.)
                .size(100., 60.)
                .scale(self.target)
                .group("Motion card");
            let content = |ui: &mut Ui<'_>| {
                button("Inside").size_full().show(ui);
            };
            if self.animate {
                card.show_animated(
                    ui,
                    Animation::tween(Duration::from_millis(200), Easing::Linear),
                    content,
                );
            } else {
                card.show(ui, content);
            }
        });
    }
}

#[test]
fn placement_samples_retarget_and_update_hit_geometry_without_rebuilding() {
    use plico_renderer::Point;
    use std::time::Duration;
    let mut ui = TreeTester::new(MotionCard::default());
    let initial = ui.find("Motion card").unwrap();
    assert_eq!(initial.bounds, [60., 30., 160., 90.]);

    ui.source.update(|view| view.target = 1.5);
    ui.frame();
    assert_eq!(ui.find("Motion card").unwrap().bounds, initial.bounds);
    let declarations = ui.view().declarations;
    assert!(ui.source.tree.target_motion_pending(initial.id));
    ui.advance(Duration::from_millis(100));
    let halfway = ui.find("Motion card").unwrap();
    assert_eq!(halfway.id, initial.id);
    assert_eq!(halfway.bounds, [47.5, 22.5, 172.5, 97.5]);
    assert_eq!(ui.view().declarations, declarations);
    assert_eq!(ui.source.tree.last_layout_runs(), 0);
    assert_eq!(
        ui.source
            .hit_test(Point { x: 51., y: 60. })
            .map(plico_tree::NodeId::raw),
        Some(ui.find("Inside").unwrap().id),
    );

    ui.source.update(|view| view.target = 1.);
    ui.frame();
    assert_eq!(ui.find("Motion card").unwrap().bounds, halfway.bounds);
    ui.advance(Duration::from_millis(200));
    assert_eq!(ui.find("Motion card").unwrap().bounds, initial.bounds);
    assert!(!ui.frame_pending());

    ui.source.update(|view| view.target = 1.5);
    ui.frame();
    ui.source.update(|view| view.animate = false);
    ui.frame();
    assert_eq!(ui.find("Motion card").unwrap().id, initial.id);
    assert_eq!(
        ui.find("Motion card").unwrap().bounds,
        [35., 15., 185., 105.]
    );
    assert!(!ui.frame_pending());

    ui.source.update(|view| {
        view.animate = true;
        view.target = 1.;
    });
    ui.frame();
    assert!(ui.frame_pending());
    ui.source.update(|view| view.shown = false);
    ui.frame();
    assert!(!ui.frame_pending());
}

#[test]
fn reduced_motion_snaps_and_releases_the_placement_channel() {
    use plico_renderer::{UiEvent, WindowMetrics};
    let mut ui = TreeTester::new(MotionCard::default());
    ui.source.update(|view| view.target = 1.5);
    ui.frame();
    assert!(ui.frame_pending());
    ui.source.dispatch(
        &mut ui.text,
        UiEvent::WindowMetrics(WindowMetrics {
            reduced_motion: true,
            ..Default::default()
        }),
    );
    ui.frame();
    assert_eq!(
        ui.find("Motion card").unwrap().bounds,
        [35., 15., 185., 105.]
    );
    assert!(!ui.frame_pending());
}

#[test]
fn long_flows_preserve_edges_gaps_and_topmost_hits_after_motion() {
    struct Flow {
        horizontal: bool,
        overlap: bool,
        ids: Vec<plico_tree::NodeId>,
    }
    impl TreeView for Flow {
        fn show(&mut self, ui: &mut Ui<'_>) {
            self.ids.clear();
            column().size_full().show(ui, |ui| {
                for i in 0..40 {
                    let along = i as f32 * 50.;
                    let (x, y) = if self.horizontal {
                        (along, 0.)
                    } else {
                        (0., along)
                    };
                    let shift = if self.overlap && i == 39 { -1. } else { 0. };
                    row()
                        .key(i)
                        .absolute(x, y)
                        .size(40., 40.)
                        .translate(x * shift, y * shift)
                        .show(ui, |ui| {
                            self.ids
                                .push(button("Hit").width_full().height_full().show_id(ui).0);
                        });
                }
            });
        }
    }
    for horizontal in [false, true] {
        let size = if horizontal {
            plico_tree::Size::new(2000., 100.)
        } else {
            plico_tree::Size::new(100., 2000.)
        };
        let mut ui = TreeTester::with_viewport(
            Flow {
                horizontal,
                overlap: false,
                ids: Vec::new(),
            },
            size,
        );
        let hit = |ui: &TreeTester<Flow>, along| {
            let (x, y) = if horizontal {
                (along, 20.)
            } else {
                (20., along)
            };
            ui.source.hit_test(plico_renderer::Point { x, y })
        };
        for i in [0, 1, 19, 39] {
            let start = i as f64 * 50.;
            assert_eq!(hit(&ui, start + 10.), Some(ui.view().ids[i]));
            assert_eq!(hit(&ui, start + 40.), None);
        }
        ui.source.update(|v| v.overlap = true);
        ui.frame();
        assert_eq!(ui.source.tree.last_layout_runs(), 0);
        assert_eq!(hit(&ui, 10.), Some(ui.view().ids[39]));
        assert_eq!(hit(&ui, 1960.), None);
    }
}

#[path = "presentation/live.rs"]
mod live;

#[test]
fn liquid_action_success_keeps_a_single_line_during_the_spring() {
    use plico_tree::widgets::TextWidget;
    use std::time::Duration;

    struct Action(bool);
    impl TreeView for Action {
        fn show(&mut self, ui: &mut Ui<'_>) {
            let (label, state) = if self.0 {
                ("Deployed", liquid::ActionState::Success)
            } else {
                ("Deploying", liquid::ActionState::Pending)
            };
            column().width(120.).align(Align::Center).show(ui, |ui| {
                liquid::action_button_with_label(ui, label, state);
            });
        }
    }

    let mut app = TreeTester::new(Action(false));
    app.source.update(|view| view.0 = true);
    app.frame();
    let tree = &app.source.tree;
    let id = tree
        .find_widget::<TextWidget>(|w| w.content == "Deployed")
        .unwrap();
    app.text.take_text_stats();
    let mut peak = 0_f64;
    for _ in 0..100 {
        app.advance(Duration::from_millis(16));
        let rect = app.source.tree.rect_of(id).unwrap();
        assert!(rect.height() < 32., "wrapped label: {rect:?}");
        peak = peak.max(rect.width());
    }
    assert!(peak > app.source.tree.rect_of(id).unwrap().width() * 1.03);
    let stats = app.text.take_text_stats();
    assert_eq!(stats.native + stats.fallbacks(), 0);
}

#[path = "presentation/layout.rs"]
mod layout;

#[path = "presentation/replacement.rs"]
mod replacement;
