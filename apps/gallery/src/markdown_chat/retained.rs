use plico::Localizer;
use plico_markdown::RevealUnit;
use plico_tree::prelude::*;

use super::{Chat, REPLY, reference_preview, reply_anchor};

impl Chat {
    #[rustfmt::skip]
    pub(crate) fn show_retained(&mut self, ui: &mut Ui<'_>, language: crate::i18n::Language) {
        let l = crate::i18n::catalog(language);
        self.advance_arrival(ui.now());
        text(l.text("markdown-chat", "Markdown chat")).font_size(28.).weight(750).show(ui);
        text(l.text(
            "a-reply-that-arrives-at-its-own-pace",
            "A reply that arrives at its own pace.",
        )).color(Color::Muted).show(ui);
        self.arrival_controls(ui, l);
        let resume_follow = row().gap(12.).align(Align::Center).wrap(true).show(ui, |ui| {
            segmented(&mut self.mode, &["Character", "Word", "Line", "At once"]).show(ui);
            self.stream.unit = [
                RevealUnit::Character,
                RevealUnit::Word,
                RevealUnit::Line,
                RevealUnit::AtOnce,
            ][self.mode.min(3)];
            checkbox(l.text("follow-reply", "Follow reply"), &mut self.follow).show(ui).changed()
                && self.follow
        }).inner;
        divider().show(ui);
        scroll().aria_label("Reply").width_full().height(0.).min_height(0.).grow(1.).padding(16.).padding_right(24.)
            .gap(20.).radius(14.).background(Color::Surface).track_offset()
            .show_with_viewport(ui, |ui, _, _, moved_back| {
            if self.follow && !resume_follow && moved_back {
                self.follow = false;
                ui.request_rebuild();
            }
            column().padding(14.).radius(12.).background(Color::Panel).gap(6.).show(ui, |ui| {
                text("YOU").font_size(10.).weight(700).color(Color::Muted).show(ui);
                text("What makes a streaming interface feel good?").font_size(16.).show(ui);
            });
            column().width_full().gap(12.).padding(4.).show(ui, |ui| {
                row().gap(8.).align(Align::Center).show(ui, |ui| {
                    icon(&crate::icons::SPARKLES).size(18., 18.).show(ui);
                    text("PLICO").font_size(11.).weight(700).color(Color::Muted).show(ui);
                    let status = if self.stream.is_receiving() {
                        "Receiving"
                    } else if self.stream.is_revealing() { "Revealing" } else { "Complete" };
                    badge(status, Tone::Neutral).show(ui);
                });
                let was_revealing = self.stream.is_revealing();
                let mut task_changes = Vec::new();
                let scrolled = self.stream.show_with_options(
                    ui,
                    plico_markdown::ViewOptions {
                        anchor_block: Some(&reply_anchor),
                        on_task: Some(&mut |change| task_changes.push(change)),
                        links: plico_markdown::LinkHandlers {
                            preview: Some(&reference_preview),
                            ..Default::default()
                        },
                        ..Default::default()
                    },
                );
                if was_revealing && !self.stream.is_revealing() {
                    ui.request_rebuild();
                }
                if scrolled && self.follow {
                    self.follow = false;
                    ui.request_rebuild();
                }
                for change in task_changes {
                    self.stream.apply_task(change);
                }
            });
            let shown = self.stream.shown().len();
            if self.follow && (shown != self.previous_shown || resume_follow) {
                ui.scroll_content_to(f32::MAX);
            }
            self.previous_shown = shown;
        });
        if !self.paused && self.sent < REPLY.len() {
            let elapsed_ms = self.elapsed.as_millis() as u64;
            ui.request_rebuild_at(ui.now().saturating_add(Duration::from_millis(120 - elapsed_ms % 120)));
        }
    }

    #[rustfmt::skip]
    fn arrival_controls(&mut self, ui: &mut Ui<'_>, l: &dyn Localizer) {
        row().gap(8.).wrap(true).align(Align::Center).show(ui, |ui| {
            if button(l.text("replay", "Replay")).primary().show(ui).clicked() {
                *self = Self::default();
                ui.request_rebuild();
            }
            if button(if self.paused { "Resume" } else { "Pause arrival" }).show(ui).clicked() {
                self.paused = !self.paused;
                ui.request_rebuild();
            }
            if button(l.text("send-remaining", "Send remaining")).disabled(self.sent == REPLY.len()).show(ui)
                .clicked()
            {
                self.burst();
                ui.request_rebuild();
            }
            checkbox(l.text("reduce-motion", "Reduce motion"), &mut self.stream.reduced_motion).show(ui);
        });
    }
}

use std::time::Duration;
