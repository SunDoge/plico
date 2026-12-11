//! Verification keeps one editable code field, with timed feedback in the same slots.

use std::time::Duration;

use plico_tree::{
    prelude::*,
    widgets::interaction::{
        CodeFeedback, CodeResultPose, code_result, code_slots_feedback, code_slots_sampled,
        interaction_card, numeric_code_with_feedback,
    },
};

use super::{action, beat, caption, heading};

const FIRST: &str = "204861";
const ACCEPTED: &str = "204816";
const GREEN: u32 = 0x149163;
const RESULT_DURATION: Duration = Duration::from_millis(710);
const STARTING_ATTEMPTS: u8 = 4;

#[derive(Clone, Copy)]
enum Status {
    Ready,
    Checking { started: Duration },
    Error { started: Duration },
    Accepted { started: Duration },
}

pub(super) struct Verification {
    code: String,
    status: Status,
    remaining: u8,
}

impl Default for Verification {
    fn default() -> Self {
        Self {
            code: String::new(),
            status: Status::Ready,
            remaining: STARTING_ATTEMPTS,
        }
    }
}

struct Cue<'a> {
    code: &'a str,
    checking: Option<f32>,
    rejected: Option<f32>,
    accepted: Option<f32>,
    caret: Option<usize>,
    remaining: u8,
    resend_in: u32,
    digit_presence: Option<[f32; 6]>,
    mail: f32,
}

impl Cue<'_> {
    fn recorded(phase: f32) -> Self {
        if phase >= 4. {
            let p = phase - 4.;
            let fills = [0.035, 0.083, 0.115, 0.154, 0.206, 0.242];
            let filled = count(p, &fills);
            Self {
                code: &ACCEPTED[..filled],
                checking: (0.42..1.45)
                    .contains(&p)
                    .then_some((p - 0.42) / (1.45 - 0.42)),
                rejected: (p < 0.075).then_some(0.85 + p),
                accepted: (p >= 1.45).then_some(p - 1.45),
                caret: (filled == 0).then_some(0),
                remaining: 2,
                resend_in: 25_u32.saturating_sub(p as u32),
                digit_presence: Some(fills.map(|at| beat(p, at, 0.085))),
                mail: 1. - beat(p, 0.025, 0.12),
            }
        } else {
            let rejected = phase >= 1.38;
            let filled = if phase >= 2.16 {
                6 - count(phase, &[2.16, 2.22, 2.25, 2.29, 2.34, 2.39])
            } else {
                count(phase, &[0., 0.17, 0.32, 0.43, 0.55, 0.67])
            };
            Self {
                code: &FIRST[..filled],
                checking: (0.87..1.38)
                    .contains(&phase)
                    .then_some((phase - 0.87) / (1.38 - 0.87)),
                rejected: rejected.then_some(phase - 1.38),
                accepted: None,
                caret: (filled < 6).then_some(filled),
                remaining: if phase < 2.08 { 3 } else { 2 },
                resend_in: 28_u32.saturating_sub(phase as u32),
                digit_presence: None,
                mail: 0.,
            }
        }
    }
}

impl Verification {
    fn advance(&mut self, now: Duration, ui: &mut Ui<'_>) {
        match self.status {
            Status::Checking { started } => {
                let end = started + Duration::from_millis(520);
                if now < end {
                    ui.request_rebuild_at(now + Duration::from_millis(16));
                } else if self.code == ACCEPTED {
                    self.status = Status::Accepted { started: end };
                } else {
                    self.status = Status::Error { started: end };
                    self.remaining = self.remaining.saturating_sub(1);
                }
            }
            Status::Error { started } if self.code.len() == 6 => {
                if now.saturating_sub(started) >= Duration::from_millis(850) {
                    self.code.clear();
                } else {
                    ui.request_rebuild_at(now + Duration::from_millis(16));
                }
            }
            _ => {}
        }
    }

