//! Flicker-free view transitions: retained cross-fade switching and clipped
//! sliding panes that keep sibling identities stable and hide exiting layers
//! from pointer and accessibility trees.
use crate::{ContentTransition, Easing, Position, prelude::*};
use std::{cell::RefCell, time::Duration};

/// Timing and entrance curve for [`animated_switch_with`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SwitchTransition {
    /// Duration of the cross-fade between outgoing and incoming content.
    pub duration: Duration,
    /// Subtle vertical entrance travel in logical pixels (`0.` for pure fade).
    pub lift_px: f32,
    /// Starting opacity of the incoming view on frame 0 (`0.0..=1.0`).
    pub initial_opacity: f32,
}

impl Default for SwitchTransition {
    fn default() -> Self {
        Self {
            duration: Duration::from_millis(180),
            lift_px: 5.,
            initial_opacity: 0.2,
        }
    }
}

/// Edge from which a [`sliding_pane`] slides into its clipped viewport.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SlideEdge {
    #[default]
    Left,
    Right,
}

/// Cross-fade between discrete views identified by `active`, retaining the
/// outgoing view underneath as a disabled, semantically hidden layer so the
/// background never flashes through during page switches.
///
/// The closure receives `(cx, view, is_exiting)`. Respects `reduce_motion`.
#[component]
pub fn animated_switch<T: Copy + Eq + 'static>(
    cx: &mut UiContext,
    active: T,
    build: impl FnMut(&mut UiContext, T, bool),
) {
    animated_switch_with(cx, active, SwitchTransition::default(), true, build);
}

/// [`animated_switch`] with explicit transition parameters and a `retain_outgoing`
/// guard (pass `false` when the outgoing view's backing data has been cleared or
/// must be hidden immediately, such as on a security lock).
#[component]
#[rustfmt::skip]
pub fn animated_switch_with<T: Copy + Eq + 'static>(
    cx: &mut UiContext,
    active: T,
    options: SwitchTransition,
    retain_outgoing: bool,
    mut build: impl FnMut(&mut UiContext, T, bool),
) {
    let state = cx.state(|| RefCell::new(ContentTransition::<T>::default()));
    let frame = {
        let binding = state.read();
        let mut motion = binding.borrow_mut();
        motion.sample(cx, active, options.duration)
    };
    let crossfading = retain_outgoing && frame.from != frame.to && frame.progress < 1.;
    let initial = options.initial_opacity.clamp(0., 1.);
    column(cx).key("animated-switch-stage").position(Position::Relative).width(0.).grow(1.).min_width(0.)
        .height_percent(100.).clip(true) + |cx|
    {
        if crossfading {
            let eased = Easing::EaseOut.sample(frame.progress) as f32;
            column(cx).key("animated-switch-outgoing").absolute(0., 0.).width_percent(100.).height_percent(100.)
                .opacity(1. - eased).disabled(true).semantic_hidden(true) + |cx|
            {
                build(cx, frame.from, true);
            };
            column(cx).key("animated-switch-incoming").width_percent(100.).height_percent(100.)
                .opacity(initial + (1. - initial) * eased).translate(0., (1. - eased) * options.lift_px) + |cx|
            {
                build(cx, frame.to, false);
            };
        } else {
            column(cx).key("animated-switch-active").width_percent(100.).height_percent(100.) + |cx| {
                build(cx, active, false);
            };
        }
    };
}

/// Animate a horizontal side or list pane smoothly in and out by translating a
/// fixed-width inner container through a clipped outer viewport.
///
/// Keeps a stable key on the outer container so sibling identities never shift
/// when the pane finishes closing, and marks exiting panes disabled and
/// semantically hidden immediately on frame 0.
#[component]
pub fn sliding_pane(
    cx: &mut UiContext,
    id: &'static str,
    open: bool,
    width: f32,
    gap: f32,
    build: impl FnOnce(&mut UiContext),
) {
    sliding_pane_with(
        cx,
        id,
        open,
        width,
        gap,
        Duration::from_millis(220),
        SlideEdge::Left,
        build,
    );
}

