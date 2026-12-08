//! Group related inputs under a shared legend.
//! @family Controls

use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || (true, false),
        |(email, digest), ui| {
            fieldset("Delivery preferences").show(ui, |ui| {
                checkbox("Email updates", email).show(ui);
                checkbox("Weekly digest", digest).show(ui);
            });
        },
    );
}
