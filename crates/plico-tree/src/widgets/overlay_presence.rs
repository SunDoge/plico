//! Shared paint-clock presence for retained overlays.

use std::{cell::Cell, time::Duration};

use plico::{Animation, Easing, Motion, ValueChannel};

use crate::{NodeId, PaintCx, Ui};

/// Paint a panel in its final coordinates. Only moving frames need a
/// temporary scene. Keep glyph density stable across the uniform scale.
pub(super) fn paint_transformed(
    cx: &mut PaintCx<'_>,
    scene: &mut crate::Scene,
    progress: f32,
    origin: kurbo::Point,
    slide: kurbo::Vec2,
    paint: impl FnOnce(&mut PaintCx<'_>, &mut crate::Scene),
) {
    let start = cx.theme().metrics.overlay_start_scale;
    let zoom = start > 0. && start < 1.;
    if progress >= 1. || (!zoom && slide == kurbo::Vec2::ZERO) {
        paint(cx, scene);
        return;
    }
    let remaining = f64::from(1. - progress);
    let scale = if zoom {
        1. - f64::from(1. - start) * remaining
    } else {
        1.
    };
    let mut content = crate::Scene::new();
    paint(cx, &mut content);
    let transform =
        kurbo::Affine::translate(slide * remaining) * kurbo::Affine::scale_about(scale, origin);
    scene.append_scale_animation(content, transform, cx.device_scale());
}

pub(super) struct Presence {
    channel: ValueChannel,
    pub(super) tween: Option<(Duration, Easing)>,
    sampled_until: Cell<Duration>,
    pub(super) motion: Motion,
    pub(super) exit_at: Option<Duration>,
}

impl Presence {
    pub(super) fn new(now: Duration, open: bool, motion: Motion) -> Self {
        Self::with_tween(now, open, motion, None)
    }

    pub(super) fn with_tween(
        now: Duration,
        open: bool,
        motion: Motion,
        tween: Option<(Duration, Easing)>,
    ) -> Self {
        let mut presence = Self {
            tween,
            channel: ValueChannel::new(0., now),
            sampled_until: Cell::new(now),
            motion,
            exit_at: None,
        };
        if open {
            presence.set_open(now, true, motion);
        }
        presence
    }

    pub(super) fn set_open(&mut self, now: Duration, open: bool, motion: Motion) {
        self.motion = motion;
        self.exit_at =
            (!open && motion != Motion::None).then(|| now.saturating_add(self.timing().0));
        // An input can arrive before the projected frame time. Reverse
        // from the last displayed value without shifting the exit deadline.
        self.channel.sample(
            now.max(self.sampled_until.get()),
            f32::from(open),
            self.settings(),
            motion == Motion::None,
        );
    }

    fn timing(&self) -> (Duration, Easing) {
        self.tween.unwrap_or((
            Duration::from_millis(u64::from(self.motion.duration_ms())),
            Easing::EaseOut,
        ))
    }

    fn settings(&self) -> Animation {
        let (duration, easing) = self.timing();
        Animation::tween(duration, easing)
    }

    pub(super) fn sample(&self, cx: &mut PaintCx<'_>, open: bool) -> f32 {
        let mut channel = self.channel;
        let at = cx.presentation_time().max(self.sampled_until.get());
        self.sampled_until.set(at);
        let (opacity, moving) = channel.sample(
            at,
            f32::from(open),
            self.settings(),
            cx.display_preferences().reduce_motion,
        );
        if moving {
            cx.repaint_next_frame();
        }
        opacity
    }
}

pub struct OverlayStatus {
    pub(super) opened: bool,
    pub(super) closed: bool,
    pub(super) presence_changed: bool,
    pub(super) dismissed: bool,
    pub(super) exit_at: Option<Duration>,
}

impl OverlayStatus {
    pub(super) fn mounted(present: bool, interactive: bool) -> Self {
        Self {
            opened: interactive,
            closed: false,
            presence_changed: present,
            dismissed: false,
            exit_at: None,
        }
    }

    pub(super) fn finish_closed(&self, ui: &mut Ui<'_>, node: NodeId) {
        if let Some(deadline) = self.exit_at {
            ui.request_rebuild_at(deadline);
        } else {
            ui.tree.paint_deadlines.remove(&node);
            if !ui.tree.pod(node).children.is_empty() {
                ui.with_parent(node, |_| {});
            }
        }
    }
}
