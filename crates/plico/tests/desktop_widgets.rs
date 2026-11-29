//! The desktop-paradigm widgets: tab strips, toasts and the transient-state
//! layer they rely on. Interaction flows run through the real Engine so the
//! semantic nodes and changes surface exactly as applications see them.
use plico::Easing;
use plico::prelude::*;
use plico::{Engine, Entity, FrameTime};
use std::time::Duration;

fn named(engine: &Engine, label: &str) -> Entity {
    fn walk(engine: &Engine, id: Entity, label: &str) -> Option<Entity> {
        let node = engine.node(id).unwrap();
        if node.text == label {
            return Some(id);
        }
        node.children.iter().find_map(|id| walk(engine, *id, label))
    }
    walk(engine, engine.root(), label).unwrap()
}

fn frame(engine: &mut Engine, view: impl FnOnce(&mut UiContext<'_>)) {
    engine.frame_declarations(view).unwrap();
}

#[test]
fn tabs_report_selection_changes_and_mark_the_chosen_tab() {
    let mut tab = 1;
    let mut engine = Engine::default();
    frame(&mut engine, |cx| {
        tabs(cx, &mut tab, &["Alpha", "Beta", "Gamma"]);
    });
    assert_eq!(tab, 1);
    assert_eq!(
        engine.node(named(&engine, "Beta")).unwrap().style.selected,
        Some(true)
    );
    // Clicking the chosen tab keeps the selection; another one changes it.
    engine.queue_click(named(&engine, "Beta"));
    frame(&mut engine, |cx| {
        tabs(cx, &mut tab, &["Alpha", "Beta", "Gamma"]);
    });
    assert_eq!(tab, 1);
    engine.queue_click(named(&engine, "Gamma"));
    frame(&mut engine, |cx| {
        tabs(cx, &mut tab, &["Alpha", "Beta", "Gamma"]);
    });
    assert_eq!(tab, 2, "clicking another tab reports the change");
    // A click settles: the frame that consumed it declared the old
    // selection (the choice lands through clicked(), evaluated after the
    // button is built), so the chosen-tab styling appears on the next
    // declaration, exactly as the settled host renders it.
    frame(&mut engine, |cx| {
        tabs(cx, &mut tab, &["Alpha", "Beta", "Gamma"]);
    });
    assert_eq!(
        engine.node(named(&engine, "Gamma")).unwrap().style.selected,
        Some(true)
    );
    assert_eq!(
        engine.node(named(&engine, "Beta")).unwrap().style.selected,
        Some(false)
    );
}

#[test]
fn toasts_expire_with_the_frame_clock_and_sticky_ones_stay() {
    let mut host = ToastHost::default();
    host.add(Toast::message("Saved"));
    assert_eq!(host.len(), 1);
    // Renewal by ID replaces rather than stacks.
    host.add(Toast::message("Saved"));
    assert_eq!(host.len(), 1);
    host.add(Toast::message("Other"));
    assert_eq!(host.len(), 2);

    let mut engine = Engine::default();
    engine.set_time(FrameTime {
        now: Duration::ZERO,
        delta: Duration::ZERO,
    });
    frame(&mut engine, |cx| {
        toast_viewport(cx, &mut host);
    });
    assert_eq!(host.len(), 2, "fresh toasts show");
    // Just under the four-second default: still showing.
    engine.set_time(FrameTime {
        now: Duration::from_millis(3900),
        delta: Duration::from_millis(3900),
    });
    frame(&mut engine, |cx| {
        toast_viewport(cx, &mut host);
    });
    assert_eq!(host.len(), 2, "the 4s lifetime has not run out yet");
    // Past it: both expire.
    engine.set_time(FrameTime {
        now: Duration::from_millis(4100),
        delta: Duration::from_millis(200),
    });
    frame(&mut engine, |cx| {
        toast_viewport(cx, &mut host);
    });
    assert_eq!(host.len(), 0, "the default lifetime expired both");
    // Sticky toasts never time out.
    host.add(Toast::message("Keep").sticky());
    engine.set_time(FrameTime {
        now: Duration::from_secs(120),
        delta: Duration::from_secs(120),
    });
    frame(&mut engine, |cx| {
        toast_viewport(cx, &mut host);
    });
    assert_eq!(host.len(), 1, "sticky stays");
    host.close("");
    assert_eq!(host.len(), 0, "close() with no id clears every toast");
}

#[test]
fn toast_snapshots_stay_transient() {
    let mut host = ToastHost::default();
    host.add(Toast::message("Deleted").with_action("Undo", || {}));
    assert_eq!(host.len(), 1);
    // A cloned host carries no toasts: toasts are transient runtime state,
    // as hover and press are, and never travel through state copies.
    let clone = host.clone();
    assert!(clone.is_empty());
    // Restoring a serialized host yields an empty one.
    let bytes = rmp_serde::to_vec(&host).unwrap();
    let restored: ToastHost = rmp_serde::from_slice(&bytes).unwrap();
    assert!(restored.is_empty());
    host.close("Deleted");
    assert!(host.is_empty());
}

#[test]
fn toast_actions_run_once_and_renew_by_id() {
    let mut host = ToastHost::default();
    // An action taken from the host runs exactly once: the entry consumes it
    // as it fires, so a second frame or a renewal cannot fire it again.
    use std::cell::Cell;
    let fired = std::rc::Rc::new(Cell::new(0));
    let fired_ref = fired.clone();
    host.add(Toast::message("Deleted").with_action("Undo", move || {
        fired_ref.set(fired_ref.get() + 1);
    }));
    // The action only fires through the viewport's action button; a plain
    // close (timeout, Escape, the x) must not run it.
    host.close("");
    assert_eq!(
        fired.get(),
        0,
        "closing without clicking the action never runs it"
    );
}

#[test]
fn drag_area_tracks_deltas_only_while_pressed_and_releases_on_up() {
    let mut dot = (0., 0.);
    let mut engine = Engine::default();
    frame(&mut engine, |cx| {
        drag_area(cx, &mut |dx, dy| {
            dot.0 += dx;
            dot.1 += dy;
        });
    });
    let surface = named(&engine, "Drag surface");
    // Press on the surface, then move: deltas accumulate per frame.
    engine.set_pressed(Some(surface));
    engine.set_pointer_position(Some((100., 50.)));
    frame(&mut engine, |cx| {
        drag_area(cx, &mut |dx, dy| {
            dot.0 += dx;
            dot.1 += dy;
        });
    });
    assert_eq!(dot, (0., 0.), "the press frame anchors without a delta");
    engine.set_pointer_position(Some((140., 50.)));
    frame(&mut engine, |cx| {
        drag_area(cx, &mut |dx, dy| {
            dot.0 += dx;
            dot.1 += dy;
        });
    });
    assert_eq!(dot, (40., 0.), "the move reports the delta");
    // Release: the anchor forgets; a later press re-anchors cleanly.
    engine.set_pressed(None);
    engine.set_pointer_position(Some((160., 70.)));
    frame(&mut engine, |cx| {
        drag_area(cx, &mut |dx, dy| {
            dot.0 += dx;
            dot.1 += dy;
        });
    });
    assert_eq!(dot, (40., 0.), "no report after release");
    engine.set_pressed(Some(surface));
    engine.set_pointer_position(Some((10., 10.)));
    frame(&mut engine, |cx| {
        drag_area(cx, &mut |dx, dy| {
            dot.0 += dx;
            dot.1 += dy;
        });
    });
    assert_eq!(dot, (40., 0.), "a fresh press re-anchors without a jump");
}

#[test]
fn toast_time_stops_while_the_pointer_rests_on_it() {
    let mut host = ToastHost::default();
    host.add(Toast::message("Held"));
    let mut engine = Engine::default();
    engine.set_time(FrameTime {
        now: Duration::ZERO,
        delta: Duration::ZERO,
    });
    frame(&mut engine, |cx| {
        toast_viewport(cx, &mut host);
    });
    // Observe the actual card group, including its noninteractive content.
    toast_frame(&mut engine, &mut host, 140);
    let card = toast_card(&engine).unwrap();
    engine.set_hovered(Some(card));
    for elapsed in [1000, 2000, 3000, 5000, 8000] {
        engine.set_time(FrameTime {
            now: Duration::from_millis(elapsed),
            delta: Duration::from_millis(1000),
        });
        frame(&mut engine, |cx| {
            toast_viewport(cx, &mut host);
        });
    }
    assert_eq!(host.len(), 1, "the held toast's time does not run");
    // Charge each interval according to its previous hover state. Entering
    // banks the preceding second; leaving skips the entire idle hover gap.
    engine.set_hovered(None);
    engine.set_time(FrameTime {
        now: Duration::from_secs(11),
        delta: Duration::from_secs(3),
    });
    frame(&mut engine, |cx| {
        toast_viewport(cx, &mut host);
    });
    assert_eq!(
        host.len(),
        1,
        "the release frame banks its gap without over-running the life"
    );
    engine.set_time(FrameTime {
        now: Duration::from_secs(14),
        delta: Duration::from_secs(3),
    });
    frame(&mut engine, |cx| {
        toast_viewport(cx, &mut host);
    });
    assert_eq!(host.len(), 0, "released, the remaining time expires it");
}

fn toast_card(engine: &Engine) -> Option<Entity> {
    fn walk(engine: &Engine, entity: Entity) -> Option<Entity> {
        let node = engine.node(entity)?;
        if node.style.max_width == Some(360.) && node.style.background == Some(Color::Panel) {
            return Some(entity);
        }
        node.children.iter().find_map(|child| walk(engine, *child))
    }
    walk(engine, engine.root())
}
fn toast_frame(engine: &mut Engine, host: &mut ToastHost, millis: u64) {
    engine.set_time(FrameTime {
        now: Duration::from_millis(millis),
        delta: Duration::ZERO,
    });
    frame(engine, |cx| {
        toast_viewport(cx, host);
    });
}

#[test]
fn toast_presence_retains_identity_and_closes_from_its_current_position() {
    let mut host = ToastHost::default();
    host.add(Toast::message("Animated").sticky());
    let mut engine = Engine::default();
    toast_frame(&mut engine, &mut host, 0);
    let card = toast_card(&engine).unwrap();
    assert_eq!(engine.node(card).unwrap().style.opacity, 0.);
    assert!(engine.changes().contains(plico::Changes::ANIMATE));
    toast_frame(&mut engine, &mut host, 70);
    let halfway = engine.node(card).unwrap().style.opacity;
    assert!(halfway > 0. && halfway < 1.);
    host.close("Animated");
    assert!(host.is_empty(), "dismissal is immediate for logical state");
    toast_frame(&mut engine, &mut host, 70);
    assert_eq!(toast_card(&engine), Some(card));
    assert_eq!(
        engine.node(card).unwrap().style.opacity,
        halfway,
        "exit must not jump back to full opacity"
    );
    assert!(engine.node(card).unwrap().style.disabled);
    toast_frame(&mut engine, &mut host, 105);
    assert!(engine.node(card).unwrap().style.opacity < halfway);
    toast_frame(&mut engine, &mut host, 210);
    assert!(toast_card(&engine).is_none());
    assert!(
        !engine.changes().contains(plico::Changes::ANIMATE),
        "finished presence must stop requesting frames"
    );
}

#[test]
fn renewing_a_retiring_toast_reverses_without_remounting() {
    let mut host = ToastHost::default();
    host.add(Toast::message("Retry").sticky());
    let mut engine = Engine::default();
    toast_frame(&mut engine, &mut host, 0);
    toast_frame(&mut engine, &mut host, 140);
    let card = toast_card(&engine).unwrap();
    host.close("Retry");
    toast_frame(&mut engine, &mut host, 140);
    toast_frame(&mut engine, &mut host, 210);
    let before = engine.node(card).unwrap().style.opacity;
    assert!(before > 0. && before < 1.);
    host.add(Toast::message("Retry").sticky());
    toast_frame(&mut engine, &mut host, 210);
    assert_eq!(toast_card(&engine), Some(card));
    assert_eq!(engine.node(card).unwrap().style.opacity, before);
    assert!(!engine.node(card).unwrap().style.disabled);
    toast_frame(&mut engine, &mut host, 350);
    assert_eq!(engine.node(card).unwrap().style.opacity, 1.);
    assert_eq!(host.len(), 1);
    assert!(
        !engine.changes().contains(plico::Changes::ANIMATE),
        "a settled sticky toast should idle"
    );
}

#[test]
fn new_toasts_do_not_inherit_idle_time_and_timeout_animates_out() {
    let mut engine = Engine::default();
    let mut host = ToastHost::default();
    toast_frame(&mut engine, &mut host, 0);
    host.add(Toast::message("New"));
    toast_frame(&mut engine, &mut host, 60_000);
    assert_eq!(host.len(), 1);
    toast_frame(&mut engine, &mut host, 63_999);
    assert_eq!(host.len(), 1);
    toast_frame(&mut engine, &mut host, 64_000);
    assert!(host.is_empty());
    assert!(
        toast_card(&engine).is_some(),
        "expired content remains for its exit animation"
    );
    toast_frame(&mut engine, &mut host, 64_140);
    assert!(toast_card(&engine).is_none());
}

#[test]
fn retiring_action_cannot_fire_again_and_zero_motion_removes_immediately() {
    use std::{cell::Cell, rc::Rc};
    let fired = Rc::new(Cell::new(0));
    let counter = fired.clone();
    let mut host = ToastHost::default();
    host.add(
        Toast::message("Action")
            .sticky()
            .with_action("Undo", move || counter.set(counter.get() + 1)),
    );
    let mut engine = Engine::default();
    toast_frame(&mut engine, &mut host, 0);
    toast_frame(&mut engine, &mut host, 140);
    let action = named(&engine, "Undo");
    engine.queue_click(action);
    toast_frame(&mut engine, &mut host, 140);
    assert_eq!(fired.get(), 1);
    engine.queue_click(action);
    toast_frame(&mut engine, &mut host, 141);
    assert_eq!(fired.get(), 1);
    assert!(engine.node(action).unwrap().style.disabled);
    let mut theme = Theme::default();
    theme.metrics.interaction_ms = 0;
    engine.set_theme(theme);
    toast_frame(&mut engine, &mut host, 300);
    host.add(Toast::message("Instant").sticky());
    toast_frame(&mut engine, &mut host, 301);
    assert_eq!(
        engine
            .node(toast_card(&engine).unwrap())
            .unwrap()
            .style
            .opacity,
        1.
    );
    host.close("");
    toast_frame(&mut engine, &mut host, 301);
    assert!(toast_card(&engine).is_none());
}

#[test]
fn dismissing_after_idle_starts_exit_on_the_next_frame() {
    let mut engine = Engine::default();
    let mut host = ToastHost::default();
    host.add(Toast::message("Idle").sticky());
    toast_frame(&mut engine, &mut host, 0);
    toast_frame(&mut engine, &mut host, 140);
    host.close("Idle");
    toast_frame(&mut engine, &mut host, 60_000);
    let card = toast_card(&engine).unwrap();
    assert_eq!(engine.node(card).unwrap().style.opacity, 1.);
    toast_frame(&mut engine, &mut host, 60_070);
    assert!(engine.node(card).unwrap().style.opacity < 1.);
    toast_frame(&mut engine, &mut host, 60_140);
    assert!(toast_card(&engine).is_none());
}

#[test]
fn loop_progress_samples_the_injected_clock_and_keeps_site_identity() {
    let mut engine = Engine::default();
    let mut pulse_a = 0.;
    let mut pulse_b = 0.;
    let mut spin = 0.;
    engine.set_time(FrameTime {
        now: Duration::ZERO,
        delta: Duration::ZERO,
    });
    frame(&mut engine, |cx| {
        pulse_a = cx.loop_progress("pulse", Duration::from_millis(1000), Easing::Linear);
        pulse_b = cx.loop_progress("pulse", Duration::from_millis(500), Easing::Linear);
        spin = cx.loop_progress("spin", Duration::from_millis(900), Easing::Linear);
    });
    assert_eq!((pulse_a, pulse_b, spin), (0., 0., 0.));
    // Halfway through the period: 0.5, and the shorter loop wrapped.
    engine.set_time(FrameTime {
        now: Duration::from_millis(500),
        delta: Duration::from_millis(500),
    });
    frame(&mut engine, |cx| {
        pulse_a = cx.loop_progress("pulse", Duration::from_millis(1000), Easing::Linear);
        pulse_b = cx.loop_progress("pulse", Duration::from_millis(500), Easing::Linear);
        spin = cx.loop_progress("spin", Duration::from_millis(900), Easing::Linear);
    });
    assert!((pulse_a - 0.5).abs() < 1e-6, "{pulse_a}");
    assert_eq!(pulse_b, 0., "the 500ms loop wrapped at 500ms");
    assert!((spin - 5. / 9.).abs() < 1e-6, "{spin}");
    // Easing shapes the same phase: EaseOut at 0.5 is 1 - 0.5^3.
    engine.set_time(FrameTime {
        now: Duration::from_millis(1500),
        delta: Duration::from_millis(1000),
    });
    frame(&mut engine, |cx| {
        pulse_a = cx.loop_progress("pulse", Duration::from_millis(1000), Easing::EaseOut);
    });
    assert!((pulse_a - 0.875).abs() < 1e-6, "{pulse_a}");
}

fn keyed_loop(cx: &mut UiContext<'_>, key: &'static str, period_ms: u64) -> f32 {
    cx.loop_progress(key, Duration::from_millis(period_ms), Easing::Linear)
}

#[test]
fn loop_keys_separate_channels_at_one_call_site() {
    let mut engine = Engine::default();
    let mut slow = 0.;
    let mut fast = 0.;
    frame(&mut engine, |cx| {
        slow = keyed_loop(cx, "slow", 1000);
        fast = keyed_loop(cx, "fast", 500);
    });
    engine.set_time(FrameTime {
        now: Duration::from_millis(500),
        delta: Duration::from_millis(500),
    });
    frame(&mut engine, |cx| {
        slow = keyed_loop(cx, "slow", 1000);
        fast = keyed_loop(cx, "fast", 500);
    });
    assert!((slow - 0.5).abs() < 1e-6, "{slow}");
    assert_eq!(fast, 0.);
}

#[test]
fn loop_progress_starts_fresh_when_its_site_returns() {
    let mut engine = Engine::default();
    let mut pulse = 0.;
    engine.set_time(FrameTime {
        now: Duration::ZERO,
        delta: Duration::ZERO,
    });
    frame(&mut engine, |cx| {
        pulse = cx.loop_progress("pulse", Duration::from_millis(1000), Easing::Linear);
    });
    engine.set_time(FrameTime {
        now: Duration::from_millis(300),
        delta: Duration::from_millis(300),
    });
    frame(&mut engine, |cx| {
        pulse = cx.loop_progress("pulse", Duration::from_millis(1000), Easing::Linear);
    });
    assert!((pulse - 0.3).abs() < 1e-6);
    // The site disappears: nothing samples, no state is left that could make
    // the next appearance continue an old phase.
    engine.set_time(FrameTime {
        now: Duration::from_secs(10),
        delta: Duration::from_secs(10),
    });
    frame(&mut engine, |_| {});
    // It returns late in the clock: the loop starts fresh from that frame.
    let mut resumed = 0.;
    frame(&mut engine, |cx| {
        resumed = cx.loop_progress("pulse", Duration::from_millis(1000), Easing::Linear);
    });
    assert_eq!(resumed, 0., "a returning site starts its loop anew");
}

#[test]
fn keyed_value_animation_rebuilds_layout_and_retargets_continuously() {
    let mut engine = Engine::default();
    let mut target = 0.;
    let mut value = -1.;
    let declare = |cx: &mut UiContext<'_>, target: f32, value: &mut f32| {
        *value = cx.animate_with(
            "sidebar-width",
            target,
            Duration::from_millis(100),
            Easing::Linear,
        );
    };

    engine.set_time(FrameTime {
        now: Duration::ZERO,
        delta: Duration::ZERO,
    });
    frame(&mut engine, |cx| declare(cx, target, &mut value));
    assert_eq!(value, 0., "the initial declaration must not animate in");
    assert_eq!(engine.wake_deadline(), None);

    target = 100.;
    frame(&mut engine, |cx| declare(cx, target, &mut value));
    assert_eq!(value, 0.);
    assert!(engine.changes().contains(plico::Changes::ANIMATE));
    assert_eq!(engine.wake_deadline(), None);

    engine.set_time(FrameTime {
        now: Duration::from_millis(50),
        delta: Duration::from_millis(50),
    });
    frame(&mut engine, |cx| declare(cx, target, &mut value));
    assert!((value - 50.).abs() < 1e-6, "{value}");

    // Reverse while moving: the new tween begins at the sampled value rather
    // than jumping to either the old origin or target.
    target = 0.;
    frame(&mut engine, |cx| declare(cx, target, &mut value));
    assert!((value - 50.).abs() < 1e-6, "{value}");
    engine.set_time(FrameTime {
        now: Duration::from_millis(100),
        delta: Duration::from_millis(50),
    });
    frame(&mut engine, |cx| declare(cx, target, &mut value));
    assert!((value - 25.).abs() < 1e-6, "{value}");
}

