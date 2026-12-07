use plico::{CalendarState, Localizer, WeekStart};
use plico_tree::prelude::*;

use super::date;
use crate::i18n;

pub struct CalendarPage {
    single: CalendarState,
    range: CalendarState,
    picker: CalendarState,
    picker_open: bool,
}

impl Default for CalendarPage {
    fn default() -> Self {
        let mut range = CalendarState::range(date(1));
        range.select(date(12));
        range.select(date(18));
        Self {
            single: CalendarState::new(date(1)).with_selected(date(25)),
            range,
            picker: CalendarState::new(date(1)),
            picker_open: false,
        }
    }
}

impl CalendarPage {
    #[rustfmt::skip]
    pub fn show(&mut self, ui: &mut Ui<'_>, language: i18n::Language) {
        let catalog = i18n::catalog(language);
        column().gap(8.).show(ui, |ui| {
            text(catalog.text("calendar", "Calendar")).font_size(22.).weight(650).show(ui);
            text(catalog.text("single-dates-and-date-ranges-with-a-quieter-month-view",
                "Single dates and date ranges, with a quieter month view.")).color(Color::Muted).show(ui);
        });
        row().gap(28.).wrap(true).align(Align::Start).show(ui, |ui| {
            column().width(292.).gap(12.).show(ui, |ui| {
                card_heading(ui, &catalog.text("single-date", "Single date"),
                    &catalog.text("pick-a-day-for-your-next-event", "Pick a day for your next event."));
                calendar(&mut self.single).locale(catalog).week_start(WeekStart::Sunday).today(date(25)).show(ui);
                column().gap(4.).padding_x(2.).show(ui, |ui| {
                    text(catalog.text("selected-date", "Selected date")).font_size(12.).color(Color::Muted)
                        .show(ui);
                    if let Some(day) = self.single.selected() {
                        text(catalog.date(day)).font_size(14.).weight(500).show(ui);
                    } else {
                        text(catalog.text("choose-a-date", "Choose a date")).font_size(14.).color(Color::Muted)
                            .show(ui);
                    }
                });
            });
            column().width(292.).gap(12.).show(ui, |ui| {
                card_heading(ui, &catalog.text("date-range", "Date range"),
                    &catalog.text("choose-a-start-and-an-end-date", "Choose a start and an end date."));
                calendar(&mut self.range).locale(catalog).week_start(WeekStart::Monday).today(date(25)).show(ui);
                column().gap(4.).padding_x(2.).show(ui, |ui| {
                    text(catalog.text("selected-range", "Selected range")).font_size(12.).color(Color::Muted)
                        .show(ui);
                    if let Some((start, end)) = self.range.selected_range() {
                        let end = end.map_or_else(|| catalog.text("pick-an-end", "Pick an end date").into_owned(),
                            |day| catalog.date(day));
                        text_fmt(format_args!("{} — {end}", catalog.date(start))).font_size(14.).weight(500)
                            .show(ui);
                    } else {
                        text(catalog.text("choose-two-dates", "Choose two dates")).font_size(14.)
                            .color(Color::Muted).show(ui);
                    }
                });
            });
        });
        self.show_picker(ui, catalog);
    }

    #[rustfmt::skip]
    fn show_picker(&mut self, ui: &mut Ui<'_>, catalog: &plico_i18n::Catalog) {
        let label = self.picker.selected().map_or_else(|| catalog.text("pick-a-date", "Pick a date").into_owned(),
            |day| catalog.date(day));
        column().width(284.).gap(8.).padding_top(12.).show(ui, |ui| {
            text(catalog.text("date-picker", "Date picker")).font_size(15.).weight(600).show(ui);
            let picked = anchored_popover(&label, &mut self.picker_open).width(284.).show(ui, |ui| {
                calendar(&mut self.picker).locale(catalog).today(date(25)).browse(true).show(ui).day_selected
            });
            if picked == Some(true) {
                self.picker_open = false;
                ui.request_rebuild();
            }
        });
    }
}

fn card_heading(ui: &mut Ui<'_>, title: &str, description: &str) {
    ui.scope(|ui| {
        column().gap(4.).show(ui, |ui| {
            text(title).font_size(15.).weight(600).show(ui);
            text(description)
                .font_size(13.)
                .color(Color::Muted)
                .show(ui);
        });
    });
}
