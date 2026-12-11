use std::time::Duration;

use kurbo::{Rect, Shape};
use peniko::Brush;
use plico::{Animation, DisplayPreferences, Easing, VirtualClock};
use plico_renderer::{FrameSource, PaintCommand, Scene, TextContext};
use plico_tree::{Size, TreeTester, prelude::*};

const TWEEN: Animation = Animation::tween(Duration::from_millis(200), Easing::Linear);

#[derive(Default)]
struct Demo {
    expanded: bool,
    clicks: u32,
    declarations: usize,
    mounted: bool,
    spring: bool,
}

impl TreeView for Demo {
    fn show(&mut self, ui: &mut Ui<'_>) {
        self.declarations += 1;
        if self.mounted {
            column().align(Align::Start).show(ui, |ui| {
                if button("Animated")
                    .key("box")
                    .width(if self.expanded { 300. } else { 100. })
                    .height(if self.expanded { 80. } else { 40. })
                    .background(Color::Literal(if self.expanded {
                        0x0000ff
                    } else {
                        0xff0000
                    }))
                    .radius(if self.expanded { 20. } else { 4. })
                    .opacity(if self.expanded { 0.5 } else { 1. })
                    .animate_style(if self.spring {
                        Animation::SMOOTH
                    } else {
                        TWEEN
                    })
                    .show(ui)
                    .clicked()
                {
                    self.clicks += 1;
                }
            });
        }
    }
}

fn tester() -> TreeTester<Demo> {
    TreeTester::with_viewport(
        Demo {
            mounted: true,
            ..Default::default()
        },
        Size::new(600., 300.),
    )
}

fn bounds<V: TreeView>(ui: &TreeTester<V>, label: &str) -> Rect {
    let [left, top, right, bottom] = ui.find(label).unwrap().bounds.map(f64::from);
    Rect::new(left, top, right, bottom)
}

fn face(ui: &TreeTester<Demo>) -> peniko::Color {
    let rect = bounds(ui, "Animated");
    ui.scene
        .flattened()
        .commands
        .iter()
        .find_map(|command| match command {
            PaintCommand::Fill {
                brush: Brush::Solid(color),
                shape,
                transform,
                ..
            } if (transform.transform_rect_bbox(shape.bounding_box()).width() - rect.width())
                .abs()
                < 0.01
                && shape.contains(transform.inverse() * rect.center()) =>
            {
                Some(*color)
            }
            _ => None,
        })
        .unwrap()
}

#[test]
fn layout_style_and_hits_share_current_animated_geometry() {
    let mut ui = tester();
    let id = ui.find("Animated").unwrap().id;
    ui.source.update(|view| view.expanded = true);
    ui.frame();
    assert_eq!(bounds(&ui, "Animated").width(), 100.);
    assert!(ui.source.tree.target_motion_pending(id));
    let declarations = ui.view().declarations;

    ui.advance(Duration::from_millis(100));
    let midpoint = bounds(&ui, "Animated");
    assert_eq!(midpoint.size(), kurbo::Size::new(200., 60.));
    let color = face(&ui);
    assert!((color.components[3] - 0.75).abs() < 0.001);
    assert!((color.components[0] - 0.5).abs() < 0.01);
    assert!((color.components[2] - 0.5).abs() < 0.01);
    assert_eq!(ui.view().declarations, declarations);

    ui.click_point(250., 10.);
    assert_eq!(ui.view().clicks, 0);
    ui.click_point(150., 10.);
    assert_eq!(ui.view().clicks, 1);
    assert_eq!(bounds(&ui, "Animated"), midpoint);
    ui.advance(Duration::from_secs(1));
    assert_eq!(bounds(&ui, "Animated").width(), 300.);
    assert!(!ui.source.tree.target_motion_pending(id));

    ui.source.update(|view| view.expanded = false);
    ui.frame();
    assert!(ui.source.has_anim());
    ui.source.update(|view| view.mounted = false);
    ui.frame();
    assert!(!ui.source.has_anim());
    assert!(!ui.source.tree.target_motion_pending(id));
}

