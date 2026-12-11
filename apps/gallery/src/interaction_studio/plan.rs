//! A subscription pause preview driven by one selection and confirmation pose.

use std::time::Duration;

use plico::drawing::{Drawing, Rect, Shape};
use plico_tree::{
    prelude::*,
    widgets::interaction::{interaction_card, sliding_segments},
};

use super::{action, caption, heading};

const LABELS: &[&str] = &["1 month", "2 months", "3 months"];
const DATES: &[&str] = &["Jan 14,", "Feb 14,", "Mar 14,"];
const GREEN: Color = Color::Literal(0x13835f);
const LENGTH: Duration = Duration::from_millis(2083);

#[derive(Default)]
pub(super) struct Plan {
    month: usize,
    previous: usize,
    paused: bool,
}

#[derive(Clone, Copy)]
struct Pose {
    month: usize,
    previous: usize,
    indicator: f32,
    change: f32,
    paused: bool,
    collapse: f32,
}

impl Plan {
    #[component]
    #[rustfmt::skip]
    pub(super) fn show(&mut self, ui: &mut Ui<'_>, phase: Option<f32>) {
        let reduced = ui.display_preferences().reduce_motion;
        let pose = if let Some(phase) = phase {
            ui.timeline(
                TimelineOptions {
                    duration: Some(LENGTH),
                    seek: Some(Duration::from_secs_f32(phase.max(0.))),
                    ..Default::default()
                },
                |_, timeline| recorded(timeline, reduced),
            )
        } else {
            self.interactive_pose(ui)
        };
        let mut month = pose.month;
        let mut paused = pose.paused;
        interaction_card(424.).height(470. - 65. * pose.collapse).padding(0.).clip(true).position(Position::Relative)
            .show(ui, |ui| {
                row().absolute(0., 24.).width_full().padding_x(24.).align(Align::Start).show(ui, |ui| {
                    column().grow(1.).gap(4.).show(ui, |ui| {
                        heading("Pro plan").show(ui);
                        caption("$12/month · Visa 4242").show(ui);
                    });
                    component_view(|ui| status(ui, pose)).show(ui);
                });
                column().absolute(0., 102.).width_full().padding_x(24.).gap(7.).show(ui, |ui| {
                    let caption = if paused { "Next charge" } else { "Next charge after pause" };
                    row().translate(0., 5. * pose.collapse).show(ui, |ui| {
                        text(caption).font_size(15.).color(Color::Muted).show(ui);
                    });
                    component_view(|ui| date(ui, pose)).show(ui);
                });
                if pose.collapse < 0.999 {
                    column().absolute(0., 201.).width_full().height(43. * (1. - pose.collapse)).padding_x(24.)
                        .clip(true).opacity(1. - pose.collapse).show(ui, |ui| {
                            sliding_segments(ui, &mut month, LABELS, pose.indicator, 43., &[]);
                        });
                }
                column().absolute(0., 265. - 57. * pose.collapse).width_full().padding_x(24.).show(ui, |ui| {
                    component_view(|ui| calendar(ui, pose.indicator)).show(ui);
                });
                row().absolute(0., 354. - 66. * pose.collapse).width_full().padding_x(24.).show(ui, |ui| {
                    let amount = format!("You won’t be charged ${}", 12 * (pose.month + 1));
                    let previous =
                        format!("You won’t be charged ${}", 12 * (pose.previous + 1));
                    numeric_text(&amount, pose.month < pose.previous).at_progress(&previous, pose.change)
                        .font_size(13.).color(Color::Muted).travel(0.20).show(ui);
                });
                row().absolute(0., 390. - 65. * pose.collapse).width_full().padding_x(24.)
                    .gap(6. * (1. - pose.collapse)).show(ui, |ui| {
                        if component_view(|ui| footer(ui, pose)).show(ui) {
                            paused = !paused;
                        }
                    });
            });
        if phase.is_none() {
            if month != self.month {
                self.previous = self.month;
                self.month = month;
                ui.request_rebuild();
            }
            if paused != self.paused {
                self.paused = paused;
                ui.request_rebuild();
            }
        }
    }