#[test]
fn keyed_value_animation_honors_reduced_motion() {
    let mut engine = Engine::default();
    let mut value = 0.;
    frame(&mut engine, |cx| {
        value = cx.animate("panel-width", 64., Duration::from_millis(240));
    });
    engine.set_display_preferences(plico::DisplayPreferences {
        reduce_motion: true,
        ..Default::default()
    });
    frame(&mut engine, |cx| {
        value = cx.animate("panel-width", 224., Duration::from_millis(240));
    });
    assert_eq!(value, 224.);
    assert_eq!(engine.wake_deadline(), None);
}

fn animated_width(cx: &mut UiContext<'_>, target: f32) -> f32 {
    cx.animate_with("width", target, Duration::from_millis(100), Easing::Linear)
}

#[test]
fn keyed_value_animation_starts_fresh_after_unmount() {
    let mut engine = Engine::default();
    let mut value = 0.;
    frame(&mut engine, |cx| value = animated_width(cx, 64.));
    frame(&mut engine, |_| {});
    engine.set_time(FrameTime {
        now: Duration::from_secs(1),
        delta: Duration::from_secs(1),
    });
    frame(&mut engine, |cx| value = animated_width(cx, 224.));
    assert_eq!(
        value, 224.,
        "a remounted channel starts at its first target"
    );
    assert_eq!(engine.wake_deadline(), None);
}