#[test]
fn reduced_motion_snaps_layout_and_paint() {
    let mut ui = tester();
    ui.source.update(|view| view.expanded = true);
    ui.frame();
    assert!(ui.source.has_anim());
    ui.source.tree.set_display_preferences(DisplayPreferences {
        reduce_motion: true,
        ..Default::default()
    });
    ui.frame();
    assert_eq!(bounds(&ui, "Animated").width(), 300.);
    assert_eq!(face(&ui).components[3], 0.5);
    assert!(!ui.source.has_anim());
}

#[test]
fn animated_spacing_reflows_children_and_updates_semantic_bounds() {
    struct Spacing {
        expanded: bool,
        calls: usize,
    }

    impl TreeView for Spacing {
        fn show(&mut self, ui: &mut Ui<'_>) {
            self.calls += 1;
            column()
                .width(300.)
                .padding(if self.expanded { 20. } else { 0. })
                .gap(if self.expanded { 40. } else { 0. })
                .animate_style(TWEEN)
                .show(ui, |ui| {
                    button("First").show(ui);
                    button("Second").show(ui);
                });
        }
    }

    let mut ui = TreeTester::with_viewport(
        Spacing {
            expanded: false,
            calls: 0,
        },
        Size::new(600., 300.),
    );
    ui.source.update(|view| view.expanded = true);
    ui.frame();
    let calls = ui.view().calls;
    ui.advance(Duration::from_millis(100));
    let first = bounds(&ui, "First");
    assert_eq!(first.origin(), kurbo::Point::new(10., 10.));
    assert_eq!(bounds(&ui, "Second").y0 - first.y1, 20.);
    assert_eq!(ui.view().calls, calls);
}

#[test]
fn input_after_long_idle_starts_a_new_transition_instead_of_finishing_it() {
    let clock = VirtualClock::default();
    let mut source = TreeSource::with_clock(
        Demo {
            mounted: true,
            ..Default::default()
        },
        clock.clone(),
    );
    source.set_semantics_enabled(true);
    let mut scene = Scene::new();
    let mut text = TextContext::new();
    source
        .render_frame(&mut scene, &mut text, (600, 300), 1.)
        .unwrap();
    source.update(|view| view.expanded = true);
    clock.advance(Duration::from_secs(60)).unwrap();
    source.prepare_for_event(&mut text).unwrap();
    source
        .render_frame(&mut scene, &mut text, (600, 300), 1.)
        .unwrap();
    let width = |source: &mut TreeSource<Demo>| {
        let snapshot = source.semantics();
        let [left, _, right, _] = snapshot
            .node_by_role(plico_renderer::SemanticRole::Button, "Animated", None)
            .unwrap()
            .bounds;
        right - left
    };
    assert_eq!(width(&mut source), 100.);
    assert!(source.has_anim());
    clock.advance(Duration::from_millis(100)).unwrap();
    source
        .render_frame(&mut scene, &mut text, (600, 300), 1.)
        .unwrap();
    assert_eq!(width(&mut source), 200.);
}

#[test]
fn events_automatically_settle_text_declared_before_the_handler() {
    #[derive(Default)]
    struct Counter(u32);

    impl TreeView for Counter {
        fn show(&mut self, ui: &mut Ui<'_>) {
            column().show(ui, |ui| {
                text(format!("Count: {}", self.0)).show(ui);
                if button("Increment").show(ui).clicked() {
                    self.0 += 1;
                }
            });
        }
    }

    let mut ui = TreeTester::new(Counter::default());
    ui.click("Increment");
    assert_eq!(ui.view().0, 1);
    assert!(ui.has_text("Count: 1"));
    ui.frame();
    assert_eq!(ui.view().0, 1);
}

