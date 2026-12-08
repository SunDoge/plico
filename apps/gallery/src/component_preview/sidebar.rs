//! Select a mailbox in a sectioned sidebar.
//! @family Navigation

use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || "inbox".to_owned(),
        |mailbox, ui| {
            sidebar().width(216.).height(168.).show(ui, |ui| {
                sidebar_section("Mailboxes").show(ui, |ui| {
                    sidebar_choice("inbox", mailbox, "Inbox").show(ui);
                    sidebar_choice("sent", mailbox, "Sent").show(ui);
                    sidebar_choice("archive", mailbox, "Archive").show(ui);
                });
            });
        },
    );
}
