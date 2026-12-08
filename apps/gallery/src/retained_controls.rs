//! Interactive Controls page for the retained Gallery.

mod preferences;
use plico::{Localizer, SvgAsset};
use plico_tree::prelude::*;

use crate::{i18n, icons};
use preferences::Preferences;

#[derive(Default)]
pub struct ControlsPage {
    activations: u32,
    pub(crate) count: u32,
    quick_settings: bool,
    action_menu: bool,
    preferences: Preferences,
    pub(crate) channel: usize,
    release_details: bool,
}

impl ControlsPage {
    pub(crate) fn preferences(&self) -> (bool, bool) {
        (self.preferences.notifications, self.preferences.autosave)
    }

    pub(crate) fn restore_preferences(&mut self, notifications: bool, autosave: bool) {
        self.preferences.notifications = notifications;
        self.preferences.autosave = autosave;
    }

    #[rustfmt::skip]
    #[component]
    pub fn show(&mut self, ui: &mut Ui<'_>, language: i18n::Language) {
        let locale = i18n::catalog(language);
        let space = f32::from(ui.theme().metrics.spacing);
        column().gap(space * 2.).shrink(0.).show(ui, |ui| {
            text(locale.text("controls", "Controls")).font_size(f32::from(ui.theme().metrics.title_size)).weight(700)
                .show(ui);
            text(locale.text("small-interactions-shared-state-leave-the-page-and-your-values-stay",
                "Small interactions, shared state. Leave the page and your values stay.")).color(Color::Muted).show(ui);
        });
        scroll().width_full().height(0.).min_height(0.).grow(1.).show(ui, |ui| {
            column().width_full().gap(space * 4.).padding_top(space * 3.).padding_right(space * 6.).show(ui, |ui| {
                component_view(|ui| self.activation_panel(ui, locale, language)).show(ui);
                component_view(|ui| self.counter_panel(ui, locale, language)).show(ui);
                component_view(|ui| self.preferences.show(ui, locale)).show(ui);
                component_view(|ui| self.release_channel(ui, locale, space)).show(ui);
                component_view(|ui| examples(ui, locale, space)).show(ui);
            });
        });
    }

    #[rustfmt::skip]
    #[plico_tree::component]
    fn activation_panel(&mut self, ui: &mut Ui<'_>, l: &dyn Localizer, language: i18n::Language) {
        panel(
            Some(&l.text("hover-and-activation", "Hover and activation")),
            None,
            |ui| {
                let response = row().align(Align::Center).show(ui, |ui| {
                    button(l.text("hover-or-activate", "Hover or activate")).track_hover().show(ui)
                }).inner;
                let hint = if response.hovered() {
                    l.text("hover-active", "Pointer over the button. Hover and click are independent.")
                } else {
                    l.text("hover-hint", "Move the pointer over the button, or activate it with the keyboard.")
                };
                if response.clicked() {
                    self.activations = self.activations.saturating_add(1);
                }
                text(hint).font_size(12.).color(Color::Muted).show(ui);
                text(i18n::count_message(language, "activated-count", self.activations.into())).weight(600).show(ui);
            },
        ).show(ui);
    }

    #[rustfmt::skip]
    #[plico_tree::component]
    fn counter_panel(&mut self, ui: &mut Ui<'_>, l: &dyn Localizer, language: i18n::Language) {
        let before = self.count;
        panel(
            Some(&l.text("buttons-feedback", "Buttons & feedback")),
            None,
            |ui| {
                row().gap(8.).wrap(true).show(ui, |ui| {
                    if action(l.text("increment", "Increment"), &icons::PLUS)
                        .tooltip(l.text("add-one-to-the-counter", "Add one to the counter")).primary().show(ui)
                        .clicked()
                    {
                        self.count = self.count.saturating_add(1);
                    }
                    if action(l.text("reset", "Reset"), &icons::ROTATE_CCW)
                        .tooltip(l.text("reset-the-counter-to-zero", "Reset the counter to zero")).show(ui).clicked()
                    {
                        self.count = 0;
                    }
                    action(l.text("disabled", "Disabled"), &icons::LOCK).disabled(true).show(ui);
                });
                row().gap(12.).align(Align::Center).wrap(true).show(ui, |ui| {
                    text(i18n::count_message(
                        language,
                        "clicked-count",
                        self.count.into(),
                    )).font_size(24.).weight(650).grow(1.).show(ui);
                    let title = l.text("quick-settings", "Quick settings");
                    let done =
                        anchored_popover(title, &mut self.quick_settings).show(ui, |ui| {
                            text(l.text("workspace", "Workspace")).weight(650).show(ui);
                            switch(
                                l.text("notifications", "Notifications"),
                                &mut self.preferences.notifications,
                            ).show(ui);
                            checkbox(l.text("save-automatically", "Save automatically"),
                                &mut self.preferences.autosave).show(ui);
                            divider().show(ui);
                            row().gap(8.).align(Align::Center).show(ui, |ui| {
                                let done = button(l.text("done", "Done")).primary().show(ui).clicked();
                                let increment_label =
                                    l.text("increment-count", "Increment count");
                                let reset_label = l.text("reset-count", "Reset count");
                                let items = [
                                    MenuItem::new(true, &increment_label).icon(&icons::PLUS),
                                    MenuItem::new(false, &reset_label).icon(&icons::ROTATE_CCW)
                                        .disabled(self.count == 0),
                                ];
                                if let Some(increment) = menu(&l.text("actions", "Actions"),
                                    &mut self.action_menu).show(ui, &items)
                                {
                                    self.count = if increment { self.count.saturating_add(1) } else { 0 };
                                }
                                done
                            }).inner
                        });
                    if done == Some(true) {
                        self.quick_settings = false;
                        ui.request_rebuild();
                    }
                });
            },
        ).show(ui);
        if self.count != before {
            ui.request_rebuild();
        }
    }