#[test]
fn retarget_starts_from_the_presented_style() {
    let mut ui = tester();
    ui.source.update(|view| view.expanded = true);
    ui.frame();
    ui.advance(Duration::from_millis(100));
    let midpoint = bounds(&ui, "Animated");
    let color = face(&ui);

    ui.source.update(|view| view.expanded = false);
    ui.frame();
    assert_eq!(bounds(&ui, "Animated"), midpoint);
    assert_eq!(face(&ui), color);
    ui.advance(Duration::from_millis(100));
    assert_eq!(bounds(&ui, "Animated").width(), 150.);
    ui.advance(Duration::from_millis(100));
    assert_eq!(bounds(&ui, "Animated").width(), 100.);
    assert!(!ui.source.has_anim());
}

#[test]
fn spring_style_reversal_keeps_momentum_and_lands_on_the_original_style() {
    let ms = Duration::from_millis;
    let mut ui = tester();
    let original = bounds(&ui, "Animated");
    let original_color = face(&ui);
    ui.source.update(|view| {
        view.spring = true;
        view.expanded = true;
    });
    ui.frame();
    ui.advance(ms(80));
    let before_reverse = bounds(&ui, "Animated");
    let before_color = face(&ui);

    ui.source.update(|view| view.expanded = false);
    ui.frame();
    assert_eq!(bounds(&ui, "Animated"), before_reverse);
    assert_eq!(face(&ui), before_color);
    ui.advance(ms(8));
    assert!(bounds(&ui, "Animated").width() > before_reverse.width());

    ui.advance(ms(72));
    let before_reopen = bounds(&ui, "Animated");
    ui.source.update(|view| view.expanded = true);
    ui.frame();
    assert_eq!(bounds(&ui, "Animated"), before_reopen);
    ui.advance(ms(8));
    assert!(bounds(&ui, "Animated").width() < before_reopen.width());

    ui.source.update(|view| view.expanded = false);
    ui.frame();
    ui.advance(ms(2000));
    assert_eq!(bounds(&ui, "Animated"), original);
    assert_eq!(face(&ui), original_color);
    assert!(!ui.source.has_anim());
}

#[test]
fn style_spring_carries_each_axis_into_a_third_pose() {
    struct Panel(usize);

    impl TreeView for Panel {
        fn show(&mut self, ui: &mut Ui<'_>) {
            let (width, height) = [(100., 40.), (300., 160.), (160., 210.), (270., 190.)][self.0];
            column().align(Align::Start).show(ui, |ui| {
                button("Panel")
                    .size(width, height)
                    .animate_style(Animation::SMOOTH)
                    .show(ui);
            });
        }
    }

    let observe = |ui: &TreeTester<Panel>| {
        let panel = bounds(ui, "Panel");
        [panel.width(), panel.height()]
    };
    let ms = Duration::from_millis;
    let mut ui = TreeTester::new(Panel(0));
    ui.source.update(|view| view.0 = 1);
    ui.frame();
    let approach = ui.trace_motion(&[ms(92), ms(100)], observe);
    let incoming = approach[0].velocity_to(&approach[1]).unwrap();
    ui.source.update(|view| view.0 = 2);
    ui.frame();
    let handoff = ui.trace_motion(&[ms(0), ms(8), ms(65), ms(160), ms(250), ms(1800)], observe);
    assert_eq!(approach[1], handoff[0]);
    let outgoing = handoff[0].velocity_to(&handoff[1]).unwrap();
    for (before, after) in incoming.into_iter().zip(outgoing) {
        assert!(before > 0. && after > 0., "{before} -> {after}");
        // Eight milliseconds of integration and integer-pixel layout rounding.
        assert!((before - after).abs() < 350., "{before} -> {after}");
    }
    assert!(handoff[2].value[0] > handoff[3].value[0], "{handoff:?}");
    assert!(handoff[3].value[1] > handoff[2].value[1]);
    assert_eq!(handoff[5].value, [160., 210.]);
    assert!(!ui.frame_pending());

    // A coarser presentation schedule gives the same position at matching instants.
    let mut coarse = TreeTester::new(Panel(0));
    coarse.source.update(|view| view.0 = 1);
    coarse.frame();
    coarse.advance(ms(100));
    coarse.source.update(|view| view.0 = 2);
    coarse.frame();
    let coarse = coarse.trace_motion(&[ms(0), ms(160), ms(1800)], observe);
    assert_eq!(coarse, [handoff[0], handoff[3], handoff[5]]);

    // Once the axes have split, a subsequent takeover still keeps both velocities.
    ui.source.update(|view| view.0 = 0);
    ui.frame();
    ui.advance(ms(100));
    ui.source.update(|view| view.0 = 1);
    ui.frame();
    let approach = ui.trace_motion(&[ms(32), ms(40)], observe);
    assert!(approach[0].velocity_to(&approach[1]).unwrap()[1] < 0.);
    ui.source.update(|view| view.0 = 3);
    ui.frame();
    let handoff = ui.trace_motion(&[ms(0), ms(8)], observe);
    assert_eq!(approach[1], handoff[0]);
    assert!(handoff[0].velocity_to(&handoff[1]).unwrap()[1] < 0.);
    ui.source.tree.set_display_preferences(DisplayPreferences {
        reduce_motion: true,
        ..Default::default()
    });
    ui.frame();
    assert_eq!(observe(&ui), [270., 190.]);
    assert!(!ui.frame_pending());
}

