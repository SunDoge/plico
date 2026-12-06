//! Edit a decimal amount with a defined step.
//! @family Controls

use plico_tree::prelude::*;

pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || "12.50".to_owned(),
        |amount, ui| {
            decimal_input("Amount", amount, "0.01").min("0").show(ui);
        },
    );
}
