use std::{cell::Cell, time::Duration};

use plico::Easing;
use plico_motion::Animated;

use crate::{
    Color, PaintCx,
    style::{BoxStyle, resolve_color},
};

#[derive(Default)]
pub(super) struct FaceMotion(Cell<Option<Flight>>);

#[derive(Clone, Copy)]
struct Flight {
    from: peniko::Color,
    to: peniko::Color,
    progress: Animated,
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
    pub(super) fn apply(&self, cx: &mut PaintCx<'_>, style: &mut BoxStyle) {
        let target = cx.box_background(style);
        let to = target.map_or(peniko::Color::TRANSPARENT, |color| {
            resolve_color(cx.theme(), color)
        });
        let now = cx.now();
        let duration = Duration::from_millis(u64::from(cx.theme().metrics.interaction_ms));
        let mut flight = self.0.get().unwrap_or(Flight {
            from: to,
            to,
            progress: Animated::new(1.),
        });
        if style.disabled || cx.display_preferences().reduce_motion {
            flight.to = to;
            flight.progress.snap(1.);
        } else if to != flight.to {
            flight.from = flight.color(now);
            flight.to = to;
            flight.progress.snap(0.);
            flight.progress.retarget(now, 1., duration, Easing::EaseOut);
        }
        self.0.set(Some(flight));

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