    #[component]
    #[rustfmt::skip]
    pub(super) fn show(&mut self, ui: &mut Ui<'_>, phase: Option<f32>) {
        let now = ui.now();
        if phase.is_none() {
            self.advance(now, ui);
        }
        let age = |started| now.saturating_sub(started).as_secs_f32();
        let reading = phase.map(Cue::recorded);
        let checking = reading.as_ref().map_or_else(
            || match self.status {
                Status::Checking { started } => Some(age(started) / 0.52),
                _ => None,
            },
            |cue| cue.checking,
        );
        let rejected = reading.as_ref().map_or_else(
            || match self.status {
                Status::Error { started } => Some(age(started)),
                _ => None,
            },
            |cue| cue.rejected,
        );
        let accepted = reading.as_ref().map_or_else(
            || match self.status {
                Status::Accepted { started } => Some(age(started)),
                _ => None,
            },
            |cue| cue.accepted,
        );
        let reduced = ui.display_preferences().reduce_motion;
        let result = accepted.map(|elapsed| {
            let elapsed =
                Duration::from_secs_f32(elapsed * if phase.is_some() { 1. } else { 1.55 });
            if phase.is_none() && !reduced && elapsed < RESULT_DURATION {
                ui.request_rebuild_at(now + Duration::from_millis(16));
            }
            ui.timeline(
                TimelineOptions {
                    duration: Some(RESULT_DURATION),
                    seek: Some(if reduced { RESULT_DURATION } else { elapsed }),
                    ..Default::default()
                },
                |_, timeline| confirmation(timeline),
            )
        });
        let shake = rejected.filter(|&p| !reduced && p < 0.28).map_or(0., |p| (p * 65.).sin() * (1. - p / 0.28) * 5.);
        let feedback = if rejected.is_some() {
            CodeFeedback::Rejected
        } else if let Some(progress) = checking.filter(|_| !reduced) {
            CodeFeedback::Checking(progress)
        } else {
            CodeFeedback::Normal
        };
        let remaining = reading.as_ref().map_or(self.remaining, |cue| cue.remaining);
        interaction_card(442.).height(330.).padding(29.).gap(16.).radius(27.).show(ui, |ui| {
            column().size(48., 48.).radius(14.).background(Color::Surface).align(Align::Center)
                .justify(Justify::Center).show(ui, |ui| {
                    svg(&crate::icons::MAIL_OPEN).size(20., 20.).show(ui);
                });
            column().gap(6.).show(ui, |ui| {
                heading(if accepted.is_some() { "Welcome back, Maya" } else { "Check your email" }).font_size(21.)
                    .show(ui);
                if accepted.is_some() {
                    text("Signed in. Opening your workspace…").font_size(15.).color(Color::Muted).show(ui);
                } else if rejected.is_some() {
                    fmt!("That code didn’t work · {remaining} attempts left").font_size(15.).color(Color::Danger)
                        .show(ui);
                } else {
                    text("Enter the code we sent to maya@arden.studio").font_size(15.).show(ui);
                }
            });
            column().width_full().height(66.).translate(shake, 0.).position(Position::Relative).show(ui, |ui| {
                if let Some(result) = result {
                    code_result(ui, ACCEPTED, "✓  Verified", GREEN, result);
                } else if let Some(cue) = &reading {
                    if let Some(presence) = &cue.digit_presence {
                        code_slots_sampled(ui, cue.code, 6, feedback, cue.caret, presence);
                    } else {
                        code_slots_feedback(ui, cue.code, 6, feedback, cue.caret);
                    }
                } else if numeric_code_with_feedback(
                    ui,
                    "Verification code",
                    &mut self.code,
                    6,
                    feedback,
                ).changed()
                {
                    if self.code.len() == 6 && self.remaining > 0 {
                        self.status = Status::Checking { started: now };
                        ui.request_rebuild_at(now + Duration::from_millis(16));
                    } else if self.remaining > 0 {
                        self.status = Status::Ready;
                    }
                    ui.request_rebuild();
                }
            });
            if accepted.is_some() {
                row().gap(3.).align(Align::Center).show(ui, |ui| {
                    caption("Not you?").font_size(13.).show(ui);
                    if action("Switch account").height(25.).padding_x(2.).font_size(13.).show(ui).clicked() {
                        *self = Self::default();
                        ui.request_rebuild();
                    }
                });
            } else if let Some(cue) = &reading {
                component_view(|ui| recorded_footer(ui, cue.mail, cue.resend_in)).show(ui);
            } else if checking.is_some() {
                caption("Checking code…").font_size(14.).show(ui);
            } else if action("Resend code").height(25.).show(ui).clicked() {
                *self = Self::default();
                ui.request_rebuild();
            }
        });
    }
}

fn confirmation(timeline: &mut plico::TimelinePass<'_>) -> CodeResultPose {
    let ms = Duration::from_millis;
    let fill = timeline.tween_at(
        Tween::new(0., 1., ms(351)).easing(Easing::cubic_bezier(0.658, 0.364, 0.741, 0.745)),
        at_time(ms(231)),
    );
    let gather = timeline.tween_at(
        Tween::new(0., 1., ms(460)).easing(Easing::cubic_bezier(0.673, 0.004, 0.329, 0.979)),
        at_time(ms(250)),
    );
    let label = timeline.tween_at(
        Tween::new(0., 1., ms(145)).easing(Easing::EaseInOut),
        at_time(ms(550)),
    );
    CodeResultPose {
        fill,
        gather,
        label,
    }
}

#[component]
#[rustfmt::skip]
fn recorded_footer(ui: &mut Ui<'_>, mail: f32, resend_in: u32) {
    column().width_full().height(27.).position(Position::Relative).justify(Justify::Center).show(ui, |ui| {
        if mail < 0.995 {
            fmt!("Didn’t get a code? Resend in {resend_in}s").font_size(14.).color(Color::Muted)
                .opacity((1. - 1.65 * mail).max(0.)).show(ui);
        }
        if mail > 0.005 {
            row().absolute(0., 0.).height_full().padding_x(9.).radius(13.).background(Color::Surface)
                .align(Align::Center).gap(5.).opacity(mail).show(ui, |ui| {
                    svg(&crate::icons::MAIL_OPEN).size(13., 13.).color(Color::Muted).show(ui);
                    text("From Mail").font_size(12.).color(Color::Muted).show(ui);
                    text("204 816").font_size(13.).weight(670).show(ui);
                });
        }
    });
}

fn count(age: f32, marks: &[f32]) -> usize {
    marks.partition_point(|&at| age >= at)
}
