//! Onboarding playback sampled on the injected clock.

use plico::{Easing, drawing::Drawing};
use plico_tree::{
    prelude::*,
    widgets::interaction::{interaction_card, step_progress_ring_with_gap},
};

use super::{action, beat, caption, heading, primary};

const GREEN: Color = Color::Literal(0x1c8f63);
const PAPER: Color = Color::Literal(0xf2f1ee);
pub(super) const TASKS: &[&str; 5] = &[
    "Create your store",
    "Add a product",
    "Connect a domain",
    "Set up payments",
    "Launch your store",
];
const DETAILS: [&str; 3] = [
    "Point arden.shop to your store",
    "Accept cards, Apple Pay and Google Pay",
    "Remove the password page and go live",
];

#[derive(Clone, Copy)]
enum TaskState {
    Idle,
    Ready,
    Working,
    Done,
}

#[derive(Clone, Copy)]
struct TaskFrame {
    presence: f32,
    detail: f32,
    state: TaskState,
    check: f32,
    status_ink: f32,
}

#[derive(Clone, Copy)]
struct SetupFrame {
    height: f32,
    tasks: [TaskFrame; 3],
    listed: usize,
    total: usize,
    completion: f32,
    gap: f32,
    success: f32,
    dashboard: f32,
    entry: f32,
    dot: Option<[f32; 3]>,
}

fn curve(t: f32, start: f32, duration: f32, reduced: bool) -> f32 {
    if reduced {
        f32::from(t >= start)
    } else {
        Easing::cubic_bezier(0.25, 0.20, 0.27, 1.).sample(f64::from((t - start) / duration)) as f32
    }
}

impl SetupFrame {
    fn sample(phase: f32, reduced: bool) -> Self {
        let final_scene = phase >= 10.;
        let time = if final_scene { phase - 10. } else { phase };
        let departure = if final_scene {
            [0.0, 0.0, 0.982]
        } else {
            [0.386, 1.723, 10.]
        };
        let collapse = std::array::from_fn::<_, 3, _>(|index| {
            if final_scene && index < 2 {
                1.
            } else {
                curve(time, departure[index], 0.26, reduced)
            }
        });
        let check_times = if final_scene {
            [0., 0., 0.70]
        } else {
            [0., 1.32, 10.]
        };
        let active = [
            1.,
            if final_scene { 1. } else { collapse[0] },
            if final_scene { 1. } else { collapse[1] },
        ];
        let tasks = std::array::from_fn(|index| {
            let done = time >= check_times[index];
            let working = if final_scene {
                index == 2 && time < 0.70
            } else {
                (index == 1 && (0.84..1.32).contains(&time)) || (index == 2 && time >= 2.24)
            };
            let state = if done {
                TaskState::Done
            } else if working {
                TaskState::Working
            } else if active[index] >= 0.55 {
                TaskState::Ready
            } else {
                TaskState::Idle
            };
            TaskFrame {
                presence: 1. - collapse[index],
                detail: active[index],
                state,
                check: if done {
                    1. - beat(collapse[index], 0., 0.52)
                } else {
                    0.
                },
                status_ink: if done {
                    (0.42 + 0.58 * beat(time, check_times[index] + 0.035, 0.13))
                        * (1. - beat(collapse[index], 0., 0.12))
                } else {
                    1.
                },
            }
        });
        if final_scene {
            let dashboard = curve(time, 1.946, 0.32, reduced);
            Self {
                height: 436. - 50. * collapse[2] + 60. * dashboard,
                tasks,
                listed: usize::from(time >= 1.003) + 4,
                total: usize::from(time >= 1.28) + 4,
                completion: (4. + curve(time, 1.218, 0.31, reduced)) / 5.,
                gap: 1. - curve(time, 1.61, 0.20, reduced),
                success: curve(time, 1.88, 0.15, reduced),
                dashboard,
                entry: beat(time, 0.996, 0.21),
                dot: (!reduced)
                    .then(|| flight_dot(time, 0.968, 1.225, 37.))
                    .flatten(),
            }
        } else {
            let domain = curve(time, 0.609, 0.34, reduced);
            let payments = curve(time, 1.94, 0.36, reduced);
            Self {
                height: 486. - 25. * collapse[0] - 25. * collapse[1],
                tasks,
                listed: if time >= 1.742 {
                    4
                } else if time >= 0.432 {
                    3
                } else {
                    2
                },
                total: 2 + usize::from(time >= 0.74) + usize::from(time >= 2.07),
                completion: (2. + domain + payments) / 5.,
                gap: 1.,
                success: 0.,
                dashboard: 0.,
                entry: if time >= 1.742 {
                    beat(time, 1.742, 0.23)
                } else if time >= 0.432 {
                    beat(time, 0.432, 0.23)
                } else {
                    1.
                },
                dot: (!reduced)
                    .then(|| {
                        flight_dot(time, 0.370, 0.622, 78.)
                            .or_else(|| flight_dot(time, 1.706, 1.965, 57.))
                    })
                    .flatten(),
            }
        }
    }
}

