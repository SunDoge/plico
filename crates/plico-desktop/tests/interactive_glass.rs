#![cfg(feature = "wgpu")]

use std::time::Duration;

use kurbo::Shape;
use plico::DisplayPreferences;
use plico_desktop::{CaptureOptions, CaptureSession, CapturedFrame};
use plico_renderer::{PaintCommand, Point, PointerButton, PointerEvent, PointerPhase, UiEvent};
use plico_tree::{Size, TreeTester, prelude::*};

#[derive(Default)]
struct Demo {
    shows: usize,
    clicks: usize,
    clip: bool,
}

impl TreeView for Demo {
    fn show(&mut self, ui: &mut Ui<'_>) {
        self.shows += 1;
        column()
            .size(200., 100.)
            .background(Color::Literal(0x36556b))
            .show(ui, |ui| {
                column()
                    .absolute(40., 30.)
                    .size(120., 40.)
                    .clip(self.clip)
                    .show(ui, |ui| {
                        if button("Continue")
                            .width(120.)
                            .height(40.)
                            .radius(20.)
                            .material(LiquidGlass::regular())
                            .show(ui)
                            .clicked()
                        {
                            self.clicks += 1;
                        }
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
        Size::new(200., 100.),
    )
}

fn feedback(ui: &TreeTester<Demo>) -> [f32; 2] {
    ui.scene
        .flattened()
        .commands
        .iter()
        .find_map(|command| match command {
            PaintCommand::Shader { effect, .. } => effect.values()[16..18].try_into().ok(),
            _ => None,
        })
        .unwrap()
}

fn pointer(ui: &mut TreeTester<Demo>, phase: PointerPhase, x: f64) {
    ui.source.dispatch(
        &mut ui.text,
        UiEvent::Pointer(PointerEvent {
            phase,
            position: Point { x, y: 50. },
            button: Some(PointerButton::Primary),
            buttons: u32::from(phase == PointerPhase::Down),
            modifiers: Default::default(),
            properties: Default::default(),
        }),
    );
    ui.frame();
}

#[test]
fn hover_and_press_sample_the_clock_without_redeclaring_or_moving_content() {
    let mut ui = fixture(false);
    let bounds = ui.find("Continue").unwrap().bounds;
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
    assert_eq!(ui.find("Continue").unwrap().bounds, bounds);
    assert_eq!(ui.source.tree.last_layout_runs(), 0);
    assert!(!ui.frame_pending());
    pointer(&mut ui, PointerPhase::Up, 100.);
    assert_eq!(ui.view().clicks, 1);

    ui.source.tree.set_display_preferences(DisplayPreferences {
        reduce_motion: true,
        ..Default::default()
    });
    ui.frame();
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
    assert_eq!(ui.semantics().focus, Some(ui.find("Continue").unwrap().id));
    assert!(
        ui.scene
            .flattened()
            .commands
            .iter()
            .any(|command| matches!(command, PaintCommand::Stroke { .. }))
    );
}

fn pixel(frame: &CapturedFrame, x: usize, y: usize) -> &[u8] {
    let i = (y * frame.width() as usize + x) * 4;
    &frame.rgba()[i..i + 4]
}

#[test]
#[ignore = "requires a working wgpu adapter"]
fn glass_growth_stays_inside_parent_clip_without_expanding_layout_or_hiding_backdrop() {
    let mut capture = CaptureSession::default();
    let options = CaptureOptions::new(200, 100);
    for clip in [false, true] {
        let mut ui = fixture(clip);
        let baseline = capture.render(&mut ui.source, options).unwrap();
        let bounds = ui.find("Continue").unwrap().bounds;
        assert!(pixel(&baseline, 54, 50)[2] < 230);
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
        assert_eq!(ui.find("Continue").unwrap().bounds, bounds);
        if clip {
            for y in 0..100 {
                for x in 0..200 {
                    if !(40..160).contains(&x) || !(30..70).contains(&y) {
                        assert_eq!(
                            pixel(&baseline, x, y),
                            pixel(&pressed, x, y),
                            "escaped clip at {x},{y}"
                        );
                    }
                }
            }
        } else {
            assert_ne!(pixel(&baseline, 39, 50), pixel(&pressed, 39, 50));
            assert_eq!(pixel(&baseline, 37, 50), pixel(&pressed, 37, 50));
        }
    }
}