fn animated_channel(cx: &mut UiContext<'_>, target: f32, animation: Animation) -> f32 {
    cx.animate_to("channel", target, animation)
}

#[test]
fn spring_retarget_keeps_tween_velocity_and_settles_exactly() {
    let mut engine = Engine::default();
    let mut target = 0.;
    let mut animation = Animation::tween(Duration::from_millis(100), Easing::Linear);
    let mut value = 0.;
    frame(&mut engine, |cx| {
        value = animated_channel(cx, target, animation)
    });
    target = 100.;
    frame(&mut engine, |cx| {
        value = animated_channel(cx, target, animation)
    });
    engine.set_time(FrameTime {
        now: Duration::from_millis(50),
        delta: Duration::from_millis(50),
    });
    frame(&mut engine, |cx| {
        value = animated_channel(cx, target, animation)
    });
    assert!((value - 50.).abs() < 1e-5);

    // A spring takes over at the exact visible value. The tween's 1000 units/s
    // velocity carries through, so the first millisecond moves materially.
    target = 200.;
    animation = Animation::SMOOTH;
    frame(&mut engine, |cx| {
        value = animated_channel(cx, target, animation)
    });
    assert!((value - 50.).abs() < 1e-5);
    engine.set_time(FrameTime {
        now: Duration::from_millis(51),
        delta: Duration::from_millis(1),
    });
    frame(&mut engine, |cx| {
        value = animated_channel(cx, target, animation)
    });
    assert!(value > 50.5, "tween momentum was lost: {value}");

    engine.set_time(FrameTime {
        now: Duration::from_secs(3),
        delta: Duration::from_millis(2949),
    });
    frame(&mut engine, |cx| {
        value = animated_channel(cx, target, animation)
    });
    assert_eq!(value, 200.);
    assert!(!engine.changes().contains(plico::Changes::ANIMATE));
}

