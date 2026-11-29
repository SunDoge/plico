use plico::VirtualClock;
use plico::prelude::*;
use plico_desktop::{HostView, Source};
use plico_renderer::{
    FrameSource, GesturePhase, Point, TextContext, UiEvent, WheelDeltaMode, WheelEvent,
};
use std::time::Duration;

struct Cards {
    mode: Snap,
    gap: u16,
    leading: bool,
}

impl HostView for Cards {
    #[component]
    fn show(&mut self, cx: &mut UiContext<'_>) {
        column(cx)
            .width(160.)
            .height(100.)
            .gap(self.gap)
            .scroll_y(true)
            .scroll_snap(self.mode)
            .children(|cx| {
                if self.leading {
                    column(cx).height(60.).shrink(0.).children(|_| {});
                }
                for key in 0..4u64 {
                    column(cx)
                        .key(key)
                        .height(100.)
                        .shrink(0.)
                        .snap_align_y(Align::Start)
                        .children(|cx| {
                            button(cx).text(format!("Card {key}"));
                        });
                }
            });
    }
}

fn setup(mode: Snap) -> (Source<Cards>, VirtualClock, TextContext) {
    let clock = VirtualClock::default();
    let mut source = Source::with_clock(
        Cards {
            mode,
            gap: 50,
            leading: false,
        },
        clock.clone(),
    );
    let mut text = TextContext::new();
    source.build_frame(&mut text, 400, 300);
    (source, clock, text)
}

fn wheel(dy: f64, mode: WheelDeltaMode) -> UiEvent {
    UiEvent::Wheel(WheelEvent {
        position: Point { x: 20., y: 20. },
        delta_x: 0.,
        delta_y: dy,
        delta_mode: mode,
        phase: GesturePhase::Changed,
        modifiers: Modifiers::empty(),
    })
}

fn offset(source: &Source<Cards>) -> f32 {
    source
        .placed_nodes()
        .iter()
        .find(|node| node.scroll.scrollable[1])
        .unwrap()
        .scroll
        .offset[1]
}

#[test]
fn wheel_retargets_to_the_next_mark_and_bubbles_at_the_last() {
    let (mut source, clock, mut text) = setup(Snap::Mandatory);
    assert!(
        source
            .handle_event(wheel(40., WheelDeltaMode::Line))
            .handled
    );
    clock.advance(Duration::from_millis(80)).unwrap();
    source.build_frame(&mut text, 400, 300);
    assert!((0. ..150.).contains(&offset(&source)));
    assert!(
        source
            .handle_event(wheel(40., WheelDeltaMode::Line))
            .handled
    );
    clock.advance(Duration::from_secs(2)).unwrap();
    source.build_frame(&mut text, 400, 300);
    assert_eq!(offset(&source), 300.);
    source.set_reduced_motion(true);
    assert!(
        source
            .handle_event(wheel(40., WheelDeltaMode::Line))
            .handled
    );
    source.build_frame(&mut text, 400, 300);
    assert_eq!(offset(&source), 450.);
    assert!(
        !source
            .handle_event(wheel(40., WheelDeltaMode::Line))
            .handled
    );
}

#[test]
fn precise_scroll_rests_after_a_quiet_interval() {
    for (mode, expected) in [
        (Snap::Mandatory, 150.),
        (Snap::Proximity, 100.),
        (Snap::None, 100.),
    ] {
        let (mut source, clock, mut text) = setup(mode);
        assert!(
            source
                .handle_event(wheel(100., WheelDeltaMode::Pixel))
                .handled
        );
        source.build_frame(&mut text, 400, 300);
        assert_eq!(offset(&source), 100.);
        clock.advance(Duration::from_millis(149)).unwrap();
        source.build_frame(&mut text, 400, 300);
        assert_eq!(offset(&source), 100.);
        clock.advance(Duration::from_millis(1)).unwrap();
        source.build_frame(&mut text, 400, 300);
        clock.advance(Duration::from_secs(2)).unwrap();
        source.build_frame(&mut text, 400, 300);
        assert_eq!(offset(&source), expected);
    }
}

#[test]
fn first_mark_focus_navigation_and_reflow_keep_the_same_card() {
    use plico_renderer::{KeyEvent, KeyPhase, SemanticAction, SemanticRole};
    let clock = VirtualClock::default();
    let mut source = Source::with_clock(
        Cards {
            mode: Snap::Mandatory,
            gap: 50,
            leading: true,
        },
        clock,
    );
    source.set_reduced_motion(true);
    let mut text = TextContext::new();
    source.build_frame(&mut text, 400, 300);
    assert_eq!(offset(&source), 110.);
    let button = source
        .semantics()
        .node_by_role(SemanticRole::Button, "Card 1", None)
        .unwrap()
        .id;
    assert!(source.handle_semantic_action(SemanticAction::Focus { target: button }));
    source.build_frame(&mut text, 400, 300);
    assert_eq!(offset(&source), 260.);
    assert!(
        source
            .handle_event(UiEvent::Key(KeyEvent::logical(
                KeyPhase::Down,
                "ArrowDown",
                Modifiers::empty()
            )))
            .handled
    );
    source.build_frame(&mut text, 400, 300);
    assert_eq!(offset(&source), 410.);
    source.update(|view| view.gap = 65);
    source.build_frame(&mut text, 400, 300);
    assert_eq!(offset(&source), 455.);
}

struct VirtualRows {
    variable: bool,
    first: u64,
    built: usize,
    targets: Option<Vec<(usize, Align)>>,
}

