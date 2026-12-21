use super::*;

#[derive(Default)]
pub(super) struct Panels {
    pub drawer: bool,
    pub reset: bool,
    pub details: bool,
    pub menu: bool,
    pub calendar: bool,
    date: Option<plico::CalendarDate>,
    note: String,
    snackbar: m3::Snackbar,
}

#[derive(Clone, Copy, Hash)]
enum Action {
    Theme,
    Date,
    Details,
}

impl Weather {
    #[component]
    pub(super) fn header(&mut self, ui: &mut Ui) {
        let title = if self.page == 0 {
            CITIES[self.city].0
        } else {
            PAGES[self.page].0
        };
        let panels = &mut self.panels;
        m3::app_bar(
            title,
            |ui| {
                m3::icon_button("Open navigation", &MENU)
                    .variant(m3::ButtonVariant::Text)
                    .show(ui)
                    .on_click(ui, || panels.drawer = true);
            },
            |ui| {
                m3::icon_button("Toggle theme", if self.dark { &SUN } else { &MOON })
                    .variant(m3::ButtonVariant::Tonal)
                    .show(ui)
                    .toggle_on_click(ui, &mut self.dark);
                let items = [
                    m3::MenuItem::new(Action::Details, "Weather details"),
                    m3::MenuItem::new(Action::Date, "Trip date"),
                    m3::MenuItem::new(Action::Theme, "Change theme"),
                ];
                if let Some(action) =
                    m3::menu("More options", &ELLIPSIS_VERTICAL, &mut panels.menu, &items).show(ui)
                {
                    match action {
                        Action::Details => panels.details = true,
                        Action::Date => panels.calendar = true,
                        Action::Theme => self.dark = !self.dark,
                    }
                    ui.request_rebuild();
                }
            },
        )
        .show(ui);
    }

    #[component]
    pub(super) fn overlays(&mut self, ui: &mut Ui, p: Palette) {
        let state = &mut self.panels;
        state
            .snackbar
            .show_with_fab(ui, m3::NAVIGATION_HEIGHT, Some("Dismiss"), |ui| {
                if self.page == 1 {
                    m3::extended_fab("Trip date", &CALENDAR_DAYS)
                        .show(ui)
                        .on_click(ui, || state.calendar = true);
                }
            });
        m3::drawer("Plico Weather", &mut state.drawer, |ui| {
            m3::drawer_items(&mut self.page, &PAGES).show(ui);
        })
        .show(ui);
        m3::bottom_sheet("Weather details", &mut state.details, &[0.55, 0.9], |ui| {
            row()
                .width_full()
                .align(Align::Center)
                .gap(16.)
                .show(ui, |ui| {
                    m3::circular_progress("Humidity", Some(0.56)).show(ui);
                    TitleMedium
                        .text("Humidity 56%")
                        .color(p.on_surface)
                        .show(ui);
                });
            BodyLarge
                .text("Chance of rain 20%")
                .color(p.on_surface)
                .show(ui);
            m3::linear_progress("Chance of rain", Some(0.2)).show(ui);
            m3::text_field("Trip note", &mut state.note).show(ui);
            if m3::button("Done").show(ui).clicked() {
                m3::close_panel(ui);
            }
        })
        .show(ui);
        if m3::dialog("Reset preferences?", &mut state.reset, "Reset", |ui| {
            BodyMedium
                .text("Use the light theme, show weather details and switch to Celsius.")
                .color(p.on_surface_variant)
                .show(ui);
        })
        .show(ui)
        {
            self.unit = 0;
            self.dark = false;
            self.hide_details = false;
            state.snackbar.post(ui, "Preferences reset");
        }
        let date = state
            .date
            .get_or_insert_with(|| plico::CalendarDate::new(2026, 12, 21).unwrap());
        if m3::date_picker("Trip date", &mut state.calendar, date).show(ui) {
            state.snackbar.post(
                ui,
                format!(
                    "Trip date   {}-{:02}-{:02}",
                    date.year(),
                    date.month(),
                    date.day()
                ),
            );
        }
    }
}
