//! Toggle a group of checkboxes with mixed selection.
//! @family Controls

use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || (true, false),
        |(mail, calendar), ui| {
            checkbox_group(
                ui,
                "Notifications",
                &mut [
                    CheckboxGroupItem::new("mail", "Mail", mail),
                    CheckboxGroupItem::new("calendar", "Calendar", calendar),
                ],
            );
        },
    );
}
