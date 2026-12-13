//! Three live waveforms sampled at 1 kHz and reduced to each plot column's extrema.
//! @family Charts
use plico::{
    chart::{Linear, Tick},
    drawing::Drawing,
};
use plico_tree::{
    chart::{Axes, grid_lines, plot},
    prelude::*,
};
use std::{cell::RefCell, rc::Rc, time::Duration};

use crate::charts::{retained::frame_bounds, waveforms::Waveforms};

struct Playback {
    start: Option<Duration>,
    previous: Duration,
    history: Rc<RefCell<Waveforms>>,
}

struct Streaming {
    elapsed: Duration,
    ticks: Vec<Tick>,
    history: Rc<RefCell<Waveforms>>,
}

impl PartialEq for Streaming {
    fn eq(&self, other: &Self) -> bool {
        self.elapsed == other.elapsed
            && self.ticks == other.ticks
            && Rc::ptr_eq(&self.history, &other.history)
    }
}

fn paint(state: &Streaming, frame: CanvasFrame, drawing: &mut Drawing) -> bool {
    grid_lines(
        drawing,
        frame_bounds(frame),
        &[],
        &state.ticks,
        Color::Border,
    );
    state.history.borrow_mut().draw_into(
        state.elapsed,
        frame.size.width,
        frame.size.height,
        frame.device_scale,
        drawing,
    );
    false
}

use super::support::charts::chart_column;

pub(super) fn preview(ui: &mut Ui<'_>) {
    let now = ui.now();
    ui.local(
        || Playback {
            start: Some(now),
            previous: Duration::ZERO,
            history: Rc::default(),
        },
        |state, ui| {
            let elapsed = state.previous
                + state
                    .start
                    .map_or(Duration::ZERO, |start| now.saturating_sub(start));
            chart_column().show(ui, |ui| {
                let is_playing = state.start.is_some();
                if button(if is_playing { "Pause" } else { "Resume" })
                    .show(ui)
                    .clicked()
                {
                    state.previous = elapsed;
                    state.start = (!is_playing).then_some(now);
                }
                if state.start.is_some() && !ui.display_preferences().reduce_motion {
                    ui.request_animation_frame();
                }
                let xt = Linear::new(-15., 0.).ticks_with(5, |v| format!("{v:.0}s"));
                let yt = Linear::new(0., 1.).ticks(5);
                let sample = Streaming {
                    elapsed,
                    ticks: yt.clone(),
                    history: Rc::clone(&state.history),
                };
                plot(Axes {
                    left: &yt,
                    bottom: &xt,
                    ..Axes::default()
                })
                .height(195.)
                .padding_x(18.)
                .show(ui, |ui, area| {
                    area.group("Three live waveforms")
                        .clip(true)
                        .show(ui, |ui| {
                            canvas(sample, paint).absolute(0., 0.).size_full().show(ui);
                        });
                });
                text_fmt(format_args!(
                    "1 kHz per channel · {:.3} s",
                    elapsed.as_secs_f64()
                ))
                .show(ui);
            });
        },
    );
}
