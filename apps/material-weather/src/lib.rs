//! Offline Material weather sample. All forecasts are illustrative.
mod icons;
mod panels;
use icons::*;
use plico::SvgAsset;
use plico_material::{self as m3, MaterialTheme, Palette, Type::*};
use plico_tree::prelude::*;

const CITIES: [(&str, &str, i32, &SvgAsset); 4] = [
    ("Kyoto", "Mostly sunny", 24, &CLOUD_SUN),
    ("Tokyo", "Light rain", 19, &CLOUD_RAIN),
    ("Osaka", "Clear skies", 26, &SUN),
    ("Sapporo", "Overcast", 14, &CLOUDY),
];
const PAGES: [(&str, &SvgAsset); 3] = [
    ("Today", &CLOUD_SUN),
    ("Places", &MAP_PIN),
    ("Settings", &SETTINGS_2),
];

#[derive(Default)]
pub struct Weather {
    colors: MaterialTheme,
    dark: bool,
    page: usize,
    city: usize,
    unit: usize,
    hide_details: bool,
    panels: panels::Panels,
    filter: String,
    tab: usize,
}

impl Weather {
    fn temp(&self, value: i32) -> String {
        let n = if self.unit == 0 {
            value
        } else {
            (value * 9 + 2) / 5 + 32
        };
        format!("{n}°")
    }

    #[component]
    fn today(&mut self, ui: &mut Ui, p: Palette) {
        let (_, condition, temp, current) = CITIES[self.city];
        let art = plico::shader_asset!("landscape.wgsl");
        let ink = Color::Literal(if self.dark { 0xfff5ff } else { 0x281c47 });
        column()
            .width_full()
            .height(212.)
            .shrink(0.)
            .radius(30.)
            .clip(true)
            .position(Position::Relative)
            .show(ui, |ui| {
                shader(&art)
                    .absolute(0., 0.)
                    .size_full()
                    .values(&[f32::from(self.dark)])
                    .show(ui)
                    .expect("landscape shader");
                column().padding(22.).show(ui, |ui| {
                    DisplayLarge
                        .text(self.temp(temp))
                        .font_size(74.)
                        .line_height(84.)
                        .color(ink)
                        .show(ui);
                    TitleMedium.text(condition).color(ink).show(ui);
                });
                row()
                    .absolute(22., 168.)
                    .align(Align::Center)
                    .gap(8.)
                    .show(ui, |ui| {
                        icon(current)
                            .size(20., 20.)
                            .color(Color::Literal(0xffffff))
                            .show(ui);
                        LabelLarge
                            .text(format!(
                                "High {}   Low {}",
                                self.temp(temp + 2),
                                self.temp(temp - 8)
                            ))
                            .color(Color::Literal(0xffffff))
                            .show(ui);
                    });
            });
        if !self.hide_details {
            row().width_full().gap(8.).show(ui, |ui| {
                for (label, value, asset) in [
                    ("Rain", "20%", &UMBRELLA),
                    ("Humidity", "56%", &DROPLETS),
                    ("Wind", "8 km/h", &WIND),
                ] {
                    column()
                        .key(label)
                        .width(0.)
                        .grow(1.)
                        .radius(20.)
                        .background(p.surface_container)
                        .padding(14.)
                        .gap(4.)
                        .show(ui, |ui| {
                            icon(asset).size(21., 21.).color(p.primary).show(ui);
                            BodySmall.text(label).color(p.on_surface_variant).show(ui);
                            TitleMedium.text(value).color(p.on_surface).show(ui);
                        });
                }
            });
        }
        m3::tabs(&mut self.tab, &["Hourly", "5 days"]).show(ui);
        if self.tab == 0 {
            row().width_full().gap(6.).show(ui, |ui| {
                for (time, delta, asset) in [
                    ("Now", 0, current),
                    ("2 PM", 2, &SUN),
                    ("4 PM", 1, &CLOUD_SUN),
                    ("6 PM", -1, &SUNSET),
                    ("8 PM", -3, &CLOUD_MOON),
                ] {
                    let now = time == "Now";
                    let fg = if now {
                        p.on_primary_container
                    } else {
                        p.on_surface
                    };
                    column()
                        .key(time)
                        .width(0.)
                        .grow(1.)
                        .align(Align::Center)
                        .padding_y(14.)
                        .gap(9.)
                        .radius(28.)
                        .background(if now {
                            p.primary_container
                        } else {
                            p.surface_container
                        })
                        .show(ui, |ui| {
                            LabelMedium.text(time).color(fg).show(ui);
                            icon(asset).size(24., 24.).color(fg).show(ui);
                            TitleMedium.text(self.temp(temp + delta)).color(fg).show(ui);
                        });
                }
            });
            if m3::button("Weather details")
                .variant(m3::ButtonVariant::Tonal)
                .icon(&WIND)
                .show(ui)
                .clicked()
            {
                self.panels.details = true;
                ui.request_rebuild();
            }
            return;
        }
        column()
            .width_full()
            .radius(24.)
            .background(p.surface_container)
            .padding(16.)
            .gap(16.)
            .show(ui, |ui| {
                for (day, delta, asset) in [
                    ("Tuesday", 1, &CLOUD),
                    ("Wednesday", -2, &CLOUD_RAIN),
                    ("Thursday", -4, &CLOUD_LIGHTNING),
                    ("Friday", -1, &CLOUD_SUN),
                    ("Saturday", 2, &SUN),
                ] {
                    row()
                        .key(day)
                        .width_full()
                        .align(Align::Center)
                        .gap(14.)
                        .show(ui, |ui| {
                            BodyLarge.text(day).color(p.on_surface).show(ui);
                            spacer().show(ui);
                            icon(asset).size(22., 22.).color(p.primary).show(ui);
                            BodyLarge
                                .text(self.temp(temp + delta - 8))
                                .color(p.on_surface_variant)
                                .show(ui);
                            TitleMedium
                                .text(self.temp(temp + delta))
                                .color(p.on_surface)
                                .show(ui);
                        });
                }
            });
    }

