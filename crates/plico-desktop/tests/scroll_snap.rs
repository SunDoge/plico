#[path = "../../../tests/support/wheel.rs"]
mod wheel_events;
use plico_renderer::{FrameSource, Modifiers, Point, UiEvent, WheelDeltaMode};
use plico_tree::{Size, TreeTester, prelude::*};
use std::time::Duration;

struct Cards {
    mode: Snap,
    gap: f32,
    leading: bool,
}
impl plico_tree::TreeView for Cards {
    fn show(&mut self, ui: &mut plico_tree::Ui<'_>) {
        column().align(Align::Start).show(ui, |ui| {
            scroll()
                .size(160., 100.)
                .gap(self.gap)
                .snap(self.mode)
                .show(ui, |ui| {
                    if self.leading {
                        box_().height(60.).show(ui);
                    }
                    for key in 0..4_u64 {
                        column()
                            .key(key)
                            .height(100.)
                            .snap_align(Align::Start)
                            .show(ui, |ui| {
                                button(format!("Card {key}")).show(ui);
                            });
                    }
                });
        });
    }
}

fn cards(mode: Snap, leading: bool) -> plico_tree::TreeTester<Cards> {
    plico_tree::TreeTester::with_viewport(
        Cards {
            mode,
            gap: 50.,
            leading,
        },
        plico_tree::Size::new(400., 300.),
    )
}

fn wheel(dy: f64, mode: WheelDeltaMode) -> UiEvent {
    wheel_events::scroll(Point { x: 20., y: 20. }, [0., dy], mode)
}

fn offset<V: plico_tree::TreeView>(ui: &plico_tree::TreeTester<V>) -> f32 {
    ui.scroll_offsets(plico_tree::widgets::ScrollAxis::Vertical)[0]
}

fn no_motion<V: plico_tree::TreeView>(ui: &mut plico_tree::TreeTester<V>) {
    ui.source
        .tree
        .set_display_preferences(plico::DisplayPreferences {
            reduce_motion: true,
            ..Default::default()
        });
    ui.frame();
}

#[test]
fn wheel_retargets_to_the_next_mark_and_bubbles_at_the_last() {
    let mut ui = cards(Snap::Mandatory, false);
    let notch = || wheel(40., WheelDeltaMode::Line);
    assert!(ui.source.dispatch(&mut ui.text, notch()).handled);
    ui.advance(Duration::from_millis(80));
    assert!((0. ..150.).contains(&offset(&ui)));
    assert!(ui.source.dispatch(&mut ui.text, notch()).handled);
    ui.advance(Duration::from_secs(2));
    assert_eq!(offset(&ui), 300.);
    no_motion(&mut ui);
    assert!(ui.source.dispatch(&mut ui.text, notch()).handled);
    ui.frame();
    assert_eq!(offset(&ui), 450.);
    assert!(!ui.source.dispatch(&mut ui.text, notch()).handled);
}

