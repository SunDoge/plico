//! Trigger hints stay dismissed when their popup returns focus.
//! @name Popup triggers
use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || (false, false),
        |(settings, actions), ui| {
            row().gap(8.).show(ui, |ui| {
                button("First").show(ui);
                anchored_popover("Settings", settings).tooltip("Workspace preferences").show(ui, |ui| {
                    button("Appearance").show(ui);
                });
                native_menu_button("Desktop actions").tooltip("System commands").show(ui, || {
                    vec![plico::ContextMenuCommand::new("copy", "Copy").into()]
                });
                menu("Actions", actions).tooltip("Available commands")
                    .show(ui, &[MenuItem::new("Duplicate", "Duplicate")]);
            });
        },
    );
}