    fn interactive_pose(&self, ui: &mut Ui<'_>) -> Pose {
        let indicator = ui.animate_to_keyed(
            "selected pause month",
            self.month as f32,
            Animation::tween(Duration::from_millis(265), Easing::EaseOut),
        );
        let span = self.month as f32 - self.previous as f32;
        let change = if span == 0. {
            1.
        } else {
            ((indicator - self.previous as f32) / span).clamp(0., 1.)
        };
        let collapse = ui.animate_to_keyed(
            "pause card collapse",
            f32::from(self.paused),
            Animation::tween(Duration::from_millis(314), collapse_curve()),
        );
        Pose {
            month: self.month,
            previous: self.previous,
            indicator,
            change,
            paused: self.paused,
            collapse,
        }
    }
}

fn collapse_curve() -> Easing {
    Easing::cubic_bezier(0.064, 0.30, 0.279, 1.)
}

fn recorded(timeline: &mut plico::TimelinePass<'_>, reduced: bool) -> Pose {
    let ms = Duration::from_millis;
    let time = timeline.time();
    let (month, previous, indicator_start, start) = if time < ms(700) {
        (0, 2, 1.54, 0)
    } else {
        (1, 0, 0., 700)
    };
    let indicator_curve = if month == 0 {
        Easing::cubic_bezier(0.439, 0.579, 0.239, 0.949)
    } else {
        Easing::cubic_bezier(0.36, 0.04, 0.30, 0.97)
    };
    let indicator = timeline.tween_at(
        Tween::new(indicator_start, month as f32, ms(250)).easing(indicator_curve),
        at_time(ms(start)),
    );
    let change = timeline.tween_at(
        Tween::new(if month == 0 { 0.15 } else { 0. }, 1., ms(162))
            .easing(Easing::cubic_bezier(0.28, 0.16, 0.23, 1.)),
        at_time(ms(start)),
    );
    let paused = time >= ms(1675);
    let collapse = timeline.tween_at(
        Tween::new(0., 1., ms(314)).easing(collapse_curve()),
        at_time(ms(1675)),
    );
    Pose {
        month,
        previous,
        indicator: if reduced { month as f32 } else { indicator },
        change: if reduced { 1. } else { change },
        paused,
        collapse: if reduced { f32::from(paused) } else { collapse },
    }
}

#[component]
#[rustfmt::skip]
fn date(ui: &mut Ui<'_>, pose: Pose) {
    row().width_full().height(48.).align(Align::Center).gap(4.).show(ui, |ui| {
        column().width(132.).height_full().clip(true).justify(Justify::Center).show(ui, |ui| {
            numeric_text(DATES[pose.month], pose.month < pose.previous)
                .at_progress(DATES[pose.previous], pose.change).font_size(37.).weight(675).travel(0.20)
                .show(ui);
        });
        text("2027").font_size(37.).weight(590).color(Color::Muted).opacity(0.66).show(ui);
        spacer().grow(1.).show(ui);
        text("$12.00").font_size(17.).color(Color::Muted).show(ui);
    });
}

#[component]
#[rustfmt::skip]
fn calendar(ui: &mut Ui<'_>, position: f32) {
    const GAP: f32 = 4.;
    let highlight = position + 1.;
    column().width(Length::Percent(98.)).height(63.).position(Position::Relative).show(ui, |ui| {
        row().size_full().gap(GAP).show(ui, |ui| {
            for (i, month) in ["Dec", "Jan", "Feb", "Mar", "Apr", "May"].into_iter().enumerate()
            {
                let active = (highlight - i as f32).abs() < 0.5;
                let past = i as f32 + 0.55 < highlight;
                column().key(i).width(0.).grow(1.).height_full().radius(8.).gap(4.).background(Color::Surface)
                    .opacity(if past { 0.45 } else { 1. }).justify(Justify::Center).align(Align::Center)
                    .show(ui, |ui| {
                        text(month).font_size(13.).color(if active { GREEN } else { Color::Foreground }).show(ui);
                        text("$12").font_size(11.).color(if active { GREEN } else { Color::Muted }).show(ui);
                    });
            }
        });
        canvas(highlight, calendar_outline).absolute(0., 0.).size_full().show(ui);
    });
}

