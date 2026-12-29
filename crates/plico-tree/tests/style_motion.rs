use kurbo::Shape;
use peniko::Brush;

use plico_tree::testing::prelude::*;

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
    #[rustfmt::skip]
    fn show(&mut self, ui: &mut Ui<'_>) {
        self.declarations += 1;
        if self.mounted {
            column().align(Align::Start).show(ui, |ui| {
                button("Animated").key("box").size(
                    if self.expanded { 300. } else { 100. },
                    if self.expanded { 80. } else { 40. },
                ).background(Color::Literal(if self.expanded { 0x0000ff } else { 0xff0000 }))
                    .radius(if self.expanded { 20. } else { 4. }).opacity(if self.expanded { 0.5 } else { 1. })
                    .animate_style(if self.spring { Animation::SMOOTH } else { TWEEN }).on_click(|| self.clicks += 1)
                    .show(ui);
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
        (600., 300.),
    )
}

fn face(ui: &TreeTester<Demo>) -> peniko::Color {
    let rect = ui.expect("Animated").rect();
    ui.scene
        .find_command_map(|command| match command {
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
    let id = ui.expect("Animated").id;
    ui.update(|view| view.expanded = true);
    assert_eq!(ui.expect("Animated").rect().width(), 100.);
    assert!(ui.source.tree.target_motion_pending(id));
    let declarations = ui.view().declarations;

    ui.advance(Duration::from_millis(100));
    let midpoint = ui.expect("Animated").rect();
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
    assert_eq!(ui.expect("Animated").rect(), midpoint);
    ui.advance(Duration::from_secs(1));
    assert_eq!(ui.expect("Animated").rect().width(), 300.);
    assert!(!ui.source.tree.target_motion_pending(id));

    ui.update(|view| view.expanded = false);
    assert!(ui.source.has_anim());
    ui.update(|view| view.mounted = false);
    assert!(!ui.source.has_anim());
    assert!(!ui.source.tree.target_motion_pending(id));
}

#[test]
fn reduced_motion_snaps_layout_and_paint() {
    let mut ui = tester();
    ui.update(|view| view.expanded = true);
    assert!(ui.source.has_anim());
    ui.set_reduced_motion(true);
    assert_eq!(ui.expect("Animated").rect().width(), 300.);
    assert_eq!(face(&ui).components[3], 0.5);
    assert!(!ui.source.has_anim());
}

#[test]
fn animated_spacing_reflows_children_and_updates_semantic_bounds() {
    #[derive(Default)]
    struct Spacing {
        expanded: bool,
        calls: usize,
    }

    impl TreeView for Spacing {
        #[rustfmt::skip]
        fn show(&mut self, ui: &mut Ui<'_>) {
            self.calls += 1;
            column().width(300.).padding(if self.expanded { 20. } else { 0. }).gap(if self.expanded { 40. } else { 0. })
                .animate_style(TWEEN).show(ui, |ui| {
                    button("First").show(ui);
                    button("Second").show(ui);
                });
        }
    }

    let mut ui = TreeTester::with_viewport(Spacing::default(), (600., 300.));
    ui.update(|view| view.expanded = true);
    let calls = ui.view().calls;
    ui.advance(Duration::from_millis(100));
    let first = ui.expect("First").rect();
    assert_eq!(first.origin(), kurbo::Point::new(10., 10.));
    assert_eq!(ui.expect("Second").rect().y0 - first.y1, 20.);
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
    draw_frame(&mut source, &mut scene, &mut text, (600, 300), 1.);
    source.update(|view| view.expanded = true);
    clock.advance(Duration::from_secs(60)).unwrap();
    source.prepare_for_event(&mut text).unwrap();
    draw_frame(&mut source, &mut scene, &mut text, (600, 300), 1.);
    let width = |source: &mut TreeSource<Demo>| {
        let snapshot = source.semantics();
        let [left, _, right, _] = snapshot
            .expect_node(SemanticRole::Button, "Animated")
            .bounds;
        right - left
    };
    assert_eq!(width(&mut source), 100.);
    assert!(source.has_anim());
    clock.advance(Duration::from_millis(100)).unwrap();
    draw_frame(&mut source, &mut scene, &mut text, (600, 300), 1.);
    assert_eq!(width(&mut source), 200.);
}

#[test]
fn events_automatically_settle_text_declared_before_the_handler() {
    let mut ui = TreeTester::new(TestState::new(Default::default(), |state: &mut u32, ui| {
        column().show(ui, |ui| {
            text(format!("Count: {}", *state)).show(ui);
            button("Increment").on_click(|| *state += 1).show(ui);
        });
    }));
    ui.click("Increment");
    assert_eq!(ui.view().model, 1);
    assert!(ui.has_text("Count: 1"));
    ui.frame();
    assert_eq!(ui.view().model, 1);
}

#[test]
fn retarget_starts_from_the_presented_style() {
    let mut ui = tester();
    ui.update(|view| view.expanded = true);
    ui.advance(Duration::from_millis(100));
    let midpoint = ui.expect("Animated").rect();
    let color = face(&ui);

    ui.update(|view| view.expanded = false);
    assert_eq!(ui.expect("Animated").rect(), midpoint);
    assert_eq!(face(&ui), color);
    ui.advance(Duration::from_millis(100));
    assert_eq!(ui.expect("Animated").rect().width(), 150.);
    ui.advance(Duration::from_millis(100));
    assert_eq!(ui.expect("Animated").rect().width(), 100.);
    assert!(!ui.source.has_anim());
}

#[test]
fn spring_style_reversal_keeps_momentum_and_lands_on_the_original_style() {
    let ms = Duration::from_millis;
    let mut ui = tester();
    let original = ui.expect("Animated").rect();
    let original_color = face(&ui);
    ui.update(|view| {
        view.spring = true;
        view.expanded = true;
    });
    ui.advance(ms(80));
    let before_reverse = ui.expect("Animated").rect();
    let before_color = face(&ui);

    ui.update(|view| view.expanded = false);
    assert_eq!(ui.expect("Animated").rect(), before_reverse);
    assert_eq!(face(&ui), before_color);
    ui.advance(ms(8));
    assert!(ui.expect("Animated").rect().width() > before_reverse.width());

    ui.advance(ms(72));
    let before_reopen = ui.expect("Animated").rect();
    ui.update(|view| view.expanded = true);
    assert_eq!(ui.expect("Animated").rect(), before_reopen);
    ui.advance(ms(8));
    assert!(ui.expect("Animated").rect().width() < before_reopen.width());

    ui.update(|view| view.expanded = false);
    ui.advance(ms(2000));
    assert_eq!(ui.expect("Animated").rect(), original);
    assert_eq!(face(&ui), original_color);
    assert!(!ui.source.has_anim());
}

#[test]
fn style_spring_carries_each_axis_into_a_third_pose() {
    struct Panel(usize);

    impl TreeView for Panel {
        #[rustfmt::skip]
        fn show(&mut self, ui: &mut Ui<'_>) {
            let (width, height) = [(100., 40.), (300., 160.), (160., 210.), (270., 190.)][self.0];
            column().align(Align::Start).child(
                button("Panel").size(width, height).animate_style(Animation::SMOOTH),
            ).show(ui);
        }
    }

    let observe = |ui: &TreeTester<Panel>| {
        let panel = ui.expect("Panel").rect();
        [panel.width(), panel.height()]
    };
    let ms = Duration::from_millis;
    let mut ui = TreeTester::new(Panel(0));
    ui.update(|view| view.0 = 1);
    let approach = ui.trace_motion(&[ms(92), ms(100)], observe);
    let incoming = approach[0].velocity_to(&approach[1]).unwrap();
    ui.update(|view| view.0 = 2);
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
    coarse.update(|view| view.0 = 1);
    coarse.advance(ms(100));
    coarse.update(|view| view.0 = 2);
    let coarse = coarse.trace_motion(&[ms(0), ms(160), ms(1800)], observe);
    assert_eq!(coarse, [handoff[0], handoff[3], handoff[5]]);

    // Once the axes have split, a subsequent takeover still keeps both velocities.
    ui.update(|view| view.0 = 0);
    ui.advance(ms(100));
    ui.update(|view| view.0 = 1);
    let approach = ui.trace_motion(&[ms(32), ms(40)], observe);
    assert!(approach[0].velocity_to(&approach[1]).unwrap()[1] < 0.);
    ui.update(|view| view.0 = 3);
    let handoff = ui.trace_motion(&[ms(0), ms(8)], observe);
    assert_eq!(approach[1], handoff[0]);
    assert!(handoff[0].velocity_to(&handoff[1]).unwrap()[1] < 0.);
    ui.set_reduced_motion(true);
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
        #[rustfmt::skip]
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
            column().align(Align::Start).child(button("Panel").size(width, 40.).animate_style(animation)).show(ui);
        }
    }

    let ms = Duration::from_millis;
    for first in [Animation::SMOOTH, TWEEN] {
        let started = || {
            let mut ui = TreeTester::new(Panel { pose: 0, first });
            ui.update(|view| view.pose = 1);
            ui.advance(ms(100));
            ui
        };
        let mut continued = started();
        let mut interrupted = started();
        interrupted.update(|view| view.pose = 2);

        let checkpoints = [ms(0), ms(16), ms(40), ms(50), ms(66), ms(140), ms(1600)];
        let width = |ui: &TreeTester<Panel>| [ui.expect("Panel").rect().width()];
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
    #[rustfmt::skip]
    fn fading_group(state: &mut bool, ui: &mut Ui<'_>) {
        column().size(140., 80.).opacity(if *state { 0.5 } else { 1. })
            .background(Color::Literal(if *state { 0x0000ff } else { 0xff0000 })).animate_style(TWEEN)
            .child(text("Group content")).show(ui);
    }

    let mut ui = TreeTester::render_with((200., 120.), false, fading_group);
    ui.set_model(true);
    ui.advance(Duration::from_millis(100));
    assert_eq!(ui.source.tree.last_layout_runs(), 0);
    plico_renderer::assert_draws!(
        ui.scene,
        PaintCommand::PushLayer { alpha, .. }
            if *alpha == 0.75
    );
    ui.advance(Duration::from_millis(100));
    assert!(!ui.source.has_anim());
}
