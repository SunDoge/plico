//! A forecast scrubber. One selected hour drives the sky, temperature and chart.

use std::time::Duration;

use plico::drawing::{BezPath, Drawing, Rect};
use plico_tree::prelude::*;

use super::weather_timing;

const WHITE: Color = Color::Literal(0xffffff);
const TEMPS: &[(f32, f32)] = &[
    (0., 4.),
    (4.5, 3.),
    (6.1, 3.),
    (7.5, 4.),
    (9.3, 5.),
    (11.2, 8.),
    (13.2, 10.),
    (15., 11.),
    (16.8, 10.),
    (18.5, 9.),
    (22., 6.),
    (24., 5.),
];
const GRAPH_HEIGHT: f32 = 88.;

pub(super) struct Weather {
    hour: f64,
    roll_down: bool,
    last_temperature: Option<i32>,
}

impl Default for Weather {
    fn default() -> Self {
        Self {
            hour: 8.,
            roll_down: false,
            last_temperature: None,
        }
    }
}

impl Weather {
    #[component]
    #[rustfmt::skip]
    pub(super) fn show(&mut self, ui: &mut Ui<'_>, phase: Option<f32>, presentation: bool) {
        let mut hour = self.hour;
        let recorded = phase.map(|age| {
            ui.timeline(
                TimelineOptions {
                    duration: Some(weather_timing::LENGTH),
                    seek: Some(Duration::from_secs_f32(age.max(0.))),
                    ..Default::default()
                },
                |_, timeline| weather_timing::sample(timeline),
            )
        });
        let time = recorded.as_ref().map_or(hour as f32, |pose| pose.hour);
        let minutes = (time * 6.).round() as u32 * 10;
        let temperature = recorded.as_ref().map_or_else(|| sample(TEMPS, time).round() as i32,
            |pose| pose.temperature.1);
        if recorded.is_none() && self.last_temperature != Some(temperature) {
            self.roll_down = self.last_temperature.is_some_and(|previous| temperature < previous);
            self.last_temperature = Some(temperature);
        }
        let height = if presentation { ui.viewport_size()[1] } else { 520. };
        let daylight = ((time - 6.) / 3.).clamp(0., 1.) * ((18.5 - time) / 3.).clamp(0., 1.);
        column().width_full().max_width(393.).height(height).radius(if presentation { 0. } else { 8. }).clip(true)
            .position(Position::Relative).background(Color::Literal(0x23314c)).elevation(Elevation::FLOATING)
            .show(ui, |ui| {
                #[cfg(not(target_arch = "wasm32"))]
                let _ = shader(&plico::shader_asset!(
                "../../assets/shaders/interaction/weather.wgsl"
            )).absolute(0., 0.).size_full().values(&[time]).show(ui);
                #[cfg(target_arch = "wasm32")]
                column().absolute(0., 0.).size_full()
                    .background(if daylight > 0.35 { Color::Literal(0x6184b1) } else { Color::Literal(0x23314c) })
                    .show(ui, |_| {});

                column().size_full().padding_x(27.).padding_top(0.).padding_bottom(2.).gap(5.).show(ui, |ui| {
                    column().gap(1.).translate(0., -4.).show(ui, |ui| {
                        text("Seoul").font_size(23.).weight(620).color(WHITE).show(ui);
                        text("Thursday, Nov 12").font_size(15.).color(WHITE).opacity(0.79).show(ui);
                    });
                    column().width_full().height(135.).clip(true).justify(Justify::Center).show(ui, |ui| {
                        column().width_full().translate(0., -13.).show(ui, |ui| {
                            let value = format!("{temperature}°");
                            if let Some(pose) = &recorded {
                                let (previous, current, progress) = pose.temperature;
                                numeric_text(&value, current < previous).font_size(117.).weight(280)
                                    .travel(0.30).color(WHITE).at_progress(&format!("{previous}°"), progress)
                                    .show(ui);
                            } else {
                                numeric_text(&value, self.roll_down).font_size(117.).weight(280).travel(0.30)
                                    .color(WHITE).show(ui);
                            }
                        });
                    });
                    let condition = recorded.as_ref().map_or_else(
                        || {
                            let label = if time < 5.8 {
                                "Cloudy"
                            } else if time < 9.4 { "Partly cloudy" } else { "Windy" };
                            (label, label, 1.)
                        },
                        |pose| pose.condition,
                    );
                    component_view(|ui| forecast_condition(ui, condition)).show(ui);
                    spacer().grow(1.).show(ui);
                    component_view(|ui| {
                        graph(ui, time, minutes, &mut hour, presentation && phase.is_some())
                    }).show(ui);
                    component_view(|ui| week(ui, daylight)).show(ui);
                });
            });
        if phase.is_none() && self.hour != hour {
            self.hour = hour;
            ui.request_rebuild();
        }
    }
}

#[component]
#[rustfmt::skip]
fn forecast_condition(ui: &mut Ui<'_>, (previous, current, progress): (&str, &str, f32)) {
    // Inline label advances in the fixed forecast design at 17 px.
    let label_advance = |label| match label {
        "Partly cloudy" => 117.,
        "Cloudy" => 53.,
        _ => 49.,
    };
    let progress = if previous == current { 1. } else { progress };
    let from = label_advance(previous);
    let high_low_x = from + (label_advance(current) - from) * progress + 10.;
    column().width_full().height(22.).position(Position::Relative).show(ui, |ui| {
        if progress < 1. {
            row().absolute(0., 0.).height_full().align(Align::Center).show(ui, |ui| {
                text(previous).font_size(17.).weight(570).color(WHITE).opacity((1. - 2. * progress).max(0.))
                    .semantic_hidden().show(ui);
            });
        }
        row().height_full().align(Align::Center).show(ui, |ui| {
            text(current).font_size(17.).weight(570).color(WHITE).opacity((2. * progress - 1.).max(0.)).show(ui);
        });
        row().absolute(high_low_x, 0.).height_full().align(Align::Center).show(ui, |ui| {
            text("H: 11°  L: 3°").font_size(15.).color(WHITE).opacity(0.76).show(ui);
        });
    });
}

