//! Pick a calendar day with Cupertino wheels or a Material calendar.
//! @family Controls

use plico::CalendarDate;
use plico_tree::prelude::*;
use plico_tree::widgets::mobile::{Look, wheel_date_picker};

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || (0, CalendarDate::new(2024, 1, 31).unwrap()),
        |(style, day), ui| {
            column().gap(12.).align(Align::Start).show(ui, |ui| {
                segmented(style, &["Cupertino", "Material"]).aria_label("Appearance").show(ui);
                let look = if *style == 0 { Look::Cupertino } else { Look::Material };
                wheel_date_picker(ui, day, look);
                text_fmt(format_args!("{}", day)).show(ui);
            });
        },
    );
}
