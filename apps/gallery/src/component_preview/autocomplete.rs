//! Type a city name and choose a suggested completion.
//! @family Controls

use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(String::new, |query, ui| {
        autocomplete("City", query, &["Hong Kong", "Kyoto", "Tokyo", "Taipei"]).show(ui);
    });
}