#[component]
#[rustfmt::skip]
fn graph(ui: &mut Ui<'_>, time: f32, minutes: u32, hour: &mut f64, pointer: bool) {
    let center = time / 24.;
    let marker = curve_y(time) * GRAPH_HEIGHT;
    column().width_full().height(107.).position(Position::Relative).show(ui, |ui| {
        canvas(time, forecast_line).width_full().height(GRAPH_HEIGHT).show(ui);
        column().absolute(
            Length::Percent((center * 100. - 9.3).clamp(0., 81.4)),
            (marker - 37.).max(0.),
        ).width(62.).height(24.).radius(12.).background(Color::Rgba(0x10162391)).align(Align::Center)
            .justify(Justify::Center).show(ui, |ui| {
                fmt!("{:02}:{:02}", minutes / 60, minutes % 60).font_size(13.).weight(640).color(WHITE).show(ui);
            });
        row().absolute(0., GRAPH_HEIGHT - 6.).width_full().justify(Justify::SpaceBetween).show(ui, |ui| {
            for label in ["00", "06", "12", "18", "24"] {
                text(label).key(label).font_size(12.).color(WHITE).opacity(0.62).show(ui);
            }
        });
        if pointer && !ui.display_preferences().reduce_motion {
            super::cursor::at(ui, Length::Percent((center * 100. + 0.8).min(96.)), marker + 2.);
        }
        slider("Forecast hour", hour, 0. ..=24.).step(1. / 6.).channel_inset(0.).unstyled().absolute(0., 0.)
            .size_full().opacity(0.).show(ui);
    });
}

#[component]
#[rustfmt::skip]
fn week(ui: &mut Ui<'_>, daylight: f32) {
    column().width_full().height(122.).radius(22.).clip(true).position(Position::Relative).show(ui, |ui| {
        let _ = backdrop_blur(BackdropBlur {
            radius: 6.,
            tint: WHITE,
            tint_opacity: 0.12 + 0.06 * daylight,
        }).absolute(0., 0.).size_full().show(ui);
        row().size_full().gap(3.).padding(3.).show(ui, |ui| {
            for (i, (day, symbol, high, low)) in [
                ("Mon", "☀", "15°", "6°"),
                ("Tue", "☀", "13°", "5°"),
                ("Wed", "☁", "9°", "4°"),
                ("Thu", "☼", "11°", "3°"),
                ("Fri", "☀", "14°", "5°"),
            ].into_iter().enumerate()
            {
                column().key(day).width(0.).grow(1.).height_full().align(Align::Center).justify(Justify::Center)
                    .gap(4.).radius(16.)
                    .background(if i == 3 { Color::Rgba(0xffffff34) } else { Color::Rgba(0xffffff02) })
                    .show(ui, |ui| {
                        text(day).font_size(12.).color(WHITE).opacity(0.86).show(ui);
                        text(symbol).font_size(18.).color(if i == 2 { WHITE } else { Color::Literal(0xffdf99) })
                            .show(ui);
                        text(high).font_size(16.).weight(650).color(WHITE).show(ui);
                        text(low).font_size(12.).color(WHITE).opacity(0.69).show(ui);
                    });
            }
        });
    });
}

fn forecast_line(hour: &f32, frame: CanvasFrame, drawing: &mut Drawing) -> bool {
    let width = f64::from(frame.size.width);
    let height = f64::from(frame.size.height);
    let mut line = BezPath::new();
    for i in 0..=48 {
        let point = (
            width * i as f64 / 48.,
            height * f64::from(curve_y(i as f32 * 0.5)),
        );
        if i == 0 {
            line.move_to(point);
        } else {
            line.line_to(point);
        }
    }
    drawing.stroke(line, WHITE, 1.7);
    let x = (f64::from(*hour) * width / 24.).clamp(4., (width - 4.).max(4.));
    let y = height * f64::from(curve_y(*hour));
    let mut marker = BezPath::new();
    marker.move_to((x, 0.));
    marker.line_to((x, height));
    drawing.stroke(marker, Color::Rgba(0xe7f0ff66), 0.85);
    for (radius, color) in [(6.8, Color::Rgba(0xffffff40)), (4.7, WHITE)] {
        let dot = Rect::new(x - radius, y - radius, x + radius, y + radius);
        drawing.fill_rounded_rect(dot.to_rounded_rect(radius), color);
    }
    false
}

/// A continuous curve with a morning trough and a broad afternoon maximum.
fn curve_y(hour: f32) -> f32 {
    let morning = (-((hour - 5.) / 4.5).powi(2)).exp();
    let afternoon = (-((hour - 14.7) / 4.5).powi(2)).exp();
    0.51 + 0.07 * morning - 0.27 * afternoon
}

fn sample(samples: &[(f32, f32)], value: f32) -> f32 {
    for pair in samples.windows(2) {
        let [(start, from), (end, to)] = pair else {
            continue;
        };
        if value <= *end {
            return from + (to - from) * ((value - start) / (end - start)).clamp(0., 1.);
        }
    }
    samples.last().map_or(0., |(_, sample)| *sample)
}
