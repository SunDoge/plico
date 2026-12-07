//! Paint-only selection indicator, shared by all toolbar tabs.
use std::{cell::RefCell, rc::Rc, time::Duration};

use plico::{
    Animation, Easing, Motion, ValueChannel,
    drawing::{Drawing, Rect, RoundedRect},
};
use plico_tree::prelude::*;

use super::{SEGMENT_GAP, SEGMENT_HEIGHT, SEGMENT_INSET, SEGMENT_SELECTED, SEGMENT_WIDTH};

#[derive(Clone)]
struct Indicator {
    target: [f32; 2],
    channels: Rc<RefCell<Option<[ValueChannel; 2]>>>,
}

impl PartialEq for Indicator {
    fn eq(&self, other: &Self) -> bool {
        self.target == other.target && Rc::ptr_eq(&self.channels, &other.channels)
    }
}

#[track_caller]
pub(super) fn indicator(ui: &mut Ui<'_>, index: usize, count: usize) {
    ui.local(
        || Rc::new(RefCell::new(None)),
        |channels, ui| {
            canvas(
                Indicator {
                    target: [
                        index.min(count.saturating_sub(1)) as f32 * (SEGMENT_WIDTH + SEGMENT_GAP),
                        f32::from(index < count),
                    ],
                    channels: Rc::clone(channels),
                },
                paint,
            )
            .absolute(0., 0.)
            .size_full()
            .show(ui);
        },
    );
}

fn paint(state: &Indicator, frame: CanvasFrame, drawing: &mut Drawing) -> bool {
    let [x, alpha] = state.target;
    let mut channels = state.channels.borrow_mut();
    let [position, opacity] = channels.get_or_insert_with(|| {
        [
            ValueChannel::new(x, frame.now),
            ValueChannel::new(alpha, frame.now),
        ]
    });
    let motion = Animation::tween(
        Duration::from_millis(u64::from(Motion::Quick.duration_ms())),
        Easing::EaseOut,
    );
    let (x, moving) = position.sample(frame.now, x, motion, frame.reduce_motion);
    let (alpha, fading) = opacity.sample(frame.now, alpha, motion, frame.reduce_motion);
    if alpha > 0. {
        let left = f64::from(SEGMENT_INSET + x);
        let top = f64::from(SEGMENT_INSET);
        drawing.fill_rounded_rect_with_opacity(
            RoundedRect::from_rect(
                Rect::new(
                    left,
                    top,
                    left + f64::from(SEGMENT_WIDTH),
                    top + f64::from(SEGMENT_HEIGHT),
                ),
                f64::from(SEGMENT_HEIGHT / 2.),
            ),
            SEGMENT_SELECTED,
            alpha,
        );
    }
    moving || fading
}

#[cfg(test)]
mod tests {
    use super::*;
    use plico::drawing::DrawingCommand;

    #[test]
    fn capsule_moves_on_the_paint_clock_and_settles_at_the_next_tab() {
        let mut state = Indicator {
            target: [0., 1.],
            channels: Rc::default(),
        };
        let mut drawing = Drawing::default();
        let mut paint_at = |ms, state: &Indicator| {
            drawing.clear();
            let moving = paint(
                state,
                CanvasFrame {
                    size: plico_tree::Size::new(300., 32.),
                    device_scale: 1.,
                    now: Duration::from_millis(ms),
                    reduce_motion: false,
                },
                &mut drawing,
            );
            let [DrawingCommand::RoundedFill(rect, _, _)] = drawing.commands() else {
                panic!("expected a single selected capsule");
            };
            (moving, rect.rect().x0)
        };
        let (_, initial) = paint_at(0, &state);
        state.target[0] = SEGMENT_WIDTH + SEGMENT_GAP;
        assert_eq!(paint_at(10, &state), (true, initial));
        let (moving, midpoint) = paint_at(60, &state);
        let (settled, end) = paint_at(350, &state);
        assert!(moving && !settled);
        assert!(initial < midpoint && midpoint < end);
        assert_eq!(end - initial, f64::from(SEGMENT_WIDTH + SEGMENT_GAP));
    }
}