#[test]
fn precise_scroll_rests_after_a_quiet_interval() {
    for (mode, expected) in [
        (Snap::Mandatory, 150.),
        (Snap::Proximity, 100.),
        (Snap::None, 100.),
    ] {
        let mut ui = cards(mode, false);
        assert!(
            ui.source
                .dispatch(&mut ui.text, wheel(100., WheelDeltaMode::Pixel))
                .handled
        );
        ui.frame();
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
    use plico_renderer::{KeyEvent, KeyPhase, SemanticAction, SemanticRole};
    let mut ui = cards(Snap::Mandatory, true);
    no_motion(&mut ui);
    assert_eq!(offset(&ui), 110.);
    let button = ui
        .semantics()
        .node_by_role(SemanticRole::Button, "Card 1", None)
        .unwrap()
        .id;
    assert!(
        ui.source
            .handle_semantic_action(SemanticAction::Focus { target: button })
    );
    ui.frame();
    assert_eq!(offset(&ui), 260.);
    let arrow = UiEvent::Key(KeyEvent::logical(
        KeyPhase::Down,
        "ArrowDown",
        Modifiers::empty(),
    ));
    assert!(ui.source.dispatch(&mut ui.text, arrow).handled);
    ui.frame();
    assert_eq!(offset(&ui), 410.);
    ui.source.update(|cards| cards.gap = 65.);
    ui.frame();
    assert_eq!(offset(&ui), 455.);
}

#[test]
fn horizontal_cards_snap_in_logical_order_in_both_directions() {
    struct Carousel(plico::Direction);
    impl TreeView for Carousel {
        fn show(&mut self, ui: &mut Ui<'_>) {
            column().align(Align::Start).show(ui, |ui| {
                scroll()
                    .axis(ScrollAxis::Horizontal)
                    .direction(self.0)
                    .size(100., 80.)
                    .gap(12.)
                    .snap(Snap::Mandatory)
                    .show(ui, |ui| {
                        for card in 0..3 {
                            column()
                                .key(card)
                                .size(100., 80.)
                                .snap_align(Align::Start)
                                .show(ui, |ui| text(format!("Card {card}")).show(ui));
                        }
                    });
            });
        }
    }

    for (direction, sign) in [(plico::Direction::Ltr, 1.), (plico::Direction::Rtl, -1.)] {
        let mut ui = TreeTester::with_viewport(Carousel(direction), Size::new(400., 300.));
        no_motion(&mut ui);
        let (viewport, _, maximum) = ui.scroll_viewports(ScrollAxis::Horizontal)[0];
        assert_eq!(maximum, 224., "{direction:?}, {viewport:?}");
        for expected in [112., 224.] {
            let point = viewport.center();
            let event = wheel_events::scroll(
                Point {
                    x: point.x,
                    y: point.y,
                },
                [40. * sign, 0.],
                WheelDeltaMode::Line,
            );
            assert!(
                ui.source.dispatch(&mut ui.text, event).handled,
                "{direction:?}, {expected}"
            );
            ui.frame();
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
            button(format!("Row {}", first + index as u64))
                .height(height)
                .min_height(height)
                .show(ui);
        };
        column().width(160.).show(ui, |ui| {
            if variable {
                variable_virtual_list_with_options(
                    ui,
                    400,
                    28.,
                    110.,
                    |index| first + index as u64,
                    VariableVirtualListOptions {
                        snap,
                        ..Default::default()
                    },
                    &mut build,
                );
            } else {
                virtual_list_with_snap(
                    ui,
                    1_000_000,
                    24.,
                    120.,
                    |index| first + index as u64,
                    snap,
                    &mut build,
                );
            }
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
        Size::new(400., 300.),
    )
}

fn snap_targets(rows: impl IntoIterator<Item = (usize, Align)>) -> VirtualSnapTargets {
    VirtualSnapTargets::new(rows, 1_000_000)
}

#[test]
fn fixed_virtual_list_can_snap_past_its_entire_mounted_window() {
    let mut ui = virtual_rows(false, None);
    no_motion(&mut ui);
    assert!(
        ui.source
            .dispatch(&mut ui.text, wheel(24_011., WheelDeltaMode::Line))
            .handled
    );
    ui.frame();
    assert_eq!(offset(&ui), 24_000.);
    assert!(ui.view().built < 30);
    let row = ui.find("Row 1000").unwrap().id;
    ui.source.update(|view| view.first = 1);
    ui.frame();
    assert_eq!(offset(&ui), 23_976.);
    assert_eq!(ui.find("Row 1000").unwrap().id, row);
}

#[test]
fn variable_height_snap_finishes_after_measuring_new_rows() {
    let mut ui = virtual_rows(true, None);
    assert!(
        ui.source
            .dispatch(&mut ui.text, wheel(50_000., WheelDeltaMode::Line))
            .handled
    );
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
    no_motion(&mut ui);
    assert_eq!(offset(&ui), 0.);
    // Row 1001 aligns its end, which is physically before row 1000's start.
    for expected in [23_928., 24_000., 95_952.] {
        assert!(
            ui.source
                .dispatch(&mut ui.text, wheel(40., WheelDeltaMode::Line))
                .handled
        );
        ui.frame();
        assert_eq!(offset(&ui), expected);
        assert!(ui.view().built < 30);
    }
    assert!(
        !ui.source
            .dispatch(&mut ui.text, wheel(40., WheelDeltaMode::Line))
            .handled
    );
    ui.source.update(|view| {
        view.targets = Some(snap_targets([
            (0, Align::Start),
            (1000, Align::Start),
            (1001, Align::End),
        ]));
    });
    ui.frame();
    assert_eq!(offset(&ui), 24_000.);
}

#[test]
fn changing_unmounted_targets_retargets_a_running_snap() {
    let mut ui = virtual_rows(false, Some(vec![(0, Align::Start), (1000, Align::Start)]));
    assert!(
        ui.source
            .dispatch(&mut ui.text, wheel(40., WheelDeltaMode::Line))
            .handled
    );
    // The destination is not mounted, and editing the target leaves the mounted rows intact.
    ui.source.update(|view| {
        view.targets = Some(snap_targets([(0, Align::Start), (1200, Align::Start)]))
    });
    ui.frame();
    assert_eq!(offset(&ui), 0.);
    ui.advance(Duration::from_secs(2));
    assert_eq!(offset(&ui), 28_800.);
}
