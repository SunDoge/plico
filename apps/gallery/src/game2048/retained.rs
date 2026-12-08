use plico::Localizer;
use plico_tree::prelude::*;

use super::{BOARD, Direction, Game, INK, LIGHT, PAPER, Tile, tile_frame};
use crate::i18n;

impl Game {
    #[rustfmt::skip]
    #[component]
    pub(crate) fn show_retained(&mut self, ui: &mut Ui<'_>, language: i18n::Language) {
        let locale = i18n::catalog(language);
        self.time = ui.now();
        let [width, height] = ui.viewport_size();
        let size = (width - 300.).min(height - 390.).clamp(220., 400.);
        let scale = size / 500.;
        let elapsed = if ui.display_preferences().reduce_motion {
            0.6
        } else {
            self.time.saturating_sub(self.started).as_secs_f32()
        };
        if elapsed < 0.6 {
            ui.request_animation_frame();
        }
        scroll().width_full().height(0.).min_height(0.).grow(1.).background(PAPER).radius(10.).show(ui, |ui| {
            column().width_full().padding(18.).padding_right(24.).align(Align::Center).show(ui, |ui| {
                column().width(size).gap(14.).show(ui, |ui| {
                    row().justify(Justify::SpaceBetween).align(Align::Center).show(ui, |ui| {
                        text("2048").font_size(80. * scale).weight(800).color(INK).show(ui);
                        row().gap(6.).show(ui, |ui| {
                            component_view(|ui| score(ui, "SCORE", self.score, scale, self.gained, elapsed)).show(ui);
                            component_view(|ui| score(ui, "BEST", self.best, scale, 0, elapsed)).show(ui);
                        });
                    });
                    row().justify(Justify::SpaceBetween).align(Align::Center).gap(10.).show(ui, |ui| {
                        text(locale.text("join-the-numbers-reach-2048", "Join the numbers. Reach 2048!")).font_size(13.)
                            .color(INK).grow(1.).show(ui);
                        if game_button(&locale.text("new-game", "New game")).show(ui).clicked() {
                            self.restart();
                            ui.request_rebuild();
                        }
                    });
                    self.board(ui, locale, size, elapsed);
                    row().gap(8.).justify(Justify::Center).show(ui, |ui| {
                        for (label, direction) in [
                            ("←", Direction::Left), ("↑", Direction::Up),
                            ("↓", Direction::Down), ("→", Direction::Right),
                        ] {
                            if game_button(label).key(label).show(ui).clicked() && self.move_dir(direction) {
                                ui.request_rebuild();
                            }
                        }
                    });
                    text(locale.text("how-to-play", "HOW TO PLAY")).font_size(11.).weight(750).color(INK).show(ui);
                    text(locale.text("use-arrow-keys-wasd-or-hjkl-equal-tiles-merge-once-per-move-r-starts-a-new-game",
                        "Use arrow keys, WASD or HJKL. Equal tiles merge once per move. R starts a new game."))
                        .font_size(12.).color(INK).show(ui);
                });
            });
        });
    }

    #[rustfmt::skip]
    fn board(&mut self, ui: &mut Ui<'_>, locale: &dyn Localizer, size: f32, elapsed: f32) {
        let gap = 15. * size / 500.;
        let cell = (size - gap * 5.) / 4.;
        column().size(size, size).shrink(0.).radius(6.).background(BOARD).show(ui, |ui| {
            for index in 0..16 {
                let x = gap + (index % 4) as f32 * (cell + gap);
                let y = gap + (index / 4) as f32 * (cell + gap);
                box_().key(index).absolute(x, y).size(cell, cell).radius(3.).background(Color::Literal(0xcdc1b4))
                    .show(ui);
            }
            if elapsed < 0.3 {
                for tile in &self.ghosts {
                    tile_view(ui, tile, cell, gap, elapsed, true);
                }
            }
            for tile in &self.tiles {
                tile_view(ui, tile, cell, gap, elapsed, false);
            }
            if self.terminated() && elapsed >= 0.35 {
                column().absolute(0., 0.).size(size, size).radius(6.)
                    .background(if self.over { Color::Literal(0xeee4da) } else { Color::Literal(0xedcf72) })
                    .align(Align::Center).justify(Justify::Center).gap(20.).show(ui, |ui| {
                        let message = if self.over {
                            locale.text("game-over", "Game over!")
                        } else {
                            locale.text("you-win", "You win!")
                        };
                        let alpha = ((elapsed - 0.35) / 0.25).clamp(0., 1.);
                        text(message).font_size(38.).weight(750).color(INK).opacity(alpha).show(ui);
                        row().gap(10.).show(ui, |ui| {
                            if !self.over
                                && game_button(&locale.text("keep-going", "Keep going")).show(ui).clicked()
                            {
                                self.keep_playing = true;
                                ui.request_rebuild();
                            }
                            if game_button(&locale.text("try-again", "Try again")).show(ui).clicked() {
                                self.restart();
                                ui.request_rebuild();
                            }
                        });
                    });
            }
        });
    }
}

#[rustfmt::skip]
fn tile_view(ui: &mut Ui<'_>, tile: &Tile, cell: f32, gap: f32, elapsed: f32, ghost: bool) {
    let frame = tile_frame(tile, cell, gap, elapsed, ghost);
    let [x, y, _, _] = frame.rest;
    let [left, top, size, _] = frame.shown;
    let inset = (cell - size) * 0.5;
    column().key(("tile", tile.id)).absolute(x, y).size(cell, cell).radius(3.).clip(true)
        .translate(left - inset - x, top - inset - y).scale(frame.scale.max(0.001)).background(frame.background)
        .justify(Justify::Center).align(Align::Center).show(ui, |ui| {
            text_fmt(format_args!("{}", tile.value)).font_size(frame.font.max(1.)).weight(750)
                .color(if tile.value <= 4 { INK } else { LIGHT }).show(ui);
        });
}

#[rustfmt::skip]
fn score(ui: &mut Ui<'_>, label: &str, value: u64, scale: f32, gained: u64, elapsed: f32) {
    column().width(82. * scale).padding(8.).radius(3.).background(BOARD).align(Align::Center).gap(2.).show(ui, |ui| {
        text(label).font_size(10.).weight(700).color(LIGHT).show(ui);
        text_fmt(format_args!("{value}")).font_size(22.).weight(750).color(LIGHT).show(ui);
        if gained > 0 && elapsed < 0.6 {
            column().absolute(0., 18.).translate(0., -elapsed / 0.6 * 50.).width(82. * scale).align(Align::Center)
                .show(ui, |ui| {
                    text_fmt(format_args!("+{gained}")).font_size(22.).weight(750).color(INK)
                        .opacity((1. - elapsed / 0.6).max(0.)).show(ui);
                });
        }
    });
}

fn game_button(label: &str) -> plico_tree::widgets::Button<'_> {
    button(label)
        .padding_x(14.)
        .padding_y(8.)
        .radius(3.)
        .background(Color::Literal(0x8f7a66))
        .hover_background(Color::Literal(0x9f8a76))
        .pressed_background(Color::Literal(0x7f6a56))
        .text_color(LIGHT)
        .font_size(13.)
        .weight(650)
}
