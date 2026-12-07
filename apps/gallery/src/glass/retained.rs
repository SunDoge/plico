use plico::Localizer;
use plico_tree::prelude::*;

use super::Glass;
use crate::{i18n, icons};

impl Glass {
    #[rustfmt::skip]
    pub(crate) fn show_retained(&mut self, ui: &mut Ui<'_>, language: i18n::Language) {
        let l = i18n::catalog(language);
        let reduced = ui.display_preferences().reduce_motion;
        let now = ui.now();
        if self.moving
            && !reduced
            && let Some(last) = self.last
        {
            self.elapsed += now.saturating_sub(last).as_secs_f64();
        }
        self.last = Some(now);
        let before = (self.enabled, self.moving, self.blur, self.tint, self.saved);
        text(l.text("glass-in-motion", "Glass in motion")).font_size(28.).weight(750).show(ui);
        text(l.text(
            "a-soft-backdrop-a-clear-foreground",
            "A soft backdrop. A clear foreground.",
        )).color(Color::Muted).show(ui);
        row().gap(12.).wrap(true).align(Align::Center).show(ui, |ui| {
            checkbox(l.text("blur-background", "Blur background"), &mut self.enabled).show(ui);
            checkbox(l.text("move-background", "Move background"), &mut self.moving).show(ui);
            text("Blur").font_size(12.).color(Color::Muted).show(ui);
            slider("Backdrop blur", &mut self.blur, 0. ..=32.).width(100.).step(1.).show(ui);
            text_fmt(format_args!("{:.0} px", self.blur)).font_size(12.).show(ui);
            text("Tint").font_size(12.).color(Color::Muted).show(ui);
            slider("Glass tint", &mut self.tint, 0.05..=0.85).width(100.).step(0.05).show(ui);
        });
        let drift = (self.elapsed * 0.6).sin() as f32 * 110.;
        let float = (self.elapsed * 0.4).cos() as f32 * 35.;
        column().width_full().height(420.).grow(1.).position(Position::Relative).clip(true).radius(20.)
            .background(Color::Literal(0x14263c)).show(ui, |ui| {
                column().absolute(12., -30.).size(360., 360.).radius(180.).background(Color::Literal(0x3887bc))
                    .translate(drift, float).show(ui, |_| {});
                column().absolute(260., 180.).size(320., 320.).radius(160.).background(Color::Literal(0x4ba995))
                    .translate(-drift, -float).show(ui, |_| {});
                column().absolute(160., 120.).size(64., 300.).radius(32.).background(Color::Literal(0xf5b36b))
                    .translate(drift * 0.8, 0.).show(ui, |_| {});
                column().absolute(26., 30.).translate(-drift * 0.2, 0.).show(ui, |ui| {
                    text(l.text("slow-radio", "SLOW RADIO")).font_size(42.).weight(800)
                        .color(Color::Literal(0xd9efff)).show(ui);
                    text(l.text(
                        "music-for-the-space-between-things",
                        "Music for the space between things.",
                    )).font_size(13.).color(Color::Literal(0xc3e3ec)).show(ui);
                });
                self.player(ui, l);
            });
        if self.moving && !reduced {
            ui.request_animation_frame();
        }
        if (self.enabled, self.moving, self.blur, self.tint, self.saved) != before {
            ui.request_rebuild();
        }
    }

    #[rustfmt::skip]
    fn player(&mut self, ui: &mut Ui<'_>, l: &dyn Localizer) {
        column().absolute(36., 112.).width(330.).max_width(Length::Percent(85.)).padding(24.).gap(16.).radius(22.)
            .clip(true).show(ui, |ui| {
                if self.enabled && !ui.display_preferences().reduce_transparency && self.blur > 0. {
                    backdrop_blur(BackdropBlur {
                        radius: self.blur as f32,
                        tint: Color::Surface,
                        tint_opacity: self.tint as f32,
                    }).absolute(0., 0.).size_full().radius(22.).show(ui).expect("valid backdrop blur shader");
                } else {
                    let tint = if ui.display_preferences().reduce_transparency { 1. } else { self.tint as f32 };
                    box_().absolute(0., 0.).size_full().radius(22.).background(Color::Surface).opacity(tint).show(ui);
                }
                row().gap(8.).align(Align::Center).show(ui, |ui| {
                    icon(&icons::HEADPHONES).size(18., 18.).show(ui);
                    text(l.text("now-playing", "NOW PLAYING")).font_size(11.).weight(700).show(ui);
                });
                column().gap(4.).show(ui, |ui| {
                    text(l.text("evening-focus", "Evening focus")).font_size(26.).weight(750).show(ui);
                    text(l.text("low-tide-ambient-sessions", "Low tide · Ambient sessions")).font_size(13.).show(ui);
                });
                column().height(3.).width_full().radius(2.).background(Color::Border).show(ui, |ui| {
                    box_().height(3.).width_percent(42.).radius(2.).background(Color::Accent).show(ui);
                });
                row().justify(Justify::SpaceBetween).align(Align::Center).show(ui, |ui| {
                    text("02:18 / 05:30").font_size(11.).show(ui);
                    if button(if self.saved { "Unsave" } else { "Save mix" }).primary().show(ui).clicked() {
                        self.saved = !self.saved;
                    }
                });
                text(if self.saved { "Saved to your mixes" } else { "An ambient mix for a quiet evening" })
                    .font_size(11.).show(ui);
                box_().absolute(0., 0.).size_full().radius(22.).border(1., Color::Border).show(ui);
            });
    }
}
