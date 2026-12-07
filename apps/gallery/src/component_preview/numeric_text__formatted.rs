//! Move the delay by ten milliseconds to see unchanged digits and units stay in place.
//! @name Formatted value

use std::time::Duration;

use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || (120_u32, false),
        |(delay, down), ui| {
            column().align(Align::Center).gap(12.).show(ui, |ui| {
                numeric_text(&format!("{delay} ms"), *down).font_size(32.).weight(700)
                    .animation(Animation::tween(Duration::from_millis(200), Easing::Linear)).show(ui);
                let mut value = f64::from(*delay);
                if slider("Delay", &mut value, 0. ..=250.).step(10.).show(ui).changed() {
                    *down = value < f64::from(*delay);
                    *delay = value as u32;
                    ui.request_rebuild();
                }
            });
        },
    );
}