    #[component]
    fn places(&mut self, ui: &mut Ui, p: Palette) {
        m3::search_bar("Search cities", &mut self.filter, &SEARCH).show(ui);
        let filter = self.filter.trim().to_lowercase();
        let mut matches = 0;
        for (i, (name, condition, temp, asset)) in CITIES.into_iter().enumerate() {
            if !name.to_lowercase().contains(&filter) {
                continue;
            }
            matches += 1;
            let selected = i == self.city;
            let bg = if selected {
                p.primary_container
            } else {
                p.surface_container
            };
            let fg = if selected {
                p.on_primary_container
            } else {
                p.on_surface
            };
            if button_base(name)
                .key(name)
                .selected(selected)
                .width_full()
                .height(92.)
                .padding_x(20.)
                .gap(16.)
                .align(Align::Center)
                .radius(24.)
                .background(bg)
                .pressed_background(p.surface_highest)
                .show_children(ui, |ui| {
                    icon(asset).size(32., 32.).color(fg).show(ui);
                    column().gap(4.).show(ui, |ui| {
                        TitleMedium.text(name).color(fg).show(ui);
                        BodyMedium.text(condition).color(fg).show(ui);
                    });
                    spacer().show(ui);
                    if selected {
                        icon(&CHECK).size(18., 18.).color(fg).show(ui);
                    }
                    HeadlineMedium.text(self.temp(temp)).color(fg).show(ui);
                })
                .clicked()
            {
                self.filter.clear();
                self.city = i;
                self.page = 0;
                ui.request_rebuild();
            }
        }
        if matches == 0 {
            BodyLarge
                .text("No matching cities")
                .color(p.on_surface_variant)
                .show(ui);
        }
    }

    #[component]
    fn settings(&mut self, ui: &mut Ui, p: Palette) {
        m3::card().show(ui, |ui| {
            TitleMedium.text("Display").color(p.primary).show(ui);
            m3::switch("Dark theme", &mut self.dark).show(ui);
            m3::switch("Hide weather details", &mut self.hide_details).show(ui);
        });
        m3::card().show(ui, |ui| {
            row().gap(8.).align(Align::Center).show(ui, |ui| {
                icon(&THERMOMETER).size(20., 20.).color(p.primary).show(ui);
                TitleMedium.text("Temperature").color(p.primary).show(ui);
            });
            m3::radio_group(
                "Temperature",
                &mut self.unit,
                &["Celsius (°C)", "Fahrenheit (°F)"],
            )
            .show(ui);
        });
        if m3::button("Reset preferences")
            .variant(m3::ButtonVariant::Outlined)
            .show(ui)
            .clicked()
        {
            self.panels.reset = true;
            ui.request_rebuild();
        }
        BodyMedium
            .text("Plico Weather · Offline sample data")
            .color(p.on_surface_variant)
            .show(ui);
    }
}

impl TreeView for Weather {
    fn on_unhandled_key(
        &mut self,
        event: &plico_renderer::KeyEvent,
        _: std::time::Duration,
    ) -> bool {
        if self.page != 0
            && event.phase == plico_renderer::KeyPhase::Down
            && event.key == "BrowserBack"
        {
            self.page = 0;
            return true;
        }
        false
    }
    fn theme(&self) -> Theme {
        self.colors.palette(self.dark).theme
    }
    #[component]
    fn show(&mut self, ui: &mut Ui) {
        let p = self.colors.palette(self.dark);
        p.provide(ui, |ui| {
            column().size_full().background(p.surface).show(ui, |ui| {
                self.header(ui);
                scroll()
                    .key(self.page)
                    .width_full()
                    .grow(1.)
                    .min_height(0.)
                    .show(ui, |ui| {
                        column()
                            .width_full()
                            .padding_x(16.)
                            .padding_bottom(20.)
                            .gap(16.)
                            .show(ui, |ui| match self.page {
                                0 => self.today(ui, p),
                                1 => self.places(ui, p),
                                _ => self.settings(ui, p),
                            });
                    });
                m3::navigation_bar(&mut self.page, &PAGES).show(ui);
                self.overlays(ui, p);
            });
        });
    }
}

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
fn android_main(app: plico_android::AndroidApp) {
    plico_android::run(
        app,
        TreeSource::with_clock(Weather::default(), plico::SystemClock::default()),
    )
    .expect("run weather");
}

#[cfg(test)]
mod tests;