impl HostView for VirtualRows {
    #[component]
    fn show(&mut self, cx: &mut UiContext<'_>) {
        self.built = 0;
        let first = self.first;
        let mut build = |cx: &mut UiContext<'_>, index| {
            self.built += 1;
            let height = if self.variable && index % 3 == 0 {
                52.
            } else {
                24.
            };
            button(cx)
                .text(format!("Row {}", first + index as u64))
                .height(height)
                .min_height(height);
        };
        if self.variable {
            let list = variable_virtual_list(cx, 400, 28.)
                .width(160.)
                .height(110.)
                .scroll_snap(Snap::Mandatory);
            let list = if let Some(targets) = &self.targets {
                list.snap_targets(targets.iter().copied())
            } else {
                list
            };
            list.rows(|index| first + index as u64, &mut build);
        } else {
            let list = virtual_list(cx, 1_000_000, 24.)
                .width(160.)
                .height(120.)
                .scroll_snap(Snap::Mandatory);
            let list = if let Some(targets) = &self.targets {
                list.snap_targets(targets.iter().copied())
            } else {
                list
            };
            list.rows(|index| first + index as u64, &mut build);
        }
    }
}

fn virtual_offset(source: &Source<VirtualRows>) -> [f32; 2] {
    let scroll = &source
        .placed_nodes()
        .iter()
        .find(|node| node.scroll.scrollable[1])
        .unwrap()
        .scroll;
    [scroll.offset[1], scroll.range[1]]
}

#[test]
fn fixed_virtual_list_can_snap_past_its_entire_mounted_window() {
    let clock = VirtualClock::default();
    let mut source = Source::with_clock(
        VirtualRows {
            variable: false,
            first: 0,
            built: 0,
            targets: None,
        },
        clock,
    );
    source.set_reduced_motion(true);
    let mut text = TextContext::new();
    source.build_frame(&mut text, 400, 300);
    assert!(
        source
            .handle_event(wheel(24_011., WheelDeltaMode::Line))
            .handled
    );
    source.build_frame(&mut text, 400, 300);
    source.build_frame(&mut text, 400, 300);
    assert_eq!(virtual_offset(&source)[0], 24_000.);
    assert!(source.view().built < 30);
    assert!(
        source
            .placed_nodes()
            .iter()
            .any(|node| node.paint.text.as_deref() == Some("Row 1000"))
    );
    source.update(|view| view.first = 1);
    source.build_frame(&mut text, 400, 300);
    assert_eq!(virtual_offset(&source)[0], 23_976.);
}

#[test]
fn variable_height_snap_finishes_after_measuring_new_rows() {
    let clock = VirtualClock::default();
    let mut source = Source::with_clock(
        VirtualRows {
            variable: true,
            first: 0,
            built: 0,
            targets: None,
        },
        clock.clone(),
    );
    let mut text = TextContext::new();
    source.build_frame(&mut text, 400, 300);
    source.build_frame(&mut text, 400, 300);
    assert!(
        source
            .handle_event(wheel(50_000., WheelDeltaMode::Line))
            .handled
    );
    for _ in 0..120 {
        clock.advance(Duration::from_millis(16)).unwrap();
        source.build_frame(&mut text, 400, 300);
    }
    let [offset, maximum] = virtual_offset(&source);
    assert!(offset > 8_000., "{offset} / {maximum}");
    assert_eq!(offset, maximum);
    assert!(source.view().built < 30);
}

#[test]
fn virtual_list_snaps_only_to_selected_rows_in_offset_order() {
    let clock = VirtualClock::default();
    let mut source = Source::with_clock(
        VirtualRows {
            variable: false,
            first: 0,
            built: 0,
            targets: Some(vec![
                (4000, Align::Center),
                (1001, Align::Start),
                (1000, Align::Start),
                (0, Align::Start),
                (1001, Align::End),
                (1_000_000, Align::End),
            ]),
        },
        clock,
    );
    source.set_reduced_motion(true);
    let mut text = TextContext::new();
    source.build_frame(&mut text, 400, 300);
    assert_eq!(virtual_offset(&source)[0], 0.);
    // Row 1001 aligns its end, which is physically before row 1000's start.
    for expected in [23_928., 24_000., 95_952.] {
        assert!(
            source
                .handle_event(wheel(40., WheelDeltaMode::Line))
                .handled
        );
        source.build_frame(&mut text, 400, 300);
        assert_eq!(virtual_offset(&source)[0], expected);
        assert!(source.view().built < 30);
    }
    assert!(
        !source
            .handle_event(wheel(40., WheelDeltaMode::Line))
            .handled
    );
    source.update(|view| {
        view.targets
            .as_mut()
            .unwrap()
            .retain(|&(row, _)| row != 4000)
    });
    source.build_frame(&mut text, 400, 300);
    assert_eq!(virtual_offset(&source)[0], 24_000.);
}

#[test]
fn changing_unmounted_targets_retargets_a_running_snap() {
    let clock = VirtualClock::default();
    let mut source = Source::with_clock(
        VirtualRows {
            variable: false,
            first: 0,
            built: 0,
            targets: Some(vec![(0, Align::Start), (1000, Align::Start)]),
        },
        clock.clone(),
    );
    let mut text = TextContext::new();
    source.build_frame(&mut text, 400, 300);
    assert!(
        source
            .handle_event(wheel(40., WheelDeltaMode::Line))
            .handled
    );
    // Neither target is mounted, so editing this list won't change any
    // of the present row declarations.
    source.update(|view| view.targets.as_mut().unwrap()[1] = (1200, Align::Start));
    source.build_frame(&mut text, 400, 300);
    assert_eq!(virtual_offset(&source)[0], 0.);
    clock.advance(Duration::from_secs(2)).unwrap();
    source.build_frame(&mut text, 400, 300);
    assert_eq!(virtual_offset(&source)[0], 28_800.);
}
