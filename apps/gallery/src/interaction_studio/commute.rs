//! Route estimates and the line that changes from driving to walking and back.

use std::time::Duration;

use plico::drawing::{Drawing, Rect, Shape};
use plico_tree::{
    prelude::*,
    widgets::interaction::{interaction_card, sliding_segments},
};

use super::{beat, caption, heading};

const TRANSPORT: &[&str] = &["Drive", "Transit", "Walk", "Bike"];
const MINUTES: [&str; 4] = ["19", "16", "49", "15"];
const ARRIVAL: [&str; 4] = ["8:59 AM", "8:56 AM", "9:29 AM", "8:55 AM"];
const ROUTES: [&str; 4] = [
    "via Mission St · 2.6 mi",
    "via Howard St · 2.6 mi",
    "via Valencia St · 2.4 mi",
    "via Valencia St · 2.5 mi",
];
const DETAILS: [&str; 4] = [
    "Light traffic",
    "Usual traffic",
    "Mostly flat",
    "Bike lane most of the way",
];
const WALK_TAB: f32 = 0.22;
const BIKE_TAB: f32 = 1.64;
const WALK_START: f32 = 0.81;
const BIKE_START: f32 = 1.56;
const WALK_WIPE: f32 = 0.817;
const BIKE_WIPE: f32 = 1.57;

#[derive(Default)]
pub(super) struct Commute {
    mode: usize,
}

impl Commute {
    #[component]
    #[rustfmt::skip]
    pub(super) fn show(&mut self, ui: &mut Ui<'_>, phase: Option<f32>) {
        let reduced = ui.display_preferences().reduce_motion;
        let duration = Animation::tween(Duration::from_millis(230), Easing::EaseOut);
        let mut highlighted = phase.map_or(self.mode, |p| {
            if p < WALK_TAB {
                0
            } else if p < BIKE_TAB { 2 } else { 3 }
        });
        let estimate = phase.map_or(self.mode, |p| {
            if p < WALK_START {
                1
            } else if p < BIKE_START { 2 } else { 3 }
        });
        let active_tab = if let Some(p) = phase {
            if reduced { highlighted as f32 } else { recording_tab_position(p) }
        } else {
            ui.animate_to(highlighted as f32, duration)
        };
        let solid = match phase {
            Some(p) if !reduced && p >= BIKE_WIPE => [0., route_wipe(p, BIKE_WIPE, 0.51, 4.9)],
            Some(p) if !reduced => [route_wipe(p, WALK_WIPE, 0.37, 3.2), 1.],
            Some(_) if estimate == 2 => [1., 1.],
            Some(_) => [0., 1.],
            None => [
                ui.animate_to_keyed("walking route", f32::from(estimate == 2), duration),
                1.,
            ],
        };
        let fastest = if let Some(p) = phase {
            if reduced { f32::from(estimate == 3) } else { beat(p, BIKE_START + 0.085, 0.14) }
        } else {
            ui.animate_to_keyed("bike badge", f32::from(estimate == 3), duration)
        };
        let number = Animation::tween(Duration::from_millis(250), Easing::cubic_bezier(0.25, 0.12, 0.34, 1.));
        let time = Animation::tween(Duration::from_millis(152), Easing::EaseOut);
        interaction_card(452.).height(336.).justify(Justify::SpaceBetween).show(ui, |ui| {
            row().width_full().align(Align::Center).show(ui, |ui| {
                column().grow(1.).gap(4.).show(ui, |ui| {
                    heading("Work").show(ui);
                    caption("535 Mission St").show(ui);
                });
                caption("Leave now").show(ui);
            });
            column().width_full().padding_x(8.).translate(0., 6.).show(ui, |ui| {
                sliding_segments(
                    ui,
                    &mut highlighted,
                    TRANSPORT,
                    active_tab,
                    43.,
                    &[
                        crate::icons::CAR_FRONT,
                        crate::icons::TRAM_FRONT,
                        crate::icons::PERSON_STANDING,
                        crate::icons::BIKE,
                    ],
                );
            });
            row().width_full().height(70.).align(Align::End).gap(7.).show(ui, |ui| {
                numeric_text(MINUTES[estimate], estimate != 2).font_size(64.).weight(400).animation(number)
                    .travel(0.30).show(ui);
                row().grow(1.).height(24.).gap(9.).align(Align::Center).show(ui, |ui| {
                    caption("min").show(ui);
                    if fastest > 0.005 {
                        column().height(20.).padding_x(7.).radius(5.).opacity(fastest)
                            .translate(3. * (1. - fastest), 0.).justify(Justify::Center)
                            .background(Color::Rgba(0x7ca2ef30)).show(ui, |ui| {
                                text("Fastest").font_size(10.).color(Color::Literal(0x385fa7)).show(ui);
                            });
                    }
                });
                column().gap(4.).align(Align::End).show(ui, |ui| {
                    caption("Arrive").show(ui);
                    numeric_text(ARRIVAL[estimate], estimate != 2).font_size(18.).weight(620).animation(time)
                        .stagger_digits(Duration::from_millis(48)).travel(0.39).show(ui);
                });
            });
            canvas(solid, travel_line).width_full().height(26.).show(ui);
            column().width_full().height(20.).position(Position::Relative).show(ui, |ui| {
                for index in 0..TRANSPORT.len() {
                    let active = estimate == index;
                    let opacity = match phase.filter(|_| !reduced) {
                        Some(p) => match index {
                            1 => 1. - beat(p, WALK_START, 0.12),
                            2 => {
                                beat(p, WALK_START + 0.10, 0.14)
                                    * (1. - beat(p, BIKE_START, 0.10))
                            }
                            3 => beat(p, BIKE_START + 0.09, 0.13),
                            _ => 0.,
                        },
                        None => ui.animate_to_keyed(("route caption", index), f32::from(active), number),
                    };
                    if active || opacity > 0.005 {
                        row().key(index).absolute(0., 0.).width_full().height_full().gap(5.).opacity(opacity)
                            .show(ui, |ui| {
                                let route = text(ROUTES[index]).font_size(12.).grow(1.);
                                let detail = caption(DETAILS[index]);
                                if active {
                                    route.show(ui);
                                    detail.show(ui);
                                } else {
                                    route.semantic_hidden().show(ui);
                                    detail.semantic_hidden().show(ui);
                                }
                            });
                    }
                }
            });
        });
        if phase.is_none() && self.mode != highlighted {
            self.mode = highlighted;
            ui.request_rebuild();
        }
    }
}

