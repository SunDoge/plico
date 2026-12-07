//! Pick a calendar day with Cupertino wheels or a Material calendar.
//! @family Controls

use plico::CalendarDate;
use plico_tree::prelude::*;
use plico_tree::widgets::mobile::{Look, wheel_date_picker};

struct State {
    style: usize,
    day: CalendarDate,
}

impl Default for State {
    fn default() -> Self {
        Self {
            style: 0,
            day: CalendarDate::new(2024, 1, 31).unwrap(),
        }
    }
}

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(State::default, |state, ui| {
        column().gap(12.).align(Align::Start).show(ui, |ui| {
            segmented(&mut state.style, &["Cupertino", "Material"]).aria_label("Appearance").show(ui);
            let look = if state.style == 0 { Look::Cupertino } else { Look::Material };
            wheel_date_picker(ui, &mut state.day, look);
            text_fmt(format_args!("{}", state.day)).show(ui);
        });
    });
}
