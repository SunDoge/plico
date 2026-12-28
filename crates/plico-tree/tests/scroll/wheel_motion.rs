use crate::{line_or_pixel_wheel as event, vertical_offset as offset};
use plico_tree::testing::prelude::*;

use plico_renderer::GesturePhase;
use plico_tree::widgets::ScrollAxis::{Horizontal, Vertical};

const HALF: Duration = Duration::from_millis(80);
const FULL: Duration = Duration::from_millis(160);

fn setup() -> TreeTester<super::virtual_list::FixedList> {
    super::virtual_list::fixed_list(|ui, label| {
        text(label).show(ui);
    })
}

fn notch(delta: f64) -> UiEvent {
    event(delta, WheelDeltaMode::Line)
}

fn send<V: TreeView>(ui: &mut TreeTester<V>, event: UiEvent) -> bool {
    ui.source.prepare_for_input(&mut ui.text, &event).unwrap();
    ui.handle_event(event).handled
}

#[test]
fn clock_samples_visible_rows_pauses_and_finishes_exactly() {
    let mut ui = setup();
    assert!(send(&mut ui, notch(4000.)));
    ui.frame();
    assert_eq!(offset(&ui), 0.);
    assert!(ui.frame_pending());
    ui.advance(HALF);
    assert_eq!(offset(&ui), 3500.);
    assert_eq!(ui.view().built.first(), Some(&84));
    assert!(ui.semantics().nodes.len() < 25);
    ui.frame();
    assert_eq!(offset(&ui), 3500.);
    ui.advance(HALF);
    assert_eq!(offset(&ui), 4000.);
    assert_eq!(ui.view().built.first(), Some(&97));
    assert!(!ui.frame_pending());
}

#[test]
fn projected_wheel_starts_on_the_first_frame_without_rewinding_on_reversal() {
    let lead = Duration::from_millis(4);
    let mut reference = setup();
    assert!(send(&mut reference, notch(40.)));
    reference.advance(lead);
    let projected = offset(&reference);
    assert!(projected > 1.);

    let mut ui = setup();
    let now = ui.source.tree.time().now;
    ui.source.set_presentation_lead(lead);
    assert!(send(&mut ui, notch(40.)));
    ui.frame();
    assert_eq!(offset(&ui), projected);
    assert_eq!(ui.source.tree.time().now, now);
    ui.source.set_presentation_lead(Duration::ZERO);
    ui.advance(Duration::from_millis(1));
    assert_eq!(offset(&ui), projected);
    assert!(send(&mut ui, notch(-40.)));
    ui.frame();
    assert_eq!(offset(&ui), projected);
    ui.advance(HALF);
    assert!(offset(&ui) > 0. && offset(&ui) < projected);
    ui.advance(FULL);
    assert_eq!(offset(&ui), 0.);
    assert!(!ui.frame_pending());
}

#[test]
fn successive_wheels_accumulate_and_can_reverse_without_jumping() {
    let mut ui = setup();
    assert!(send(&mut ui, notch(400.)));
    ui.advance(HALF);
    assert_eq!(offset(&ui), 350.);
    assert!(send(&mut ui, notch(400.)));
    ui.frame();
    assert_eq!(offset(&ui), 350.);
    ui.advance(FULL);
    assert_eq!(offset(&ui), 800.);

    assert!(send(&mut ui, notch(400.)));
    ui.advance(HALF);
    assert_eq!(offset(&ui), 1150.);
    assert!(send(&mut ui, notch(-600.)));
    ui.frame();
    assert_eq!(offset(&ui), 1150.);
    ui.advance(HALF);
    assert_eq!(offset(&ui), 625.);
    ui.advance(HALF);
    assert_eq!(offset(&ui), 550., "reversal starts at the visible position");
    assert!(send(&mut ui, notch(-1000.)));
    ui.advance(FULL);
    assert_eq!(offset(&ui), 0.);
    assert!(!ui.frame_pending());
    assert!(!send(&mut ui, notch(-40.)));
}

#[test]
fn successive_notches_keep_velocity_and_land_on_the_accumulated_target() {
    let mut ui = setup();
    assert!(send(&mut ui, notch(160.)));
    ui.advance(Duration::from_millis(79));
    let before = offset(&ui);
    ui.advance(Duration::from_millis(1));
    let at = offset(&ui);
    assert!(send(&mut ui, notch(160.)));
    ui.frame();
    assert_eq!(offset(&ui), at);
    ui.advance(Duration::from_millis(1));
    let after = offset(&ui);
    assert!(((after - at) - (at - before)).abs() < 0.06);

    let mut previous = after;
    for _ in 0..159 {
        ui.advance(Duration::from_millis(1));
        assert!((previous..=320.).contains(&offset(&ui)));
        previous = offset(&ui);
    }
    assert_eq!(previous, 320.);
    assert!(!ui.frame_pending());
}