fn recording_tab_position(phase: f32) -> f32 {
    let walk = Easing::cubic_bezier(0.38, 0.025, 0.43, 1.);
    let bike = Easing::cubic_bezier(0.27, 0.10, 0.20, 1.);
    (2. * walk.sample(f64::from(phase + 0.093) / 0.639)
        + bike.sample(f64::from(phase - 1.562) / 0.30)) as f32
}

fn route_wipe(phase: f32, start: f32, duration: f32, power: f32) -> f32 {
    let fraction = ((phase - start) / duration).clamp(0., 1.);
    1. - (1. - fraction).powf(power)
}

fn travel_line([start, end]: &[f32; 2], frame: CanvasFrame, drawing: &mut Drawing) -> bool {
    let width = f64::from(frame.size.width);
    let y = f64::from(frame.size.height) * 0.5;
    let inset = 13_f64.min(width / 4.);
    let left = inset + 13.;
    let right = width - left;
    if right <= left {
        return false;
    }
    let span = right - left;
    let color = Color::Literal(0x3569ce);
    for x in (left as usize..right as usize).step_by(6) {
        let x = x as f64;
        drawing.fill(
            Rect::new(x, y - 1.0, (x + 2.5).min(right), y + 1.0).to_path(0.1),
            color,
        );
    }
    if end > start {
        let from = left + f64::from(*start) * span;
        let to = left + f64::from(*end) * span;
        drawing.fill(
            Rect::new(from, y - 1.6, to, y + 1.6)
                .to_rounded_rect(1.6)
                .to_path(0.1),
            color,
        );
    }
    let start = Rect::new(inset + 2., y - 4.5, inset + 11., y + 4.5)
        .to_rounded_rect(4.5)
        .to_path(0.1);
    drawing.stroke(start, Color::Foreground, 2.);
    drawing.fill(
        Rect::new(width - inset - 10., y - 5., width - inset, y + 5.)
            .to_rounded_rect(5.)
            .to_path(0.1),
        Color::Foreground,
    );
    false
}
