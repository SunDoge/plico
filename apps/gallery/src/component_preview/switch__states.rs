//! Compare interactive and disabled switches in both positions.
//! @name States

use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || (false, true),
        |(off, on), ui| {
            let (mut locked_off, mut locked_on) = (false, true);
            column().gap(10.).show(ui, |ui| {
                switch("Notifications", off).show(ui);
                switch("Live sync", on).show(ui);
                switch("Beta features", &mut locked_off).disabled(true).show(ui);
                switch("Audit log", &mut locked_on).disabled(true).show(ui);
            });
        },
    );
}