#[test]
fn delayed_animation_waits_then_uses_its_full_curve() {
    let mut engine = Engine::default();
    let mut target = 0.;
    let animation = Animation {
        duration: Duration::from_millis(100),
        delay: Duration::from_millis(50),
        ..Animation::default()
    };
    let mut value = 0.;
    frame(&mut engine, |cx| {
        value = animated_channel(cx, target, animation)
    });
    target = 100.;
    frame(&mut engine, |cx| {
        value = animated_channel(cx, target, animation)
    });
    for millis in [25, 50] {
        engine.set_time(FrameTime {
            now: Duration::from_millis(millis),
            delta: Duration::from_millis(25),
        });
        frame(&mut engine, |cx| {
            value = animated_channel(cx, target, animation)
        });
        assert_eq!(value, 0.);
    }
    engine.set_time(FrameTime {
        now: Duration::from_millis(100),
        delta: Duration::from_millis(50),
    });
    frame(&mut engine, |cx| {
        value = animated_channel(cx, target, animation)
    });
    assert!((value - 87.5).abs() < 1e-5, "{value}");
}

#[test]
fn reduced_motion_keeps_non_spatial_channels_only() {
    let mut engine = Engine::default();
    let mut target = 0.;
    let mut value = 0.;
    let mut animation = Animation::tween(Duration::from_millis(100), Easing::Linear);
    frame(&mut engine, |cx| {
        value = animated_channel(cx, target, animation)
    });
    engine.set_display_preferences(plico::DisplayPreferences {
        reduce_motion: true,
        ..Default::default()
    });
    target = 1.;
    frame(&mut engine, |cx| {
        value = animated_channel(cx, target, animation)
    });
    assert_eq!(value, 1.);
    assert!(!engine.changes().contains(plico::Changes::ANIMATE));

    let mut other = Engine::default();
    target = 0.;
    animation.non_motion = true;
    frame(&mut other, |cx| {
        value = animated_channel(cx, target, animation)
    });
    other.set_display_preferences(plico::DisplayPreferences {
        reduce_motion: true,
        ..Default::default()
    });
    target = 1.;
    frame(&mut other, |cx| {
        value = animated_channel(cx, target, animation)
    });
    assert_eq!(value, 0.);
    assert!(other.changes().contains(plico::Changes::ANIMATE));
}