/// [`sliding_pane`] with explicit duration and slide edge.
#[component]
#[rustfmt::skip]
#[allow(clippy::too_many_arguments)]
pub fn sliding_pane_with(
    cx: &mut UiContext,
    id: &'static str,
    open: bool,
    width: f32,
    gap: f32,
    duration: Duration,
    edge: SlideEdge,
    build: impl FnOnce(&mut UiContext),
) {
    let target = if open { 1. } else { 0. };
    let visibility = cx.animate(id, target, duration);
    if visibility <= f32::EPSILON {
        return;
    }
    let full_extent = (width + gap).max(0.);
    let extent = full_extent * visibility;
    let offset_x = match edge {
        SlideEdge::Left => extent - full_extent,
        SlideEdge::Right => 0.,
    };
    column(cx).key(id).position(Position::Relative).width(extent).height_percent(100.).shrink(0.).clip(true)
        .disabled(!open).semantic_hidden(!open) + |cx|
    {
        let mut inner = row(cx).position(Position::Relative).width(full_extent).height_percent(100.).shrink(0.)
            .translate(offset_x, 0.);
        inner = match edge {
            SlideEdge::Left => inner.padding_right(gap),
            SlideEdge::Right => inner.padding_left(gap),
        };
        inner + |cx| {
            build(cx);
        };
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Engine, FrameTime};

    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Tab {
        Alpha,
        Beta,
    }

    #[test]
    fn animated_switch_retains_exiting_layer_and_hides_it_semantically() {
        let mut engine = Engine::default();
        let mut tab = Tab::Alpha;
        let run = |engine: &mut Engine, active: Tab, millis: u64| {
            engine.set_time(FrameTime {
                now: Duration::from_millis(millis),
                ..FrameTime::default()
            });
            engine
                .frame_declarations(|cx| {
                    animated_switch(cx, active, |cx, page, _exiting| match page {
                        Tab::Alpha => {
                            text(cx, "Alpha view");
                        }
                        Tab::Beta => {
                            text(cx, "Beta view");
                        }
                    });
                })
                .unwrap();
        };

        run(&mut engine, tab, 0);
        tab = Tab::Beta;
        run(&mut engine, tab, 16);
        run(&mut engine, tab, 76);

        let texts: Vec<&str> = engine
            .nodes
            .iter()
            .filter_map(|(_, node)| (!node.text.is_empty()).then_some(node.text.as_str()))
            .collect();
        assert!(
            texts.contains(&"Alpha view"),
            "outgoing view should remain mounted during cross-fade"
        );
        assert!(
            texts.contains(&"Beta view"),
            "incoming view should be mounted during cross-fade"
        );

        // After the transition completes, the outgoing view is cleanly unmounted.
        run(&mut engine, tab, 260);
        let settled: Vec<&str> = engine
            .nodes
            .iter()
            .filter_map(|(_, node)| (!node.text.is_empty()).then_some(node.text.as_str()))
            .collect();
        assert!(!settled.contains(&"Alpha view"));
        assert!(settled.contains(&"Beta view"));
    }

    #[test]
    fn sliding_pane_animates_exit_and_unmounts_when_settled() {
        let mut engine = Engine::default();
        let run = |engine: &mut Engine, open: bool, millis: u64| {
            engine.set_time(FrameTime {
                now: Duration::from_millis(millis),
                ..FrameTime::default()
            });
            engine
                .frame_declarations(|cx| {
                    row(cx).width(800.).height(600.).children(|cx| {
                        sliding_pane(cx, "test.sidebar", open, 240., 8., |cx| {
                            text(cx, "Sidebar content");
                        });
                        column(cx).key("main").width(0.).grow(1.).children(|cx| {
                            text(cx, "Main content");
                        });
                    });
                })
                .unwrap();
        };

        run(&mut engine, true, 0);
        run(&mut engine, false, 16);
        run(&mut engine, false, 80);
        let mid: Vec<&str> = engine
            .nodes
            .iter()
            .filter_map(|(_, node)| (!node.text.is_empty()).then_some(node.text.as_str()))
            .collect();
        assert!(
            mid.contains(&"Sidebar content"),
            "pane should stay mounted during exit slide"
        );
        assert!(mid.contains(&"Main content"));

        run(&mut engine, false, 300);
        let end: Vec<&str> = engine
            .nodes
            .iter()
            .filter_map(|(_, node)| (!node.text.is_empty()).then_some(node.text.as_str()))
            .collect();
        assert!(
            !end.contains(&"Sidebar content"),
            "pane should unmount after exit completes"
        );
        assert!(end.contains(&"Main content"));
    }
}
