//! MyGO gallery's pill tabs built on TabsBase (2b2ff53d, MIT).
//! @name Period

use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local_value(0, |selected, ui| {
        tabs(selected, &["Day", "Week", "Month"]).aria_label("Period").pill().show(ui);
    });
}
