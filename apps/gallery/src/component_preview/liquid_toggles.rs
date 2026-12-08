//! Toggle a glass switch and checkbox, and adjust the glass slider.
//! @family Materials

use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || (true, false, false, 0.55f64),
        |(enabled, checked, archived, volume), ui| {
            column().width_full().max_width(px(400.)).padding(20.).gap(10.).align(Align::Center).radius(14.)
                .background(Color::Literal(0xe1dce9)).show(ui, |ui| {
                    liquid::glass_switch_with_description(ui, "Notifications", "Send a daily summary", enabled);
                    liquid::glass_checkbox(ui, "Include archived", archived);
                    liquid::glass_checkbox_circle(ui, "Include attachments", checked);
                    liquid::glass_slider(ui, "Volume", volume, 0.0..=1.0, 0.01, 200.);
                });
        },
    );
}
