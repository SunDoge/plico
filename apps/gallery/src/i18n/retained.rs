use plico::{CalendarDate, CalendarState, Localizer, WeekStart};
use plico_i18n::FluentArgs;
use plico_tree::prelude::*;

use super::{Language, catalog, count_message};

pub(crate) struct LocalizationPage {
    count: i64,
    calendar: CalendarState,
}

impl Default for LocalizationPage {
    fn default() -> Self {
        Self {
            count: 1,
            calendar: CalendarState::new(CalendarDate::new(2026, 11, 1).unwrap()),
        }
    }
}

impl LocalizationPage {
    #[rustfmt::skip]
    #[plico_tree::component]
    pub(crate) fn show(&mut self, ui: &mut Ui<'_>, language: Language) {
        let l = catalog(language);
        let third = CalendarDate::new(2026, 11, 3).unwrap();
        column().gap(8.).show(ui, |ui| {
            text(l.text("i18n-title", "Localization")).font_size(22.).weight(650).show(ui);
            text(l.text(
                "i18n-description",
                "Messages, plurals, numbers and dates follow the selected language.",
            )).color(Color::Muted).show(ui);
        });
        scroll().width_full().height(0.).min_height(0.).grow(1.).show(ui, |ui| {
            column().width_full().gap(16.).padding_right(24.).show(ui, |ui| {
                panel(None, None, |ui| {
                    let mut args = FluentArgs::new();
                    args.set("name", "Plico");
                    text(l.format("i18n-greeting", Some(&args)).expect("valid greeting")).font_size(24.).weight(650)
                        .show(ui);
                    text(count_message(language, "i18n-count", self.count)).font_size(17.).show(ui);
                    row().gap(8.).wrap(true).show(ui, |ui| {
                        let before = self.count;
                        if button(l.text("i18n-add", "Add one")).primary().show(ui).clicked() {
                            self.count = self.count.saturating_add(1);
                        }
                        if button(l.text("reset", "Reset")).ghost().show(ui).clicked() {
                            self.count = 0;
                        }
                        if self.count != before {
                            ui.request_rebuild();
                        }
                    });
                    divider().show(ui);
                    text(l.text("i18n-number", "Formatted number")).color(Color::Muted).show(ui);
                    text(l.number(1_234_567)).font_size(22.).weight(600).show(ui);
                    text(l.text("i18n-date", "Formatted date")).color(Color::Muted).show(ui);
                    text(l.date(third)).font_size(22.).weight(600).show(ui);
                }).show(ui);
                panel(None, None, |ui| {
                    text(l.text("i18n-scope", "A nested English scope")).font_size(17.).weight(600).show(ui);
                    calendar(&mut self.calendar).locale(catalog(Language::English)).week_start(WeekStart::Sunday)
                        .today(third).show(ui);
                    text(l.text("i18n-scope-description",
                        "This calendar stays English; the surrounding page follows your selection."))
                        .color(Color::Muted).show(ui);
                }).show(ui);
            });
        });
    }
}
