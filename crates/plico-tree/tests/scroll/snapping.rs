use crate::{line_or_pixel_wheel as wheel, vertical_offset as offset};
use plico_tree::testing::prelude::*;

struct Cards {
    mode: Snap,
    gap: f32,
    leading: bool,
}
impl TreeView for Cards {
    #[rustfmt::skip]
    fn show(&mut self, ui: &mut Ui<'_>) {
        column().align(Align::Start).show(ui, |ui| {
            scroll().size(160., 100.).gap(self.gap).snap(self.mode).show(ui, |ui| {
                if self.leading {
                    box_().height(60.).show(ui);
                }
                for key in 0..4_u64 {
                    column().key(key).height(100.).snap_align(Align::Start).child(button(format!("Card {key}")))
                        .show(ui);
                }
            });
        });
    }
}

fn cards(mode: Snap, leading: bool) -> TreeTester<Cards> {
    TreeTester::with_viewport(
        Cards {
            mode,
            gap: 50.,
            leading,
        },
        (400., 300.),
    )
}

#[test]
fn wheel_retargets_to_the_next_mark_and_bubbles_at_the_last() {
    let mut ui = cards(Snap::Mandatory, false);
    let notch = || wheel(40., WheelDeltaMode::Line);
    ui.dispatch_without_frame(notch()).assert_handled();
    ui.advance(Duration::from_millis(80));
    assert!((0. ..150.).contains(&offset(&ui)));
    ui.dispatch_without_frame(notch()).assert_handled();
    ui.advance(Duration::from_secs(2));
    assert_eq!(offset(&ui), 300.);
    ui.set_reduced_motion(true);
    ui.dispatch_without_frame(notch()).assert_handled();
    ui.frame();
    assert_eq!(offset(&ui), 450.);
    assert!(!ui.dispatch_without_frame(notch()).handled);
}

#[test]
fn precise_scroll_rests_after_a_quiet_interval() {
    for (mode, expected) in [
        (Snap::Mandatory, 150.),
        (Snap::Proximity, 100.),
        (Snap::None, 100.),
    ] {
        let mut ui = cards(mode, false);
        ui.dispatch_event(wheel(100., WheelDeltaMode::Pixel))
            .assert_handled();
        assert_eq!(offset(&ui), 100.);
        assert!(!ui.frame_pending());
        ui.advance(Duration::from_millis(149));
        assert_eq!(offset(&ui), 100.);
        ui.advance(Duration::from_millis(1));
        ui.advance(Duration::from_secs(2));
        assert_eq!(offset(&ui), expected);
    }
}

#[test]
fn first_mark_focus_navigation_and_reflow_keep_the_same_card() {
    use plico_renderer::SemanticRole;
    let mut ui = cards(Snap::Mandatory, true);
    ui.set_reduced_motion(true);
    assert_eq!(offset(&ui), 110.);
    let button = ui.node_id(SemanticRole::Button, "Card 1");
    ui.focus(button);
    assert_eq!(offset(&ui), 260.);
    let arrow = UiEvent::key_down("ArrowDown", Modifiers::empty());
    ui.dispatch_without_frame(arrow).assert_handled();
    ui.frame();
    assert_eq!(offset(&ui), 410.);
    ui.update(|cards| cards.gap = 65.);
    assert_eq!(offset(&ui), 455.);
}

#[test]
fn horizontal_cards_snap_in_logical_order_in_both_directions() {
    #[rustfmt::skip]
    fn horizontal_cards(state: &mut Direction, ui: &mut Ui<'_>) {
        column().align(Align::Start).show(ui, |ui| {
            scroll().axis(ScrollAxis::Horizontal).direction(*state).size(100., 80.).gap(12.)
                .snap(Snap::Mandatory).show(ui, |ui| {
                    for card in 0..3 {
                        column().key(card).size(100., 80.).snap_align(Align::Start).child(text(format!("Card {card}")))
                            .show(ui);
                    }
                });
        });
    }

    for (direction, sign) in [(Direction::Ltr, 1.), (Direction::Rtl, -1.)] {
        let mut ui = TreeTester::render_with((400., 300.), direction, horizontal_cards);
        ui.set_reduced_motion(true);
        let (viewport, _, maximum) = ui.scroll_viewports(ScrollAxis::Horizontal)[0];
        assert_eq!(maximum, 224., "{direction:?}, {viewport:?}");
        for expected in [112., 224.] {
            let point = viewport.center();
            let event = UiEvent::scroll(
                Point::new(point.x, point.y),
                [40. * sign, 0.],
                WheelDeltaMode::Line,
            );
            assert!(
                ui.dispatch_event(event).handled,
                "{direction:?}, {expected}"
            );
            assert_eq!(ui.scroll_offsets(ScrollAxis::Horizontal), [expected]);
        }
    }
}