fn flight_dot(time: f32, departure: f32, landing: f32, end_y: f32) -> Option<[f32; 3]> {
    if !(departure..landing).contains(&time) {
        return None;
    }
    let t = (time - departure) / (landing - departure);
    let x = 52. + 346. * t;
    let rise = 1. - (1. - t).powi(if end_y < 45. { 12 } else { 7 });
    let y = 125. + (end_y - 125.) * rise;
    Some([
        x,
        y,
        (0.6 + 0.4 * beat(t, 0., 0.13)) * (1. - beat(t, 0.91, 0.09)),
    ])
}

#[component]
#[rustfmt::skip]
pub(super) fn playback(ui: &mut Ui<'_>, phase: f32) {
    let reduced = ui.display_preferences().reduce_motion;
    let frame = SetupFrame::sample(phase, reduced);
    let listed = frame.listed;
    interaction_card(450.).height(frame.height).padding(25.).gap(0.).position(Position::Relative).show(ui, |ui| {
        row().width_full().height(53.).align(Align::Center).show(ui, |ui| {
            column().grow(1.).gap(3.).show(ui, |ui| {
                heading(if frame.success >= 0.5 { "You’re all set" } else { "Get started" }).font_size(21.)
                    .weight(625).show(ui);
                fmt!("{} of 5 complete", frame.total).font_size(16.).color(Color::Muted).show(ui);
            });
            let window = column().size(53., 53.).position(Position::Relative);
            window.show(ui, |ui| {
                column().opacity(1. - frame.success).show(ui, |ui| {
                    step_progress_ring_with_gap(ui, 5, frame.completion, 53., GREEN, Color::Literal(0xe9e9e6),
                        frame.gap);
                });
                if frame.success > 0.005 {
                    column().absolute(0., 0.).size_full().opacity(frame.success).show(ui, |ui| {
                        check_mark(ui, 53., 23.);
                    });
                }
            });
        });

        column().width_full().margin_top(17.).show(ui, |ui| {
            for (index, task) in frame.tasks.into_iter().enumerate() {
                if task.presence > 0.002 {
                    component_view(|ui| pending_task(ui, index, task)).show(ui);
                }
            }
            if frame.dashboard > 0.005 {
                column().width_full().height(56. * frame.dashboard).clip(true).opacity(frame.dashboard)
                    .show(ui, |ui| {
                        primary("Go to dashboard  →").width_full().height(56.).font_size(16.).show(ui);
                    });
            }
        });

        column().width_full().margin_top(15.).gap(6.).show(ui, |ui| {
            divider().show(ui);
            row().width_full().height(37.).padding_x(10.).align(Align::Center).show(ui, |ui| {
                action(&format!("Completed ({listed}) ⌃")).font_size(16.).padding_x(4.)
                    .text_color(Color::Muted).height(34.).show(ui);
                spacer().grow(1.).show(ui);
                action("Reset").font_size(16.).padding_x(4.).text_color(Color::Muted).height(34.).show(ui);
            });
            for (index, name) in TASKS.iter().take(listed).enumerate() {
                let opacity = if index + 1 == listed { frame.entry } else { 1. };
                row().key(index).width_full().height(34.).padding_x(17.).gap(18.).align(Align::Center)
                    .opacity(opacity).translate(0., 4. * (1. - opacity)).show(ui, |ui| {
                        check_mark(ui, 20., 12.);
                        caption(name).font_size(16.).show(ui);
                    });
            }
        });

        if let Some([x, y, alpha]) = frame.dot {
            column().absolute(0., 0.).size(8., 8.).translate(x - 4., y - 4.).radius(4.).background(GREEN)
                .opacity(alpha).show(ui, |_| {});
        }
    });
}

