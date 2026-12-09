use std::{cell::Cell, time::Duration};

use plico::Easing;
use plico_motion::Animated;

use crate::{
    Color, PaintCx,
    style::{BoxStyle, resolve_color},
};

#[derive(Default)]
pub(super) struct FaceMotion {
    face: Cell<Option<Flight>>,
    focus: Cell<Option<Animated>>,
}

#[derive(Clone, Copy)]
struct Flight {
    from: peniko::Color,
    to: peniko::Color,
    progress: Animated,
    interaction: (bool, bool),
}

impl Flight {
    fn color(self, now: Duration) -> peniko::Color {
        self.from
            .premultiply()
            .lerp_rect(self.to.premultiply(), self.progress.value(now) as f32)
            .un_premultiply()
    }
}

impl FaceMotion {
    pub(super) fn focus_opacity(&self, cx: &mut PaintCx<'_>, visible: bool, disabled: bool) -> f32 {
        let mut opacity = self.focus.get().unwrap_or_else(|| Animated::new(0.));
        let target = if visible { 1. } else { 0. };
        let now = cx.now();
        if disabled || !cx.tree.window_focused || cx.display_preferences().reduce_motion {
            opacity.snap(target);
        } else {
            let duration = Duration::from_millis(u64::from(cx.theme().metrics.interaction_ms));
            opacity.retarget(now, target, duration, Easing::EaseOut);
        }
        if opacity.active(now) {
            cx.repaint_next_frame();
        }
        self.focus.set(Some(opacity));
        opacity.value(now) as f32
    }

    pub(super) fn apply(&self, cx: &mut PaintCx<'_>, style: &mut BoxStyle) {
        let target = cx.box_background(style);
        let to = target.map_or(peniko::Color::TRANSPARENT, |color| {
            resolve_color(cx.theme(), color)
        });
        let now = cx.now();
        let duration = Duration::from_millis(u64::from(cx.theme().metrics.interaction_ms));
        let interaction = (cx.hovered(), cx.pressed());
        let mut flight = self.face.get().unwrap_or(Flight {
            from: to,
            to,
            progress: Animated::new(1.),
            interaction,
        });
        if style.disabled
            || cx.display_preferences().reduce_motion
            || (to != flight.to && interaction == flight.interaction)
        {
            flight.to = to;
            flight.progress.snap(1.);
        } else if to != flight.to {
            flight.from = flight.color(now);
            flight.to = to;
            flight.progress.snap(0.);
            flight.progress.retarget(now, 1., duration, Easing::EaseOut);
        }
        flight.interaction = interaction;
        self.face.set(Some(flight));

        style.hover_background = None;
        style.pressed_background = None;
        style.background = if flight.progress.active(now) {
            cx.repaint_next_frame();
            let [r, g, b, a] = flight.color(now).to_rgba8().to_u8_array();
            Some(Color::rgba(r, g, b, a))
        } else {
            target
        };
    }
}