    #[rustfmt::skip]
    #[plico_tree::component]
    fn release_channel(&mut self, ui: &mut Ui<'_>, l: &dyn Localizer, space: f32) {
        let before = self.channel;
        panel(None, None, |ui| {
            row().gap(space * 2.).align(Align::Center).wrap(true).show(ui, |ui| {
                text(l.text("release-channel", "Release channel")).font_size(17.).weight(650).grow(1.).show(ui);
                let label = if self.channel == 0 {
                    l.text("recommended", "Recommended")
                } else {
                    l.text("preview", "Preview")
                };
                badge(&label, Tone::Neutral).show(ui);
            });
            let channels = [
                SelectOption::new("stable", 0, "Stable"),
                SelectOption::new("beta", 1, "Beta"),
                SelectOption::new("nightly", 2, "Nightly"),
            ];
            row().gap(space * 2.).align(Align::Center).wrap(true).show(ui, |ui| {
                segmented(&mut self.channel, &["Stable", "Beta", "Nightly"]).show(ui);
                select("Channel", &mut self.channel, &channels).width(132.).show(ui);
            });
            divider().show(ui);
            collapsible(&l.text("channel-details", "Channel details"), &mut self.release_details).show(ui, |ui| {
                let (coverage, description) = match self.channel {
                    1 => (0.75, "Early access with occasional breaking changes."),
                    2 => (0.4, "Daily builds for testing the latest changes."),
                    _ => (1., "Tested releases for everyday projects."),
                };
                progress(ui, &l.text("validation-coverage", "Validation coverage"), coverage);
                text(description).font_size(12.).color(Color::Muted).show(ui);
            });
        }).show(ui);
        if self.channel != before {
            ui.request_rebuild();
        }
    }
}

#[rustfmt::skip]
#[plico_tree::component]
fn examples(ui: &mut Ui<'_>, l: &dyn Localizer, space: f32) {
    panel(
        Some(&l.text("avatars-ruby-text", "Avatars & ruby text")),
        None,
        |ui| {
            row().gap(12.).align(Align::Center).wrap(true).show(ui, |ui| {
                avatar("JD").size(40.).show(ui);
                avatar("花").size(40.).colors(Color::Selection, Color::Accent).show(ui);
                text("Images or explicit initials; loading stays in the app.").color(Color::Muted).show(ui);
            });
            row().align(Align::Start).show(ui, |ui| {
                ruby_text("夜").annotation("よる").font_size(28.).show(ui);
                ruby_text("空").annotation("そら").font_size(28.).show(ui);
                ruby_text("へ").font_size(28.).show(ui);
            });
        },
    ).show(ui);
    panel(Some("Icon & label alignment"), None, |ui| {
        row().gap(space * 2.).align(Align::Center).wrap(true).show(ui, |ui| {
            action("Save changes", &icons::SAVE).show(ui);
            action("保存更改", &icons::SAVE).show(ui);
            action("Agjp 0123", &icons::SAVE).font_size(18.).show(ui);
            action("A long action label that stays on one line", &icons::SAVE).width(180.).show(ui);
        });
        text("Icons keep their size; constrained action labels truncate without losing their accessible name.")
            .color(Color::Muted).show(ui);
    }).show(ui);
}

fn action<'a>(
    label: impl Into<std::borrow::Cow<'a, str>>,
    icon: &SvgAsset,
) -> plico_tree::widgets::Button<'a> {
    button(label).icon(icon)
}