#[test]
fn jump_and_spring_share_an_element_key_across_call_sites() {
    let mut engine = Engine::default();
    let mut value = 0.;
    frame(&mut engine, |cx| {
        assert!(cx.settled("drag-x"));
        assert_eq!(cx.velocity("drag-x"), 0.);
        value = cx.jump("drag-x", 0.);
    });
    engine.set_time(FrameTime {
        now: Duration::from_millis(10),
        delta: Duration::from_millis(10),
    });
    frame(&mut engine, |cx| {
        value = cx.jump("drag-x", 10.);
        assert!((cx.velocity("drag-x") - 1000.).abs() < 1e-4);
    });
    frame(&mut engine, |cx| {
        value = cx.spring("drag-x", 100., SpringOptions::default());
    });
    assert_eq!(value, 10., "spring must take over without a position jump");
    engine.set_time(FrameTime {
        now: Duration::from_millis(11),
        delta: Duration::from_millis(1),
    });
    frame(&mut engine, |cx| {
        value = cx.spring("drag-x", 100., SpringOptions::default());
    });
    assert!(
        value > 10.5,
        "drag velocity was not handed to spring: {value}"
    );
    assert!(engine.wake_deadline().is_none());
}

#[test]
fn querying_an_unknown_motion_does_not_change_its_first_target() {
    let mut engine = Engine::default();
    let mut value = 0.;
    frame(&mut engine, |cx| {
        assert!(cx.settled("unknown"));
        value = cx.spring("unknown", 240., SpringOptions::default());
    });
    assert_eq!(value, 240.);
    assert!(!engine.changes().contains(plico::Changes::ANIMATE));
}

#[test]
fn hidden_toasts_expire_and_generated_ids_allow_individual_dismissal() {
    use std::{cell::Cell, rc::Rc};
    let mut host = ToastHost::default();
    let mut engine = Engine::default();
    let closed = Rc::new(Cell::new(0));
    let counter = closed.clone();
    let mut hidden = Toast::message("Transient").with_close(move || counter.set(counter.get() + 1));
    hidden.timeout_ms = 50;
    host.add(hidden);
    let ids: Vec<_> = (0..3)
        .map(|_| host.add_with_id(Toast::message("").sticky()))
        .collect();
    assert_ne!(ids[0], ids[1]);
    assert!(!ids[0].is_empty());
    toast_frame(&mut engine, &mut host, 0);
    toast_frame(&mut engine, &mut host, 60);
    assert_eq!(closed.get(), 1);
    assert_eq!(host.len(), 3);
    host.close(&ids[1]);
    assert_eq!(host.len(), 2);
    host.close("");
    assert_eq!(closed.get(), 1);
}
