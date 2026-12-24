use std::{cell::Cell, time::Duration};

use plico::{Animated, Easing};

use crate::{
    Color, PaintCx,
    style::{BoxStyle, resolve_color},
};

#[derive(Default)]
pub(super) struct FaceMotion {
    face: Cell<Option<Flight>>,
    focus: crate::widget::InteractionProgress,
    press: crate::widget::InteractionProgress,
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
    pub(super) fn press_offset(&self, cx: &mut PaintCx<'_>, disabled: bool) -> f64 {
        let enabled =
            !disabled && cx.tree.window_focused && !cx.display_preferences().reduce_motion;
        let ms = if enabled {
            cx.theme().metrics.interaction_ms
        } else {
            0
        };
        f64::from(self.press.sample(cx, enabled && cx.pressed(), ms))
    }

    pub(super) fn focus_opacity(&self, cx: &mut PaintCx<'_>, visible: bool, disabled: bool) -> f32 {
        let ms = if disabled {
            0
        } else {
            cx.theme().metrics.interaction_ms
        };
        self.focus.sample(cx, visible, ms)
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