#[test]
fn delayed_style_takeover_keeps_following_the_previous_curve() {
    struct Panel {
        pose: usize,
        first: Animation,
    }

    impl TreeView for Panel {
        fn show(&mut self, ui: &mut Ui<'_>) {
            let (width, animation) = match self.pose {
                0 => (100., self.first),
                1 => (300., self.first),
                _ => (
                    120.,
                    Animation {
                        delay: Duration::from_millis(50),
                        ..Animation::SNAPPY
                    },
                ),
            };
            column().align(Align::Start).show(ui, |ui| {
                button("Panel")
                    .size(width, 40.)
                    .animate_style(animation)
                    .show(ui);
            });
        }
    }

    let ms = Duration::from_millis;
    for first in [Animation::SMOOTH, TWEEN] {
        let started = || {
            let mut ui = TreeTester::new(Panel { pose: 0, first });
            ui.source.update(|view| view.pose = 1);
            ui.frame();
            ui.advance(ms(100));
            ui
        };
        let mut continued = started();
        let mut interrupted = started();
        interrupted.source.update(|view| view.pose = 2);
        interrupted.frame();

        let checkpoints = [ms(0), ms(16), ms(40), ms(50), ms(66), ms(140), ms(1600)];
        let width = |ui: &TreeTester<Panel>| [bounds(ui, "Panel").width()];
        let reference = continued.trace_motion(&checkpoints, width);
        let changed = interrupted.trace_motion(&checkpoints, width);
        assert_eq!(&changed[..4], &reference[..4]);
        assert!(changed[3].velocity_to(&changed[4]).unwrap()[0] > 0.);
        assert!(changed[5].value[0] < reference[5].value[0]);
        assert_eq!(changed[6].value, [120.]);
        assert!(!interrupted.frame_pending());
    }
}

#[test]
fn container_color_and_group_opacity_samples_skip_layout() {
    struct Surface(bool);
    impl TreeView for Surface {
        fn show(&mut self, ui: &mut Ui<'_>) {
            column()
                .size(140., 80.)
                .opacity(if self.0 { 0.5 } else { 1. })
                .background(Color::Literal(if self.0 { 0x0000ff } else { 0xff0000 }))
                .animate_style(TWEEN)
                .show(ui, |ui| {
                    text("Group content").show(ui);
                });
        }
    }

    let mut ui = TreeTester::with_viewport(Surface(false), Size::new(200., 120.));
    ui.source.update(|view| view.0 = true);
    ui.frame();
    ui.advance(Duration::from_millis(100));
    assert_eq!(ui.source.tree.last_layout_runs(), 0);
    let scene = ui.scene.flattened();
    assert!(scene.commands.iter().any(|command| {
        matches!(command, PaintCommand::PushLayer { alpha, .. } if *alpha == 0.75)
    }));
    ui.advance(Duration::from_millis(100));
    assert!(!ui.source.has_anim());
}
