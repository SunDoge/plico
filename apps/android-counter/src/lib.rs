#![cfg(target_os = "android")]

use std::time::Duration;

use plico_renderer::platform::{EffectPayload, EffectQueue, EffectRequest};
use plico_tree::{prelude::*, widgets::calendar_with_week_start};

#[derive(Default)]
struct Counter {
    effects: EffectQueue,
    count: u32,
    page: usize,
    effect: usize,
    intensity: f64,
    paused: bool,
    dark: bool,
    show_calendar: bool,
    calendar: Calendar,
    level: f64,
    note: String,
    increment_at: Option<Duration>,
}

struct Calendar {
    year: i32,
    month: u8,
    selected: (i32, u8, u8),
}

impl Default for Calendar {
    fn default() -> Self {
        Self {
            year: 2026,
            month: 11,
            selected: (2026, 11, 18),
        }
    }
}

impl Counter {
    #[track_caller]
    #[rustfmt::skip]
    fn show_shaders(&mut self, ui: &mut Ui<'_>) {
        segmented(ui, &mut self.effect, &["Orb", "Wave", "Edge"]);
        let asset = match self.effect {
            0 => plico::shader_asset!("../../gallery/assets/shaders/orb.wgsl"),
            1 => plico::effects::voice_wave(),
            _ => plico::effects::edge_light(),
        };
        column().width_full().height(280.).radius(20.).clip(true).background(Color::Literal(0x090b14))
            .justify(Justify::Center).align(Align::Center).position(Position::Relative).show(ui, |ui| {
                if self.effect == 2 {
                    text("Edge light").color(Color::Literal(0xffffff)).font_size(24.).show(ui);
                }
                shader(&asset).absolute(0., 0.).size_full().values(&[self.intensity as f32, 0.1]).animated(true)
                    .paused(self.paused).show(ui).expect("the bundled shader must validate");
            });
        text("Intensity").show(ui);
        slider("Intensity", &mut self.intensity, 0.0..=1.0).width_full().show(ui);
        if button(if self.paused { "Play" } else { "Pause" }).show(ui).clicked() {
            self.paused = !self.paused;
        }
    }

    #[track_caller]
    #[rustfmt::skip]
    fn show_components(&mut self, ui: &mut Ui<'_>) {
        switch("Dark appearance", &mut self.dark).show(ui);
        slider("Progress", &mut self.level, 0.0..=100.0).step(1.).width_full().show(ui);
        progress(ui, "Completion", self.level as f32 / 100.);
        divider().show(ui);
        checkbox("Show calendar", &mut self.show_calendar).show(ui);
        if self.show_calendar {
            let calendar = &mut self.calendar;
            let (year, month, day) = calendar.selected;
            let mut selected_day =
                ((year, month) == (calendar.year, calendar.month)).then_some(day);
            column().align(Align::Center).show(ui, |ui| {
                if calendar_with_week_start(ui, &mut calendar.year, &mut calendar.month, &mut selected_day,
                    plico::WeekStart::Monday) && let Some(day) = selected_day
                {
                    calendar.selected = (calendar.year, calendar.month, day);
                }
            });
        }
    }

    #[track_caller]
    #[rustfmt::skip]
    fn show_counter(&mut self, ui: &mut Ui<'_>) {
        fmt!("Count: {}", self.count).show(ui);
        if button("Increment").show(ui).clicked() {
            self.count += 1;
        }
        text_input("Note", &mut self.note).placeholder("Type a note").width_full().height(36.).show(ui);
        fmt!("Note: {}", self.note).show(ui);
        slider("Level", &mut self.level, 0.0..=100.0).step(1.).width_full().show(ui);
        fmt!("Level: {}", self.level).show(ui);
        if button("Increment in 2 seconds").show(ui).clicked() {
            let deadline = ui.now() + Duration::from_secs(2);
            self.increment_at = Some(deadline);
            ui.request_rebuild_at(deadline);
        }
        if button("Open Plico on GitHub").show(ui).clicked() {
            self.effects.push(EffectPayload::OpenUrl {
                url: "https://github.com/SunDoge/plico".into(),
            });
        }
        column().position(Position::Relative).width_full().height(24.).show(ui, |ui| {
            shader(&plico::shader_asset!("color_bands.wgsl")).size_full().show(ui)
                .expect("the bundled shader must validate");
            shader(&plico::shader_asset!("backdrop_channels.wgsl").read_backdrop()).absolute(0., 12.).width_full()
                .height(12.).show(ui).expect("the bundled backdrop shader must validate");
        });
        shader(&plico::effects::fluid_dots()).width_full().height(96.).animated(true).show(ui)
            .expect("the bundled shader must validate");
    }
}

impl TreeView for Counter {
    fn take_effect(&mut self) -> Option<EffectRequest> {
        self.effects.pop()
    }

    fn theme(&self) -> Theme {
        if self.dark {
            Theme::dark()
        } else {
            Theme::light()
        }
    }

    #[rustfmt::skip]
    fn show(&mut self, ui: &mut Ui<'_>) {
        if let Some(deadline) = self.increment_at {
            if ui.now() >= deadline {
                self.increment_at = None;
                self.count += 1;
            } else {
                ui.request_rebuild_at(deadline);
            }
        }
        column().padding(24.).gap(12.).show(ui, |ui| {
            segmented(ui, &mut self.page, &["Counter", "Components", "Shaders"]);
            match self.page {
                2 => self.show_shaders(ui),
                1 => self.show_components(ui),
                _ => self.show_counter(ui),
            }
        });
    }
}

#[unsafe(no_mangle)]
fn android_main(app: plico_android::AndroidApp) {
    let counter = Counter {
        show_calendar: true,
        intensity: 0.8,
        ..Default::default()
    };
    plico_android::run(
        app,
        TreeSource::with_clock(counter, plico::SystemClock::default()),
    )
    .expect("run Plico counter");
}