fn calendar_outline(highlight: &f32, frame: CanvasFrame, draw: &mut Drawing) -> bool {
    let width = ((f64::from(frame.size.width) - 20.) / 6.).max(1.);
    let x = f64::from(*highlight) * (width + 4.);
    let bounds = Rect::new(
        x + 0.5,
        0.5,
        x + width - 0.5,
        f64::from(frame.size.height) - 0.5,
    );
    draw.stroke(bounds.to_rounded_rect(8.).to_path(0.1), GREEN, 1.5);
    false
}

#[component]
#[rustfmt::skip]
fn status(ui: &mut Ui<'_>, pose: Pose) {
    let alpha = pose.collapse;
    let until = ["until Jan 14", "until Feb 14", "until Mar 14"][pose.month];
    column().width(92. + 86. * alpha).height(29.).radius(14.).position(Position::Relative)
        .background(mix(0xe1f2e9, 0xf0f0ed, alpha)).show(ui, |ui| {
            if alpha < 1. {
                row().absolute(0., 0.).size_full().justify(Justify::Center).align(Align::Center).opacity(1. - alpha)
                    .show(ui, |ui| {
                        badge_text(ui, "● Active", GREEN, pose.paused);
                    });
            }
            if pose.paused || alpha > 0.005 {
                row().absolute(0., 0.).size_full().gap(4.).justify(Justify::Center).align(Align::Center).opacity(alpha)
                    .show(ui, |ui| {
                        svg(&crate::icons::PAUSE).size(11., 11.).color(Color::Muted).show(ui);
                        badge_text(ui, "Paused", Color::Muted, !pose.paused);
                        badge_text(ui, until, Color::Muted, !pose.paused);
                    });
            }
        });
}

#[component]
fn badge_text(ui: &mut Ui<'_>, label: &str, color: Color, hidden: bool) {
    let label = text(label).font_size(13.).color(color);
    if hidden {
        label.semantic_hidden().show(ui);
    } else {
        label.show(ui);
    }
}

#[component]
#[rustfmt::skip]
fn footer(ui: &mut Ui<'_>, pose: Pose) -> bool {
    let collapse = pose.collapse;
    if !pose.paused || collapse < 0.995 {
        action("Keep plan").width(119. * (1. - collapse)).min_width(0.).height(54.).clip(true).opacity(1. - collapse)
            .disabled(pose.paused).show(ui);
    }
    let label = format!("Pause {}", LABELS[pose.month]);
    let old = format!("Pause {}", LABELS[pose.previous]);
    let semantic_label = if pose.paused { "Resume now" } else { &label };
    button_base(semantic_label).grow(1.).width(0.).min_width(0.).height(54.).radius(9.).clip(true)
        .background(mix(0x1c1d1b, 0xf8f8f6, collapse)).position(Position::Relative).show_children(ui, |ui| {
            if collapse < 0.995 {
                row().absolute(0., 0.).size_full().justify(Justify::Center).align(Align::Center).opacity(1. - collapse)
                    .show(ui, |ui| {
                        numeric_text(&label, pose.month < pose.previous).at_progress(&old, pose.change)
                            .color(Color::Literal(0xffffff)).font_size(14.).travel(0.25).show(ui);
                    });
            }
            if collapse > 0.005 {
                row().absolute(0., 0.).size_full().justify(Justify::Center).align(Align::Center).opacity(collapse)
                    .show(ui, |ui| {
                        text("Resume now").font_size(14.).color(Color::Foreground).semantic_hidden().show(ui);
                    });
            }
        }).clicked()
}

fn mix(from: u32, to: u32, amount: f32) -> Color {
    let channel = |shift: u32| {
        let a = (from >> shift & 255u32) as f32;
        let b = (to >> shift & 255u32) as f32;
        ((a + (b - a) * amount).round() as u32) << shift
    };
    Color::Literal(channel(16) | channel(8) | channel(0))
}
