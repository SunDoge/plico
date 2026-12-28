#![cfg(feature = "wgpu")]

use kurbo::Shape;
use plico_desktop::{CaptureOptions, CaptureSession};
use plico_tree::testing::prelude::*;

#[derive(Default)]
struct Demo {
    shows: usize,
    clicks: usize,
    clip: bool,
}

impl TreeView for Demo {
    #[rustfmt::skip]
    fn show(&mut self, ui: &mut Ui<'_>) {
        self.shows += 1;
        column().size(200., 100.).background(Color::Literal(0x36556b)).show(ui, |ui| {
            column().absolute(40., 30.).size(120., 40.).clip(self.clip).show(ui, |ui| {
                button("Continue").size(120., 40.).radius(20.).material(LiquidGlass::regular())
                    .on_click(|| self.clicks += 1).show(ui);
            });
        });
    }
}

fn fixture(clip: bool) -> TreeTester<Demo> {
    TreeTester::with_viewport(
        Demo {
            clip,
            ..Default::default()
        },
        (200., 100.),
    )
}

fn feedback(ui: &TreeTester<Demo>) -> [f32; 2] {
    ui.scene
        .find_command_map(|command| match command {
            PaintCommand::Shader { effect, .. } => effect.values()[16..18].try_into().ok(),
            _ => None,
        })
        .unwrap()
}

fn pointer(ui: &mut TreeTester<Demo>, phase: PointerPhase, x: f64) {
    ui.dispatch_event(PointerButton::Primary.at(phase, Point::new(x, 50.)));
}

#[test]
fn hover_and_press_sample_the_clock_without_redeclaring_or_moving_content() {
    let mut ui = fixture(false);
    let bounds = ui.expect("Continue").bounds;
    let shows = ui.view().shows;
    pointer(&mut ui, PointerPhase::Move, 100.);
    assert_eq!(feedback(&ui), [0., 0.]);
    ui.advance(Duration::from_millis(60));
    assert_eq!(feedback(&ui), [0.5, 0.]);
    ui.advance(Duration::from_millis(60));
    assert_eq!(feedback(&ui), [1., 0.]);
    assert!(!ui.frame_pending());
    assert_eq!(ui.view().shows, shows);
    pointer(&mut ui, PointerPhase::Down, 100.);
    let shows = ui.view().shows;
    ui.advance(Duration::from_millis(75));
    assert_eq!(feedback(&ui), [1., 0.5]);
    ui.advance(Duration::from_millis(75));
    assert_eq!(feedback(&ui), [1., 1.]);
    assert_eq!(ui.view().shows, shows);
    assert_eq!(ui.expect("Continue").bounds, bounds);
    assert_eq!(ui.source.tree.last_layout_runs(), 0);
    assert!(!ui.frame_pending());
    pointer(&mut ui, PointerPhase::Up, 100.);
    assert_eq!(ui.view().clicks, 1);

    ui.set_reduced_motion(true);
    assert_eq!(feedback(&ui), [1., 0.]);
    assert!(!ui.frame_pending());
    ui.click_point(39.4, 50.);
    assert_eq!(ui.view().clicks, 1);
}

#[test]
fn press_does_not_restart_the_hover_channel() {
    let mut ui = fixture(false);
    pointer(&mut ui, PointerPhase::Move, 100.);
    ui.advance(Duration::from_millis(60));
    pointer(&mut ui, PointerPhase::Down, 100.);
    ui.advance(Duration::from_millis(60));
    assert_eq!(feedback(&ui), [1., 0.4]);
}

#[test]
fn material_preserves_keyboard_focus_chrome() {
    let mut ui = fixture(false);
    ui.press_key("Tab");
    ui.advance(Duration::from_millis(160));
    ui.assert_focused(ui.expect("Continue").id);
    plico_renderer::assert_draws!(ui.scene, PaintCommand::Stroke { .. });
}

#[plico_test::gpu]
fn glass_growth_stays_inside_parent_clip_without_expanding_layout_or_hiding_backdrop() {
    let mut capture = CaptureSession::default();
    let options = CaptureOptions::new(200, 100);
    for clip in [false, true] {
        let mut ui = fixture(clip);
        let baseline = capture.render(&mut ui.source, options).unwrap();
        let bounds = ui.expect("Continue").bounds;
        assert!(baseline.pixel(54, 50)[2] < 230);
        pointer(&mut ui, PointerPhase::Down, 100.);
        ui.advance(Duration::from_millis(150));
        assert!(
            ui.scene.flattened().commands.iter().all(|command| {
                let PaintCommand::Fill {
                    shape, transform, ..
                } = command
                else {
                    return true;
                };
                !transform
                    .transform_rect_bbox(shape.bounding_box())
                    .contains_rect(kurbo::Rect::new(40., 30., 160., 70.))
                    || transform.transform_rect_bbox(shape.bounding_box()).width() != 120.
            }),
            "button state painted a fill under the backdrop effect"
        );
        let pressed = capture.render(&mut ui.source, options).unwrap();
        assert_eq!(ui.expect("Continue").bounds, bounds);
        if clip {
            for y in 0..100 {
                for x in 0..200 {
                    if !(40..160).contains(&x) || !(30..70).contains(&y) {
                        assert_eq!(
                            baseline.pixel(x, y),
                            pressed.pixel(x, y),
                            "escaped clip at {x},{y}"
                        );
                    }
                }
            }
        } else {
            assert_ne!(baseline.pixel(39, 50), pressed.pixel(39, 50));
            assert_eq!(baseline.pixel(37, 50), pressed.pixel(37, 50));
        }
    }
}