#[test]
fn steady_wheel_input_keeps_frame_displacements_even() {
    // Sample every refresh, including the frame where the next notch arrives.
    // Ignore only the initial acceleration and the tail after releasing the wheel.
    for hz in [60, 120, 144] {
        let mut ui = setup();
        let mut position = offset(&ui);
        let mut steps = Vec::new();
        let mut elapsed = Duration::ZERO;
        for frame in 0..hz {
            if frame % (hz / 12) == 0 {
                assert!(send(&mut ui, notch(40.)));
            }
            let next = Duration::from_secs_f64(f64::from(frame + 1) / f64::from(hz));
            ui.advance(next - elapsed);
            elapsed = next;
            let current = offset(&ui);
            if frame >= hz / 3 {
                steps.push(current - position);
            }
            position = current;
        }
        let variation = steps.windows(2).map(|s| (s[1] - s[0]).abs()).sum::<f32>();
        let distance = steps.iter().sum::<f32>();
        assert!(variation < 0.1 * distance, "{hz} Hz: {steps:?}");
        ui.advance(FULL);
        assert_eq!(offset(&ui), 480.);
    }
}

#[test]
fn reduced_motion_snaps_pending_target_and_future_wheels() {
    let mut ui = setup();
    assert!(send(&mut ui, notch(4000.)));
    ui.advance(Duration::from_millis(40));
    ui.source
        .tree
        .set_display_preferences(DisplayPreferences::REDUCED_MOTION);
    assert_eq!(offset(&ui), 4000.);
    // Preference changes and the next wheel event can arrive in one batch.
    ui.handle_event(notch(200.)).assert_handled();
    ui.frame();
    assert_eq!(offset(&ui), 4200.);
    assert!(!ui.frame_pending());
}

#[test]
fn shrinking_content_cancels_out_of_range_motion() {
    let mut ui = setup();
    assert!(send(&mut ui, notch(4000.)));
    ui.advance(Duration::from_millis(40));
    ui.update(|view| view.count = 1);
    assert_eq!(offset(&ui), 0.);
    assert!(!ui.frame_pending());
    ui.advance(FULL);
    assert_eq!(offset(&ui), 0.);
}

#[test]
fn grabbing_thumb_interrupts_animation_and_dragging_is_direct() {
    let mut ui = setup();
    assert!(send(&mut ui, notch(4000.)));
    ui.advance(HALF);
    let position = crate::painted_thumb(&ui.scene, Vertical)
        .unwrap()
        .0
        .center();
    let pointer =
        |phase, y| UiEvent::mouse_drag(phase, Point::new(position.x, y), Modifiers::empty());
    assert!(send(&mut ui, pointer(PointerPhase::Down, position.y)));
    ui.frame();
    assert_eq!(offset(&ui), 3500.);
    assert!(!ui.frame_pending());
    assert!(send(&mut ui, pointer(PointerPhase::Move, position.y + 10.)));
    ui.frame();
    assert!(offset(&ui) > 3500.);
    assert!(!ui.frame_pending());
}

#[test]
fn nested_smooth_ports_chain_to_ancestors_and_settle() {
    let mut ui = TreeTester::render((400., 300.), |ui| {
        column().align(Align::Start).show(ui, |ui| {
            scroll().size(240., 180.).show(ui, |ui| {
                box_().height(100.).show(ui);
                scroll().size(220., 120.).show(ui, |ui| {
                    for index in 0..10 {
                        box_().key(index).height(40.).show(ui);
                    }
                });
                box_().height(300.).show(ui);
            });
        });
    });
    let event = UiEvent::scroll(Point::new(20., 110.), [0., 320.], WheelDeltaMode::Line);
    assert!(send(&mut ui, event));
    ui.frame();
    assert_eq!(ui.scroll_offsets(Vertical), [0., 0.]);
    ui.advance(HALF);
    assert_eq!(ui.scroll_offsets(Vertical), [35., 245.]);
    ui.advance(HALF);
    assert_eq!(ui.scroll_offsets(Vertical), [40., 280.]);
    assert_eq!(ui.source.tree.last_layout_runs(), 0);
    assert!(!ui.frame_pending());
}

