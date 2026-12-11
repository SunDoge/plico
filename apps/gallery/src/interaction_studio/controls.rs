use std::time::Duration;

use plico_tree::{
    prelude::*,
    widgets::interaction::{interaction_card, step_progress_ring},
};

use super::{action, caption, heading, onboarding::TASKS, primary};

const GREEN: Color = Color::Literal(0x13835f);
pub(super) struct Controls {
    done: usize,
    pending: Option<Duration>,
    completed_open: bool,
    dashboard_open: bool,
    faq: [bool; 5],
    plan: super::plan::Plan,
}
impl Default for Controls {
    fn default() -> Self {
        Self {
            done: 3,
            pending: None,
            completed_open: true,
            dashboard_open: false,
            faq: [false; 5],
            plan: super::plan::Plan::default(),
        }
    }
}

impl Controls {
    pub(super) fn finish_onboarding(&mut self) {
        self.done = TASKS.len();
        self.pending = None;
    }

    #[component]
    pub(super) fn onboarding(&mut self, ui: &mut Ui<'_>, phase: Option<f32>) {
        if let Some(phase) = phase {
            component_view(|ui| super::onboarding::playback(ui, phase)).show(ui);
            return;
        }
        let now = ui.now();
        if let Some(at) = self.pending {
            if now >= at {
                self.pending = None;
                self.done = (self.done + 1).min(TASKS.len());
            } else {
                ui.request_rebuild_at(at);
            }
        }
        let completed = self.done;
        let busy = self.pending.is_some();
        let listed = completed;
        if self.dashboard_open {
            interaction_card(448.).show(ui, |ui| {
                heading("Store dashboard").show(ui);
                caption("Your store is live").show(ui);
                if action("Back to setup").show(ui).clicked() {
                    self.dashboard_open = false;
                    ui.request_rebuild();
                }
            });
            return;
        }
        let completion = ui.animate_to(listed as f32 / 5., Animation::SNAPPY);
        let card_height = if completed == TASKS.len() { 446. } else { 486. };
        interaction_card(450.)
            .height(card_height)
            .padding(25.)
            .gap(13.)
            .show(ui, |ui| {
                row()
                    .width_full()
                    .align(Align::Center)
                    .gap(10.)
                    .show(ui, |ui| {
                        column().grow(1.).gap(4.).show(ui, |ui| {
                            heading(if completed == TASKS.len() {
                                "You’re all set"
                            } else {
                                "Get started"
                            })
                            .show(ui);
                            fmt!("{listed} of 5 complete")
                                .font_size(12.)
                                .color(Color::Muted)
                                .show(ui);
                        });
                        if completed == TASKS.len() {
                            column()
                                .size(44., 44.)
                                .radius(22.)
                                .background(GREEN)
                                .align(Align::Center)
                                .justify(Justify::Center)
                                .show(ui, |ui| {
                                    text("✓")
                                        .font_size(23.)
                                        .color(Color::Literal(0xffffff))
                                        .show(ui);
                                });
                        } else {
                            step_progress_ring(ui, 5, completion, 51., GREEN, Color::Border);
                        }
                    });
                if completed == TASKS.len()
                    && primary("Go to dashboard →")
                        .height(54.)
                        .width_full()
                        .show(ui)
                        .clicked()
                {
                    self.dashboard_open = true;
                    ui.request_rebuild();
                }
                for (index, task) in TASKS.iter().enumerate().skip(3) {
                    let visible = ui.animate_to_keyed(
                        ("pending", index),
                        f32::from(index >= listed),
                        Animation::tween(Duration::from_millis(135), Easing::EaseOut),
                    );
                    if visible < 0.03 || completed == TASKS.len() {
                        continue;
                    }
                    row()
                        .key(*task)
                        .width_full()
                        .height(if index == completed {
                            79. * visible
                        } else {
                            53. * visible
                        })
                        .clip(true)
                        .opacity(visible)
                        .padding(7.)
                        .gap(9.)
                        .radius(9.)
                        .align(Align::Center)
                        .background(if index <= completed {
                            Color::Surface
                        } else {
                            Color::Panel
                        })
                        .show(ui, |ui| {
                            let checked = index < completed;
                            column()
                                .size(24., 24.)
                                .radius(12.)
                                .align(Align::Center)
                                .justify(Justify::Center)
                                .background(if checked { GREEN } else { Color::Panel })
                                .show(ui, |ui| {
                                    text(if checked { "✓" } else { "◌" })
                                        .font_size(14.)
                                        .color(if checked {
                                            Color::Literal(0xffffff)
                                        } else {
                                            Color::Muted
                                        })
                                        .show(ui);
                                });
                            column().grow(1.).min_width(0.).gap(3.).show(ui, |ui| {
                                text(*task).font_size(13.).weight(600).show(ui);
                                if index == completed {
                                    caption(match index {
                                        2 => "Point arden.shop to your store",
                                        3 => "Accept cards, Apple Pay and Google Pay",
                                        _ => "Remove the password page and go live",
                                    })
                                    .show(ui);
                                }
                            });
                            if (if index == completed && !busy {
                                primary("Start")
                            } else {
                                action(match (busy && index == completed, index) {
                                    (true, 3) => "Verifying…",
                                    (true, _) => "Publishing…",
                                    (false, _) => "Start",
                                })
                            })
                            .height(28.)
                            .aria_label(if busy && index == completed {
                                if index == 3 {
                                    "Verifying payment setup"
                                } else {
                                    "Publishing store"
                                }
                            } else {
                                task
                            })
                            .disabled(index != completed || busy)
                            .show(ui)
                            .clicked()
                            {
                                let at = now + Duration::from_millis(700);
                                self.pending = Some(at);
                                ui.request_rebuild_at(at);
                                ui.request_rebuild();
                            }
                        });
                }
                divider().show(ui);
                row().width_full().gap(8.).show(ui, |ui| {
                    if action(&format!(
                        "Completed ({listed}) {}",
                        if self.completed_open { "⌃" } else { "⌄" }
                    ))
                    .height(28.)
                    .show(ui)
                    .clicked()
                    {
                        self.completed_open = !self.completed_open;
                        ui.request_rebuild();
                    }
                    spacer().grow(1.).show(ui);
                    if action("Reset").height(28.).show(ui).clicked() {
                        self.done = 3;
                        self.pending = None;
                        ui.request_rebuild();
                    }
                });
                if self.completed_open {
                    for task in TASKS.iter().take(listed) {
                        row()
                            .key(("completed", task))
                            .gap(9.)
                            .height(26.)
                            .align(Align::Center)
                            .show(ui, |ui| {
                                column()
                                    .size(17., 17.)
                                    .radius(9.)
                                    .background(GREEN)
                                    .align(Align::Center)
                                    .justify(Justify::Center)
                                    .show(ui, |ui| {
                                        text("✓")
                                            .font_size(11.)
                                            .color(Color::Literal(0xffffff))
                                            .show(ui);
                                    });
                                caption(task).show(ui);
                            });
                    }
                }
            });
    }

    #[component]
    pub(super) fn help(&mut self, ui: &mut Ui<'_>, phase: Option<f32>) {
        super::help::show(ui, &mut self.faq, phase);
    }

    #[component]
    pub(super) fn plan(&mut self, ui: &mut Ui<'_>, phase: Option<f32>) {
        self.plan.show(ui, phase);
    }
}
