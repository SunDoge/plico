use plico_tree::{prelude::*, widgets::interaction::interaction_card};

use super::{action, caption, heading, onboarding::TASKS, primary};

const GREEN: Color = Color::Literal(0x13835f);
#[derive(plico::Defaults)]
pub(super) struct Controls {
    #[initial(3)]
    done: usize,
    pending: Option<Duration>,
    #[initial(true)]
    completed_open: bool,
    dashboard_open: bool,
    #[initial([false; 5])]
    faq: [bool; 5],
    plan: super::plan::Plan,
}

impl Controls {
    pub(super) fn finish_onboarding(&mut self) {
        self.done = TASKS.len();
        self.pending = None;
    }

    #[component]
    #[rustfmt::skip]
    pub(super) fn show_onboarding(&mut self, ui: &mut Ui<'_>, phase: Option<f32>) {
        if let Some(phase) = phase {
            super::onboarding::playback(ui, phase);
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
                action("Back to setup").on_click(|| self.dashboard_open = false).show(ui);
            });
            return;
        }
        let completion = ui.animate_to(listed as f32 / 5., Animation::SNAPPY);
        let card_height = if completed == TASKS.len() { 446. } else { 486. };
        interaction_card(450.).height(card_height).padding(25.).gap(13.).show(ui, |ui| {
            control_row(10.).width_full().show(ui, |ui| {
                column().grow(1.).gap(4.).show(ui, |ui| {
                    heading(if completed == TASKS.len() { "You’re all set" } else { "Get started" }).show(ui);
                    fmt!("{listed} of 5 complete").font_size(12.).color(Color::Muted).show(ui);
                });
                if completed == TASKS.len() {
                    column().square(44.).radius(22.).background(GREEN).center()
                        .child(text("✓").font_size(23.).color(Color::Literal(0xffffff))).show(ui);
                } else {
                    progress_ring(completion, 51.).steps(5).stroke(4.2).colors(GREEN, Color::Border).show(ui);
                }
            });
            if completed == TASKS.len()
                && primary("Go to dashboard →").size(FULL, 54.).show(ui).clicked()
            {
                self.dashboard_open = true;
                ui.request_rebuild();
            }
            for (index, task) in TASKS.iter().enumerate().skip(3) {
                let visible = ui.animate_to_keyed(("pending", index), f32::from(index >= listed),
                    Animation::tween(Duration::from_millis(135), Easing::EaseOut));
                if visible < 0.03 || completed == TASKS.len() {
                    continue;
                }
                control_row(9.).key(*task).size(
                    FULL,
                    if index == completed { 79. * visible } else { 53. * visible },
                ).clip(true).opacity(visible).padding(7.).radius(9.)
                    .background(if index <= completed { Color::Surface } else { Color::Panel }).show(ui, |ui| {
                        let checked = index < completed;
                        column().square(24.).radius(12.).center()
                            .background(if checked { GREEN } else { Color::Panel })
                            .child(text(if checked { "✓" } else { "◌" }).font_size(14.).color(
                                if checked { Color::Literal(0xffffff) } else { Color::Muted })).show(ui);
                        column().grow(1.).min_width(0.).gap(3.).show(ui, |ui| {
                            text(*task).font_size(13.).weight(600).show(ui);
                            if index == completed {
                                caption(match index {
                                    2 => "Point arden.shop to your store",
                                    3 => "Accept cards, Apple Pay and Google Pay",
                                    _ => "Remove the password page and go live",
                                }).show(ui);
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
                        }).height(28.).aria_label(if busy && index == completed {
                            if index == 3 { "Verifying payment setup" } else { "Publishing store" }
                        } else {
                            task
                        }).disabled(index != completed || busy).show(ui).clicked()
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
                action(&format!(
                    "Completed ({listed}) {}",
                    if self.completed_open { "⌃" } else { "⌄" }
                )).height(28.).toggle_on_click(&mut self.completed_open).show(ui);
                spacer().grow(1.).show(ui);
                action("Reset").height(28.).on_click(|| {
                    self.done = 3;
                    self.pending = None;
                }).show(ui);
            });
            if self.completed_open {
                for task in TASKS.iter().take(listed) {
                    control_row(9.).key(("completed", task)).height(26.).show(ui, |ui| {
                        column().square(17.).radius(9.).background(GREEN).center()
                            .child(text("✓").font_size(11.).color(Color::Literal(0xffffff))).show(ui);
                        caption(*task).show(ui);
                    });
                }
            }
        });
    }

    #[component]
    pub(super) fn show_help(&mut self, ui: &mut Ui<'_>, phase: Option<f32>) {
        super::help::show(ui, &mut self.faq, phase);
    }

    #[component]
    pub(super) fn show_plan(&mut self, ui: &mut Ui<'_>, phase: Option<f32>) {
        self.plan.show(ui, phase);
    }
}