#[test]
fn focusing_a_control_cancels_scroll_and_reveals_it_immediately() {
    let mut ui = TreeTester::render((400., 300.), |ui| {
        column().align(Align::Start).show(ui, |ui| {
            scroll().size(240., 180.).show(ui, |ui| {
                for index in 0..20 {
                    button(format!("Item {index}"))
                        .key(index)
                        .height(40.)
                        .show(ui);
                }
            });
        });
    });
    assert!(send(&mut ui, notch(400.)));
    assert!(ui.frame_pending());
    let target = ui.node_id(SemanticRole::Button, "Item 19");
    ui.focus(target);
    let (_, offset, range) = ui.scroll_viewports(Vertical)[0];
    assert_eq!(offset, range);
    // The focus ring can still animate after the viewport has settled.
    ui.advance(HALF);
    assert_eq!(ui.scroll_offsets(Vertical), [range]);
    assert_eq!(ui.source.tree.last_layout_runs(), 0);
    ui.advance(Duration::from_secs(1));
    assert_eq!(ui.scroll_offsets(Vertical), [range]);
    assert!(!ui.frame_pending());
}

#[test]
fn precise_trackpad_deltas_follow_fingers_without_extra_interpolation() {
    let mut ui = setup();
    let mut expected = 0.;
    for delta in [20.5, 1.25, -0.5, 40.] {
        assert!(send(&mut ui, event(delta, WheelDeltaMode::Pixel)));
        expected += delta as f32;
        ui.frame();
        assert_eq!(offset(&ui), expected);
        ui.advance(Duration::from_millis(16));
        assert_eq!(offset(&ui), expected);
        assert!(!ui.frame_pending());
    }
}

#[test]
fn touching_trackpad_cancels_wheel_glide_at_the_visible_offset() {
    for (delta, phase) in [
        (0., GesturePhase::Started),
        (0., GesturePhase::Changed),
        (20., GesturePhase::Changed),
        (-20., GesturePhase::Changed),
    ] {
        let mut ui = setup();
        assert!(send(&mut ui, notch(400.)));
        ui.advance(HALF);
        assert_eq!(offset(&ui), 350.);
        let UiEvent::Wheel(mut contact) = event(delta, WheelDeltaMode::Pixel) else {
            unreachable!();
        };
        contact.phase = phase;
        assert!(send(&mut ui, UiEvent::Wheel(contact)));
        ui.frame();
        assert_eq!(offset(&ui), 350. + delta as f32);
        ui.advance(FULL);
        assert_eq!(offset(&ui), 350. + delta as f32);
        assert!(!ui.frame_pending());
    }
}

#[test]
fn precise_contact_stops_both_axes_of_only_the_port_under_the_pointer() {
    let mut ui = TreeTester::render((400., 300.), |ui| {
        row().gap(12.).show(ui, |ui| {
            for key in ["left", "right"] {
                scroll()
                    .key(key)
                    .square(120.)
                    .both_axes()
                    .child(box_().square(820.))
                    .show(ui);
            }
        });
    });
    let UiEvent::Wheel(mut wheel) = notch(400.) else {
        unreachable!();
    };
    wheel.delta_x = 240.;
    assert!(send(&mut ui, UiEvent::Wheel(wheel)));
    wheel.position.x = 160.;
    assert!(send(&mut ui, UiEvent::Wheel(wheel)));
    ui.advance(HALF);
    assert_eq!(ui.scroll_offsets(Horizontal), [210., 210.]);
    assert_eq!(ui.scroll_offsets(Vertical), [350., 350.]);

    wheel.delta_x = 0.;
    wheel.delta_y = 0.;
    wheel.delta_mode = WheelDeltaMode::Pixel;
    for phase in [GesturePhase::Ended, GesturePhase::Cancelled] {
        wheel.phase = phase;
        assert!(!send(&mut ui, UiEvent::Wheel(wheel)));
    }
    wheel.position.x = 20.;
    wheel.phase = GesturePhase::Started;
    assert!(send(&mut ui, UiEvent::Wheel(wheel)));
    assert!(!send(&mut ui, UiEvent::Wheel(wheel)));
    wheel.phase = GesturePhase::Changed;
    wheel.delta_x = 1.5;
    assert!(send(&mut ui, UiEvent::Wheel(wheel)));
    ui.advance(HALF);
    assert_eq!(ui.scroll_offsets(Horizontal), [211.5, 240.]);
    assert_eq!(ui.scroll_offsets(Vertical), [350., 400.]);
    assert!(!ui.frame_pending());
}
