use plico_tree::testing::prelude::*;

const SPAN: Duration = Duration::from_millis(200);
const HALF: Duration = Duration::from_millis(100);

struct Cards {
    offset: f32,
    x: Animated,
    alpha: Animated,
    declarations: usize,
    bound: bool,
    count: usize,
}

impl Default for Cards {
    fn default() -> Self {
        let mut x = Animated::new(0.);
        let mut alpha = Animated::new(1.);
        x.retarget(Duration::ZERO, 100., SPAN, Easing::Linear);
        alpha.retarget(Duration::ZERO, 0.5, SPAN, Easing::Linear);
        Self {
            offset: 10.,
            x,
            alpha,
            declarations: 0,
            bound: true,
            count: 2,
        }
    }
}

impl TreeView for Cards {
    #[component]
    #[rustfmt::skip]
    fn show(&mut self, ui: &mut Ui<'_>) {
        self.declarations += 1;
        column().size_full().show(ui, |ui| {
            for i in 0..self.count {
                let mut card = row().key(i).absolute(0., i as f32 * 60.).size(80., 40.).translate(self.offset, 0.)
                    .opacity(0.5).group(format!("Card {i}"));
                if self.bound {
                    card = card.live_pose(LivePose {
                        x: self.x,
                        ..Default::default()
                    }).live_opacity(self.alpha);
                }
                card.show_animated(ui, Animation::tween(SPAN, Easing::Linear), |ui| {
                    button(format!("Button {i}")).size_full().show(ui);
                });
            }
        });
    }
}

fn fades(ui: &TreeTester<Cards>) -> Vec<f32> {
    ui.scene.collect_commands(|cmd| match cmd {
        PaintCommand::PushLayer { alpha, .. } if *alpha < 1. => Some(*alpha),
        _ => None,
    })
}

#[test]
fn live_tracks_compose_with_style_without_rebuilding_or_measuring() {
    let mut ui = TreeTester::new(Cards::default());
    let id = ui.expect("Card 0").id;
    assert!(ui.source.tree.target_motion_pending(id));
    assert_eq!(fades(&ui), [0.5, 0.5]);
    ui.update(|v| v.offset = 30.);
    let before = ui.view().declarations;
    ui.advance(HALF);
    assert_eq!(ui.view().declarations, before);
    assert_eq!(ui.source.tree.last_layout_runs(), 0);
    assert_eq!(ui.expect("Card 0").bounds, [70., 0., 150., 40.]);
    assert_eq!(ui.expect("Card 1").bounds, [70., 60., 150., 100.]);
    assert_eq!(fades(&ui), [0.375, 0.375]);
    assert_eq!(
        ui.source.hit_test(Point { x: 140., y: 10. }).unwrap().raw(),
        ui.expect("Button 0").id
    );
    ui.advance(HALF);
    assert_eq!(ui.expect("Card 0").bounds[0], 130.);
    assert!(!ui.source.tree.target_motion_pending(id));
    assert!(!ui.frame_pending());
    ui.update(|v| v.bound = false);
    assert_eq!(ui.expect("Card 0").bounds[0], 30.);
    assert_eq!(fades(&ui), [0.5, 0.5]);
    assert!(!ui.frame_pending());
}

#[test]
fn live_motion_snaps_spatial_tracks_and_keeps_nonspatial_fades() {
    let mut ui = TreeTester::new(Cards::default());
    ui.dispatch_without_frame(UiEvent::WindowMetrics(
        WindowMetrics::default().with_reduced_motion(true),
    ));
    ui.advance(HALF);
    assert_eq!(ui.expect("Card 0").bounds[0], 110.);
    assert_eq!(fades(&ui), [0.375, 0.375]);
    assert!(ui.frame_pending());
    ui.update(|v| v.count = 0);
    assert!(!ui.frame_pending());
}

#[test]
fn live_scale_retargets_on_plain_show_and_recovers_the_styled_scale() {
    struct Zoom(Option<Animated>);
    impl TreeView for Zoom {
        #[component]
        #[rustfmt::skip]
        fn show(&mut self, ui: &mut Ui<'_>) {
            column().size_full().show(ui, |ui| {
                let base = row().absolute(100., 100.).size(80., 40.).scale(0.5).group("Zoom");
                let row = match self.0 {
                    Some(scale) => base.live_pose(LivePose {
                        scale,
                        ..Default::default()
                    }),
                    None => base,
                };
                row.child(box_().size_full().background(Color::Accent)).show(ui);
            });
        }
    }

    let mut scale = Animated::new(1.);
    scale.retarget(Duration::ZERO, 2., SPAN, Easing::Linear);
    let mut ui = TreeTester::new(Zoom(Some(scale)));
    let initial = ui.expect("Zoom");
    assert_eq!(initial.bounds, [120., 110., 160., 130.]);
    ui.advance(HALF);
    let midpoint = ui.expect("Zoom").bounds;
    assert_eq!(midpoint, [110., 105., 170., 135.]);
    assert_eq!(ui.source.tree.last_layout_runs(), 0);
    scale.retarget(HALF, 1., SPAN, Easing::Linear);
    ui.update(|v| v.0 = Some(scale));
    assert_eq!(ui.expect("Zoom").bounds, midpoint);
    ui.advance(HALF);
    assert_eq!(ui.expect("Zoom").bounds, [115., 107.5, 165., 132.5]);
    ui.update(|v| v.0 = None);
    assert_eq!(ui.expect("Zoom").bounds, initial.bounds);
    assert!(!ui.frame_pending());
}
