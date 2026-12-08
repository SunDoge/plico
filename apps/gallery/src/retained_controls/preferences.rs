use plico::Localizer;
use plico_tree::prelude::*;

#[derive(Default)]
pub(super) struct Preferences {
    pub(super) notifications: bool,
    pub(super) autosave: bool,
    preview_notifications: bool,
    editing: bool,
    confirming: bool,
}

impl Preferences {
    #[rustfmt::skip]
    pub(super) fn show(&mut self, ui: &mut Ui<'_>, l: &dyn Localizer) {
        self.dialog(ui, l);
        settings_section(ui, &l.text("preferences", "Preferences"), None, |ui| {
            let status = if self.notifications {
                l.text("notifications-enabled", "Notifications are enabled")
            } else {
                l.text("notifications-paused", "Notifications are paused")
            };
            settings_row(
                ui,
                &l.text("notification-delivery", "Delivery"),
                Some(&status),
                |ui| {
                    if switch(l.text("notifications", "Notifications"), &mut self.notifications).show(ui).changed() {
                        ui.request_rebuild();
                    }
                    if button(l.text("edit-preferences", "Edit preferences")).show(ui).clicked() {
                        self.preview_notifications = self.notifications;
                        self.editing = true;
                        ui.request_rebuild();
                    }
                },
            );
            divider().show(ui);
            settings_row(ui, &l.text("saving", "Saving"), None, |ui| {
                checkbox(l.text("save-automatically", "Save automatically"), &mut self.autosave).show(ui);
                checkbox(l.text("disabled", "Disabled"), &mut self.autosave).disabled(true).show(ui);
            });
        });
    }

    #[rustfmt::skip]
    fn dialog(&mut self, ui: &mut Ui<'_>, l: &dyn Localizer) {
        let dialog = modal(l.text("workspace-preferences", "Workspace preferences"), self.editing).show(ui, |ui| {
            text(l.text("choose-how-this-workspace-keeps-you-up-to-date",
                "Choose how this workspace keeps you up to date.")).color(Color::Muted).show(ui);
            checkbox(l.text("enable-notifications", "Enable notifications"), &mut self.preview_notifications).show(ui);
            divider().show(ui);
            let cancel = row().gap(8.).justify(Justify::End).wrap(true).show(ui, |ui| {
                let cancel = button(l.text("cancel", "Cancel")).ghost().show(ui).clicked();
                if button(l.text("save-preferences", "Save preferences")).primary().show(ui).clicked() {
                    self.confirming = true;
                    ui.request_rebuild();
                }
                cancel
            }).inner;
            let applied = self.confirm(ui, l);
            cancel || applied
        });
        if dialog.dismissed() || dialog.inner == Some(true) {
            self.editing = false;
            self.confirming = false;
            ui.request_rebuild();
        }
    }

    #[rustfmt::skip]
    fn confirm(&mut self, ui: &mut Ui<'_>, l: &dyn Localizer) -> bool {
        let response = modal(l.text("apply-preferences", "Apply preferences?"), self.confirming).show(ui, |ui| {
            text(l.text("your-notification-preference-will-apply-to-this-workspace",
                "Your notification preference will apply to this workspace.")).color(Color::Muted).show(ui);
            row().gap(8.).justify(Justify::End).wrap(true).show(ui, |ui| {
                let keep = button(l.text("keep-editing", "Keep editing")).ghost().show(ui).clicked();
                let apply = button(l.text("apply-changes", "Apply changes")).primary().show(ui).clicked();
                (keep, apply)
            }).inner
        });
        let (keep, apply) = response.inner.unwrap_or_default();
        if keep || apply || response.dismissed() {
            self.confirming = false;
            ui.request_rebuild();
        }
        if apply {
            self.notifications = self.preview_notifications;
        }
        apply
    }
}
