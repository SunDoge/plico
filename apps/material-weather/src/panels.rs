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
                if m3::icon_button("Open navigation", &MENU)
                    .variant(m3::ButtonVariant::Text)
                    .show(ui)
                    .clicked()
                {
                    panels.drawer = true;
                    ui.request_rebuild();
                }
            },
            |ui| {
                if m3::icon_button("Toggle theme", if self.dark { &SUN } else { &MOON })
                    .variant(m3::ButtonVariant::Tonal)
                    .show(ui)
                    .clicked()
                {
                    self.dark = !self.dark;
                    ui.request_rebuild();
                }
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
        if self.page == 1 && !state.snackbar.is_visible(ui.now()) {
            row().absolute_bottom_right(20., 96.).show(ui, |ui| {
                if m3::extended_fab("Trip date", &CALENDAR_DAYS)
                    .show(ui)
                    .clicked()
                {
                    state.calendar = true;
                    ui.request_rebuild();
                }
            });
        }
        m3::drawer("Plico Weather", &mut state.drawer, |ui| {
            for (i, (name, asset)) in PAGES.iter().enumerate() {
                if button_base(*name)
                    .key(name)
                    .width_full()
                    .capsule(56.)
                    .clip(true)
                    .gap(12.)
                    .align(Align::Center)
                    .padding_x(16.)
                    .selected(i == self.page)
                    .background(if i == self.page {
                        p.secondary_container
                    } else {
                        Color::Rgba(0)
                    })
                    .show_children(ui, |ui| {
                        m3::ripple(ui);
                        icon(asset).size(24., 24.).color(p.on_surface).show(ui);
                        LabelLarge.text(*name).color(p.on_surface).show(ui);
                    })
                    .clicked()
                {
                    self.page = i;
                    m3::close_panel(ui);
                    ui.request_rebuild();
                }
            }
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
        state.snackbar.show(ui, 92., Some("Dismiss"));
    }
}
