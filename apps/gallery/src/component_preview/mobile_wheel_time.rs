//! Choose a time with wheels using the region's hour cycle.
//! @family Controls

use plico::TimeOfDay;
use plico_tree::prelude::*;
use plico_tree::widgets::mobile::wheel_time_picker;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || (0, TimeOfDay::new(11, 45).unwrap()),
        |(region, time), ui| {
            column().gap(12.).align(Align::Start).show(ui, |ui| {
                segmented(region, &["English (US)", "Chinese (China)"]).aria_label("Region").show(ui);
                let use_12_hour = *region == 0;
                wheel_time_picker(ui, time, use_12_hour);
                text_fmt(format_args!("{}", time)).show(ui);
            });
        },
    );
}