struct VirtualRows {
    variable: bool,
    first: u64,
    built: usize,
    targets: Option<VirtualSnapTargets>,
}

impl TreeView for VirtualRows {
    #[rustfmt::skip]
    fn show(&mut self, ui: &mut Ui<'_>) {
        self.built = 0;
        let first = self.first;
        let variable = self.variable;
        let snap = VirtualListSnap {
            mode: Snap::Mandatory,
            targets: self.targets.as_ref(),
            ..Default::default()
        };
        let mut build = |ui: &mut Ui<'_>, index| {
            self.built += 1;
            let height = if variable && index % 3 == 0 { 52. } else { 24. };
            button(format!("Row {}", first + index as u64)).height(height).min_height(height).show(ui);
        };
        column().width(160.).show(ui, |ui| {
            let list = if variable {
                each(0..400).estimated_item_height(28.).height(110.)
            } else {
                each(0..1_000_000).item_height(24.).height(120.)
            };
            list.key(|index| first + index as u64).snap(snap).show(ui, &mut build);
        });
    }
}

fn virtual_rows(variable: bool, targets: Option<Vec<(usize, Align)>>) -> TreeTester<VirtualRows> {
    TreeTester::with_viewport(
        VirtualRows {
            variable,
            first: 0,
            built: 0,
            targets: targets.map(snap_targets),
        },
        (400., 300.),
    )
}

fn snap_targets(rows: impl IntoIterator<Item = (usize, Align)>) -> VirtualSnapTargets {
    VirtualSnapTargets::new(rows, 1_000_000)
}

#[test]
fn fixed_virtual_list_can_snap_past_its_entire_mounted_window() {
    let mut ui = virtual_rows(false, None);
    ui.set_reduced_motion(true);
    ui.dispatch_event(wheel(24_011., WheelDeltaMode::Line))
        .assert_handled();
    assert_eq!(offset(&ui), 24_000.);
    assert!(ui.view().built < 30);
    let row = ui.expect("Row 1000").id;
    ui.update(|view| view.first = 1);
    assert_eq!(offset(&ui), 23_976.);
    assert_eq!(ui.expect("Row 1000").id, row);
}

#[test]
fn variable_height_snap_finishes_after_measuring_new_rows() {
    let mut ui = virtual_rows(true, None);
    ui.dispatch_without_frame(wheel(50_000., WheelDeltaMode::Line))
        .assert_handled();
    for _ in 0..120 {
        ui.advance(Duration::from_millis(16));
    }
    let (_, offset, maximum) = ui.scroll_viewports(ScrollAxis::Vertical)[0];
    assert!(offset > 8_000., "{offset} / {maximum}");
    assert_eq!(offset, maximum);
    assert!(ui.view().built < 30);
}

#[test]
fn virtual_list_snaps_only_to_selected_rows_in_offset_order() {
    let mut ui = virtual_rows(
        false,
        Some(vec![
            (4000, Align::Center),
            (1001, Align::Start),
            (1000, Align::Start),
            (0, Align::Start),
            (1001, Align::End),
            (1_000_000, Align::End),
        ]),
    );
    ui.set_reduced_motion(true);
    assert_eq!(offset(&ui), 0.);
    // Row 1001 aligns its end, which is physically before row 1000's start.
    for expected in [23_928., 24_000., 95_952.] {
        ui.dispatch_event(wheel(40., WheelDeltaMode::Line))
            .assert_handled();
        assert_eq!(offset(&ui), expected);
        assert!(ui.view().built < 30);
    }
    assert!(
        !ui.dispatch_without_frame(wheel(40., WheelDeltaMode::Line))
            .handled
    );
    ui.update(|view| {
        view.targets = Some(snap_targets([
            (0, Align::Start),
            (1000, Align::Start),
            (1001, Align::End),
        ]));
    });
    assert_eq!(offset(&ui), 24_000.);
}

#[test]
fn changing_unmounted_targets_retargets_a_running_snap() {
    let mut ui = virtual_rows(false, Some(vec![(0, Align::Start), (1000, Align::Start)]));
    ui.dispatch_without_frame(wheel(40., WheelDeltaMode::Line))
        .assert_handled();
    // The destination is not mounted, and editing the target leaves the mounted rows intact.
    ui.update(|view| view.targets = Some(snap_targets([(0, Align::Start), (1200, Align::Start)])));
    assert_eq!(offset(&ui), 0.);
    ui.advance(Duration::from_secs(2));
    assert_eq!(offset(&ui), 28_800.);
}
