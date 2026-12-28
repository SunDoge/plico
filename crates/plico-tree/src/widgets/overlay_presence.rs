//! Shared paint-clock presence for retained overlays.

use std::{cell::Cell, time::Duration};

use plico::{Animation, Easing, Motion, ValueChannel};

use crate::{DirtyFlags, NodeId, PaintCx, Ui};

/// Paint a panel in its final coordinates. Only moving frames need a
/// temporary scene. Keep glyph density stable across the uniform scale.
pub(super) fn paint_transformed(
    cx: &mut PaintCx<'_>,
    scene: &mut crate::Scene,
    progress: f32,
    fade_bounds: Option<kurbo::Rect>,
    origin: kurbo::Point,
    slide: kurbo::Vec2,
    paint: impl FnOnce(&mut PaintCx<'_>, &mut crate::Scene),
) {
    scene.fade(progress, fade_bounds, |scene| {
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
    });
}

pub(super) struct Presence {
    pub(super) open: bool,
    pub(super) dismissed: bool,
    channel: ValueChannel,
    tween: Option<(Duration, Easing)>,
    sampled_until: Cell<Duration>,
    motion: Motion,
    exit_at: Option<Duration>,
}

impl Presence {
    pub(super) fn new(
        now: Duration,
        open: bool,
        motion: Motion,
        tween: Option<(Duration, Easing)>,
    ) -> Self {
        let mut state = Self {
            open,
            dismissed: false,
            tween,
            channel: ValueChannel::new(0.),
            sampled_until: Cell::new(now),
            motion,
            exit_at: None,
        };
        if open {
            state.retarget(now);
        }
        state
    }

    pub(super) fn present(&self) -> bool {
        self.open || self.exit_at.is_some()
    }

    /// Closed overlays keep their content until the exit finishes. An effect
    /// can own the exit duration, but only on an actual open-to-closed edge.
    pub(super) fn update(
        &mut self,
        now: Duration,
        open: bool,
        motion: Motion,
        tween: Option<(Duration, Easing)>,
        effect_exit: Option<Duration>,
    ) -> (DirtyFlags, OverlayStatus) {
        let was_present = self.present();
        let opened = open && !self.open;
        let closed = !open && self.open;
        let changed = open != self.open || motion != self.motion || tween != self.tween;
        if changed {
            self.open = open;
            self.motion = motion;
            self.tween = tween;
            self.retarget(now);
            self.exit_at = if open || !was_present {
                None
            } else if closed && let Some(duration) = effect_exit {
                Some(now.saturating_add(duration))
            } else {
                (motion != Motion::None).then(|| now.saturating_add(self.timing().0))
            };
        }
        self.exit_at = self.exit_at.filter(|end| now < *end);
        let status = OverlayStatus {
            opened,
            closed,
            presence_changed: was_present != self.present(),
            dismissed: std::mem::take(&mut self.dismissed),
            exit_at: self.exit_at,
        };
        (DirtyFlags::PAINT_ACCESS.only_if(changed), status)
    }

    fn retarget(&mut self, now: Duration) {
        // An input can arrive before the projected frame time. Reverse
        // from the last displayed value without shifting the exit deadline.
        self.channel.sample(
            now.max(self.sampled_until.get()),
            f32::from(self.open),
            self.settings(),
            self.motion == Motion::None,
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

    pub(super) fn sample(&self, cx: &mut PaintCx<'_>) -> f32 {
        let mut channel = self.channel;
        let at = cx.presentation_time().max(self.sampled_until.get());
        self.sampled_until.set(at);
        let (opacity, moving) = channel.sample(
            at,
            f32::from(self.open),
            self.settings(),
            cx.display_preferences().reduce_motion,
        );
        if moving {
            cx.repaint_next_frame();
        }
        opacity
    }
}

#[derive(plico::Defaults)]
#[required(opened, presence_changed)]
pub struct OverlayStatus {
    pub(super) opened: bool,
    pub(super) closed: bool,
    pub(super) presence_changed: bool,
    pub(super) dismissed: bool,
    pub(super) exit_at: Option<Duration>,
}

impl OverlayStatus {
    pub(super) fn mounted(present: bool, interactive: bool) -> Self {
        Self::with_defaults(interactive, present)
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
