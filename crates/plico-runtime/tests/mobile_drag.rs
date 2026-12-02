//! Parent-space movement and input delivery between presentation frames.
use plico::{prelude::*, widgets::mobile::page_view};
use plico_renderer::{
    FrameSource, Point, PointerButton, PointerEvent, PointerPhase, SemanticRole, TextContext,
    UiEvent,
};
use plico_runtime::{HostView, Source};

#[derive(Default)]
struct ScaledPager {
    page: usize,
    declarations: usize,
}

impl HostView for ScaledPager {
    fn show(&mut self, cx: &mut UiContext) {
        self.declarations += 1;
        column(cx)
            .width(240.)
            .height(100.)
            .scale(0.5, 0.5)
            .children(|cx| {
                page_view(cx, "Pages", &mut self.page, 4, |cx, index| {
                    text!(cx, "Page {index}");
                });
            });
    }
}

fn hover(source: &mut Source<ScaledPager>, x: f64, y: f64) {
    pointer(source, PointerPhase::Move, x, y, false);
}

fn send(source: &mut Source<ScaledPager>, phase: PointerPhase, x: f64, y: f64) {
    pointer(
        source,
        phase,
        x,
        y,
        matches!(phase, PointerPhase::Down | PointerPhase::Move),
    );
}

fn pointer(source: &mut Source<ScaledPager>, phase: PointerPhase, x: f64, y: f64, held: bool) {
    source.handle_event(UiEvent::Pointer(PointerEvent {
        phase,
        position: Point { x, y },
        button: matches!(phase, PointerPhase::Up | PointerPhase::Down)
            .then_some(PointerButton::Primary),
        buttons: u32::from(held),
        modifiers: Default::default(),
        properties: Default::default(),
    }));
}

#[test]
fn a_scaled_pager_lands_on_the_same_page_with_or_without_intermediate_frames() {
    for frames_between_inputs in [false, true] {
        let mut ui = Source::with_clock(ScaledPager::default(), plico::VirtualClock::default());
        ui.set_display_preferences(plico::DisplayPreferences {
            reduce_motion: true,
            ..Default::default()
        });
        let mut text = TextContext::new();
        for _ in 0..3 {
            ui.build_frame(&mut text, 400, 300);
        }
        let [left, top, right, bottom] = ui
            .semantics()
            .node_by_role(SemanticRole::Group, "Pages", None)
            .unwrap()
            .bounds
            .map(f64::from);
        assert!((right - left - 120.).abs() <= 1.);
        let x = left + (right - left) * 0.9;
        let y = (top + bottom) * 0.5;
        for (phase, dx) in [
            (PointerPhase::Down, 0.),
            (PointerPhase::Move, -60.),
            (PointerPhase::Up, -80.),
        ] {
            send(&mut ui, phase, x + dx, y);
            if frames_between_inputs {
                ui.build_frame(&mut text, 400, 300);
            }
        }
        // The later hover must not replace the drag's release coordinates.
        hover(&mut ui, x, y);
        ui.build_frame(&mut text, 400, 300);
        assert_eq!(
            ui.view().page,
            1,
            "intermediate frames: {frames_between_inputs}"
        );
    }
}

#[test]
fn moving_over_a_resting_pager_does_not_redeclare_it() {
    let mut ui = Source::with_clock(ScaledPager::default(), plico::VirtualClock::default());
    let mut text = TextContext::new();
    let mut scene = plico_renderer::Scene::new();
    for _ in 0..3 {
        ui.render_frame(&mut scene, &mut text, (400, 300), 1.)
            .unwrap();
    }
    let [left, top, _, _] = ui
        .semantics()
        .node_by_role(SemanticRole::Group, "Pages", None)
        .unwrap()
        .bounds
        .map(f64::from);
    hover(&mut ui, left + 10., top + 10.);
    ui.render_frame(&mut scene, &mut text, (400, 300), 1.)
        .unwrap();
    let initial = ui.view().declarations;
    for i in 1..=8 {
        hover(&mut ui, left + 10. + f64::from(i), top + 10.);
        ui.render_frame(&mut scene, &mut text, (400, 300), 1.)
            .unwrap();
    }
    assert_eq!(ui.view().declarations, initial);
}

#[test]
fn a_short_flick_uses_event_velocity_even_when_no_frame_was_drawn() {
    for (hold_ms, expected) in [(0, 1), (100, 0)] {
        let clock = plico::VirtualClock::default();
        let mut ui = Source::with_clock(ScaledPager::default(), clock.clone());
        ui.set_display_preferences(plico::DisplayPreferences {
            reduce_motion: true,
            ..Default::default()
        });
        let mut text = TextContext::new();
        for _ in 0..3 {
            ui.build_frame(&mut text, 400, 300);
        }
        let [left, top, right, bottom] = ui
            .semantics()
            .node_by_role(SemanticRole::Group, "Pages", None)
            .unwrap()
            .bounds
            .map(f64::from);
        let (x, y) = ((right + left) * 0.5, (bottom + top) * 0.5);
        send(&mut ui, PointerPhase::Down, x, y);
        for step in 1..=4 {
            clock.advance(std::time::Duration::from_millis(8)).unwrap();
            send(&mut ui, PointerPhase::Move, x - f64::from(step) * 4., y);
        }
        clock
            .advance(std::time::Duration::from_millis(hold_ms))
            .unwrap();
        send(&mut ui, PointerPhase::Up, x - 16., y);
        // Simulate a busy render thread; release velocity belongs to the event.
        clock
            .advance(std::time::Duration::from_millis(150))
            .unwrap();
        ui.build_frame(&mut text, 400, 300);
        assert_eq!(ui.view().page, expected, "hold {hold_ms} ms");
    }
}
