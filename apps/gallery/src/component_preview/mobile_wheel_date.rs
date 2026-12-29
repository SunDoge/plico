//! Pick a calendar day with Cupertino wheels or a Material calendar.
//! @family Controls

use super::support::controls::mobile_appearance;
use plico::CalendarDate;
use plico_tree::prelude::*;
use plico_tree::widgets::mobile::{Look, wheel_date_picker};

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || CalendarDate::new(2024, 1, 31).unwrap(),
        |day, ui| {
            column().gap(12.).align(Align::Start).show(ui, |ui| {
                let look = mobile_appearance(ui, Look::Cupertino);
                wheel_date_picker(ui, day, look);
                fmt!("{}", day).show(ui);
            });
        },
    );
}
