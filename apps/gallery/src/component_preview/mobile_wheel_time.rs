//! Choose a time with wheels using the region's hour cycle.
//! @family Controls

use plico::TimeOfDay;
use plico_tree::prelude::*;
use plico_tree::widgets::mobile::wheel_time_picker;

struct State {
    region: usize,
    time: TimeOfDay,
}

impl Default for State {
    fn default() -> Self {
        Self {
            region: 0,
            time: TimeOfDay::new(11, 45).unwrap(),
        }
    }
}

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(State::default, |state, ui| {
        column().gap(12.).align(Align::Start).show(ui, |ui| {
            segmented(&mut state.region, &["English (US)", "Chinese (China)"]).aria_label("Region").show(ui);
            let use_12_hour = state.region == 0;
            wheel_time_picker(ui, &mut state.time, use_12_hour);
            text_fmt(format_args!("{}", state.time)).show(ui);
        });
    });
}