#[component]
#[rustfmt::skip]
fn pending_task(ui: &mut Ui<'_>, index: usize, pose: TaskFrame) {
    let height = 53. + 31. * pose.detail;
    let margin = if index < 2 { 11. * pose.presence } else { 0. };
    let background = ui.theme().with_alpha(PAPER, pose.detail);
    column().key(index).width_full().height(height * pose.presence).margin_bottom(margin)
        .opacity((pose.presence * 1.2).min(1.)).position(Position::Relative).clip(true).radius(16.)
        .background(background).show(ui, |ui| {
            row().absolute(0., 0.).width_full().height(58.).padding_x(15.).gap(16.).align(Align::Center).show(ui, |ui| {
                column().size(24., 24.).align(Align::Center).justify(Justify::Center).show(ui, |ui| {
                    if matches!(pose.state, TaskState::Done) {
                        if pose.check > 0.005 {
                            column().opacity(pose.check).show(ui, |ui| check_mark(ui, 23., 14.));
                        }
                    } else {
                        canvas(matches!(pose.state, TaskState::Working), paint_pending).size(24., 24.).show(ui);
                    }
                });
                text(TASKS[index + 2]).font_size(17.).weight(580).grow(1.).ellipsis(true).show(ui);
                match pose.state {
                    TaskState::Done => {
                        action("Done").font_size(16.).text_color(GREEN).height(35.).width(68.)
                            .opacity(pose.status_ink).show(ui);
                    }
                    TaskState::Working => {
                        action(if index == 1 { "Verifying…" } else { "Publishing…" }).font_size(15.)
                            .text_color(Color::Muted).height(34.).show(ui);
                    }
                    TaskState::Ready => {
                        primary("Start").height(35.).font_size(16.).width(68.).show(ui);
                    }
                    TaskState::Idle => {
                        action("Start").height(35.).font_size(16.).width(68.).text_color(Color::Muted)
                            .background(Color::Panel).border(1., Color::Border).opacity(0.58).show(ui);
                    }
                }
            });
            if pose.detail > 0.005 {
                column().absolute(55., 51.).width(Length::Percent(80.)).opacity(pose.detail).show(ui, |ui| {
                    caption(DETAILS[index]).font_size(16.).show(ui);
                });
            }
        });
}

#[component]
fn check_mark(ui: &mut Ui<'_>, diameter: f32, font_size: f32) {
    column()
        .size(diameter, diameter)
        .radius(diameter / 2.)
        .background(GREEN)
        .align(Align::Center)
        .justify(Justify::Center)
        .show(ui, |ui| {
            text("✓")
                .font_size(font_size)
                .weight(700)
                .color(Color::Literal(0xffffff))
                .semantic_hidden()
                .show(ui);
        });
}

fn paint_pending(active: &bool, frame: CanvasFrame, drawing: &mut Drawing) -> bool {
    use plico::drawing::{Cap, EllipticArc, Point, Vec2};
    use std::f64::consts::TAU;
    let center = Point::new(
        f64::from(frame.size.width / 2.),
        f64::from(frame.size.height / 2.),
    );
    let arc = |angle, sweep| EllipticArc::new(center, Vec2::new(10., 10.), angle, sweep, 0.);
    if *active {
        drawing.stroke_arc(arc(0., TAU), Color::Border, 1., 1.6, Cap::Round);
        let time = if frame.reduce_motion {
            0.
        } else {
            frame.now.as_secs_f64()
        };
        drawing.stroke_arc(
            arc((time * 1.45).fract() * TAU, TAU * 0.42),
            GREEN,
            1.,
            1.7,
            Cap::Round,
        );
    } else {
        for index in 0..12 {
            drawing.stroke_arc(
                arc(f64::from(index) * TAU / 12., 0.15),
                Color::Muted,
                0.46,
                1.5,
                Cap::Round,
            );
        }
    }
    *active
}
