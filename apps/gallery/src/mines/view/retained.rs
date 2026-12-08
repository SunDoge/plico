//! Graphite Mines composition on the retained tree.

mod effects;
mod setup;

use std::time::Duration;

use plico_tree::{prelude::*, widgets::reveal};

use super::{
    ACCENT, CLOCK, FLAG, HIDDEN, INK, INKS, LINE, MINE, MUTED, Mines, PAGE, PANEL, Status, TINTS,
    ease, shadow, stamp,
};

impl Mines {
    #[rustfmt::skip]
    pub(crate) fn show_retained(&mut self, ui: &mut Ui<'_>, collapsed: bool, key: Option<&str>) {
        self.time = ui.now();
        self.reduced_motion = ui.display_preferences().reduce_motion;
        self.columns = self.columns.clamp(1, 64);
        self.rows = self.rows.clamp(1, 64);
        self.mine_count = self.mine_count.min(Self::maximum_mines(self.columns, self.rows));
        if self.playing && self.cells.len() != self.columns * self.rows {
            self.restart();
        }
        if let Some(key) = key {
            self.key(key);
        }
        let [width, height] = ui.viewport_size();
        let width = (width - if collapsed { 68. } else { 224. } - 48.).max(240.);
        let height = (height - 100.).max(300.);
        column().width_full().height(0.).grow(1.).min_height(0.).background(PAGE).radius(16.).clip(true).show(ui, |ui| {
            if self.playing {
                self.retained_board(ui, width, height);
            } else {
                self.retained_setup(ui, width, height);
            }
        });
    }

    #[rustfmt::skip]
    fn retained_board(&mut self, ui: &mut Ui<'_>, width: f32, height: f32) {
        let board = Board::fit(width, height, self.columns, self.rows);
        let now = self.time.as_secs_f64();
        let result = self.ended() && (self.reduced_motion || now >= self.result_at);
        if self.ended() && !result {
            ui.request_rebuild_at(Duration::from_secs_f64(self.result_at));
        }
        if self.status == Status::Running {
            ui.request_rebuild_at(self.started.saturating_add(Duration::from_secs(self.elapsed().as_secs() + 1)));
        }
        column().size_full().padding(board.margin).gap(16.).show(ui, |ui| {
            self.retained_toolbar(ui, board.compact, width);
            column().width_full().height(0.).grow(1.).align(Align::Center).justify(Justify::Center).show(ui, |ui| {
                column().size(board.width, board.height).shrink(0.).radius(16.).background(PANEL).border(1., LINE)
                    .elevation(elevation(4., 18., 0.05)).show(ui, |ui| {
                        self.retained_cells(ui, board, result);
                        if self.ended() && !self.reduced_motion {
                            effects::celebrate(ui, self.status, self.finished, self.exploded, board, self.columns);
                        }
                        if result {
                            self.retained_result(ui, board, width);
                        }
                    });
            });
            text("Click to reveal · right-click / F to flag · click a number to clear around it · R to restart")
                .font_size(if board.compact { 10. } else { 11. }).color(MUTED).show(ui);
        });
    }

    #[rustfmt::skip]
    #[component]
    fn retained_toolbar(&mut self, ui: &mut Ui<'_>, compact: bool, width: f32) {
        row().width_full().height(40.).align(Align::Center).justify(Justify::SpaceBetween).show(ui, |ui| {
            if component_view(|ui| {
                action(ui, if compact { "←" } else { "←  Sizes" }, if compact { 40. } else { 96. }, 40., false)
            }).show(ui)
            {
                self.playing = false;
                ui.request_rebuild();
            }
            row().gap(10.).show(ui, |ui| {
                component_view(|ui| {
                    chip(ui, &FLAG, &format!("{}", self.mine_count as isize - self.flags() as isize),
                        if compact { 76. } else { 96. })
                }).show(ui);
                if width > 350. {
                    component_view(|ui| {
                        chip(ui, &CLOCK, &stamp(self.elapsed().as_secs()), if compact { 94. } else { 106. })
                    }).show(ui);
                }
            });
            if component_view(|ui| {
                action(ui, if compact { "↻" } else { "New game" }, if compact { 40. } else { 116. }, 40., false)
            }).show(ui)
            {
                self.restart();
                ui.request_rebuild();
            }
        });
    }

    #[rustfmt::skip]
    fn retained_cells(&mut self, ui: &mut Ui<'_>, board: Board, result: bool) {
        let request_focus = std::mem::take(&mut self.focus_cursor);
        let previous_hover = self.hovered.take();
        let mut pressed = None;
        let mut focused = None;
        let mut activate = None;
        for (index, &cell) in self.cells.iter().enumerate() {
            let revealed = cell.open;
            let [x, y] = board.position(index, self.columns);
            let name = if cell.flagged {
                "flagged".into()
            } else if !revealed {
                "hidden".into()
            } else if cell.mine { "mine".into() } else { format!("{} adjacent mines", cell.adjacent) };
            let label = format!(
                "Row {}, column {}: {name}",
                index / self.columns + 1,
                index % self.columns + 1
            );
            let selected = index == self.cursor && self.keyboard_cursor && !result;
            let tint = if revealed {
                if cell.mine { 0xf0d6cf } else { TINTS[cell.adjacent.min(8) as usize] }
            } else {
                0xcbd1c8
            };
            let builder = button_base(label).key(index).absolute(x, y).size(board.tile, board.tile)
                .radius(board.tile * 0.2).padding(0.).focus_ring_color(Color::Rgba(0)).track_hover().track_press()
                .secondary_clicks().disabled(result);
            let pressure = if revealed {
                0.
            } else {
                self.pressed_cell.map_or(0., |j| {
                    let d = self.distance(index, j) as f32 * board.pitch;
                    let radius = (board.pitch * 2.6).max(72.);
                    (1. - d * d / (radius * radius)).max(0.).powi(2)
                })
            };
            let (id, response) = builder.show_children_id(ui, |ui| {
                let hot = previous_hover == Some(index);
                let scale = 1. + if hot && !revealed { 0.07 } else { 0. } - pressure * 0.2;
                column().size_full().scale(scale).show(ui, |ui| {
                    let tinted = Color::Literal(if hot && !revealed { 0xdce2d8 } else { tint });
                    let mut face = reveal().size_full().radius(board.tile * 0.2).align(Align::Center)
                        .justify(Justify::Center).background(tinted).border(if selected { 1.5 } else { 0. }, ACCENT);
                    let has_content = board.tile >= 10. && (cell.mine || cell.adjacent > 0);
                    if revealed
                        && !cell.flagged
                        && !self.reduced_motion
                        && let Ok(at) = Duration::try_from_secs_f64(cell.reveal_at)
                    {
                        face = face.timing(
                            at,
                            if has_content { Duration::from_millis(240) } else { Duration::ZERO },
                        ).placeholder(HIDDEN);
                    }
                    face.show(ui, |ui| {
                        if board.tile >= 10. && (cell.flagged || revealed && has_content) {
                            if cell.flagged {
                                svg(&FLAG).size(board.tile * 0.58, board.tile * 0.58).show(ui);
                            } else if cell.mine {
                                svg(&MINE).size(board.tile * 0.6, board.tile * 0.6).show(ui);
                            } else {
                                text_fmt(format_args!("{}", cell.adjacent)).font_size((board.tile * 0.47).max(8.))
                                    .weight(650).color(Color::Literal(INKS[cell.adjacent.min(8) as usize])).show(ui);
                            }
                            if self.status == Status::Lost && cell.flagged && !cell.mine {
                                text("×").font_size(board.tile * 0.7).color(INK).show(ui);
                            }
                        }
                    });
                });
            });
            if request_focus && self.cursor == index {
                ui.request_focus(id);
            }
            if response.hovered() {
                self.hovered = Some(index);
            }
            if response.response.focused() {
                focused = Some(index);
            }
            if response.response.pressed() {
                pressed = Some(index);
            }
            if response.response.secondary_clicked() || response.clicked() {
                activate = Some((index, response.response.secondary_clicked()));
            }
        }
        if self.pressed_cell != pressed || self.hovered != previous_hover {
            self.pressed_cell = pressed;
            ui.request_rebuild();
        }
        if !request_focus && let Some(index) = focused {
            self.cursor = index;
        }
        if !self.ended()
            && let Some((index, secondary)) = activate
        {
            let changed = if self.cells[index].open {
                self.chord(index)
            } else if secondary {
                self.flag(index)
            } else {
                self.cursor = index;
                self.reveal(index)
            };
            if changed {
                ui.request_rebuild();
            }
        }
    }

    #[rustfmt::skip]
    #[component]
    fn retained_result(&mut self, ui: &mut Ui<'_>, board: Board, width: f32) {
        let progress = effects::result_progress(ui, self.result_at);
        box_().absolute(0., 0.).size(board.width, board.height).radius(16.).background(PAGE).opacity(progress * 0.86)
            .show(ui);
        let card_width = 340_f32.min((width - 48.).max(220.));
        column().absolute((board.width - card_width) / 2., (board.height - 232.) / 2.)
            .translate(0., (1. - progress) * 18.).size(card_width, 232.).opacity(progress).radius(22.).background(PANEL)
            .border(1., LINE).elevation(elevation(12., 48., 0.15)).align(Align::Center).justify(Justify::Center)
            .gap(12.).show(ui, |ui| {
                svg(if self.status == Status::Won { &FLAG } else { &MINE }).size(44., 44.).show(ui);
                text(if self.status == Status::Won { "Field cleared" } else { "Boom." }).font_size(28.).weight(700)
                    .color(INK).show(ui);
                text_fmt(format_args!(
                "{} · {} × {} · {} mines",
                stamp(self.elapsed().as_secs()),
                self.columns,
                self.rows,
                self.mine_count
            )).font_size(12.).color(MUTED).show(ui);
                row().gap(10.).show(ui, |ui| {
                    if component_view(|ui| {
                        action(ui, "Change size", (card_width - 50.) / 2., 40., false)
                    }).show(ui)
                    {
                        self.playing = false;
                        ui.request_rebuild();
                    }
                    if component_view(|ui| {
                        action(ui, "Play again", (card_width - 50.) / 2., 40., true)
                    }).show(ui)
                    {
                        self.restart();
                        ui.request_rebuild();
                    }
                });
            });
    }
}

#[derive(Clone, Copy)]
struct Board {
    compact: bool,
    margin: f32,
    pad: f32,
    pitch: f32,
    tile: f32,
    width: f32,
    height: f32,
}

impl Board {
    fn fit(width: f32, height: f32, columns: usize, rows: usize) -> Self {
        let compact = width < 560.;
        let margin = if compact { 12. } else { 24. };
        let pad = if compact { 6. } else { 10. };
        let pitch = ((width - margin * 2. - pad * 2.) / columns as f32)
            .min((height - 116. - pad * 2.) / rows as f32)
            .clamp(3., 54.);
        let gap = if pitch >= 12. {
            pitch * 0.09
        } else if pitch >= 6. {
            1.
        } else {
            0.5
        };
        Self {
            compact,
            margin,
            pad,
            pitch,
            tile: pitch - gap,
            width: pitch * columns as f32 + pad * 2.,
            height: pitch * rows as f32 + pad * 2.,
        }
    }

    fn position(self, index: usize, columns: usize) -> [f32; 2] {
        let start = self.pad + (self.pitch - self.tile) * 0.5;
        [
            start + (index % columns) as f32 * self.pitch,
            start + (index / columns) as f32 * self.pitch,
        ]
    }
}

fn elevation(y: f32, blur: f32, opacity: f32) -> Elevation {
    Elevation {
        contact: Some(shadow(y, blur, opacity)),
        ambient: None,
    }
}

#[rustfmt::skip]
fn action(ui: &mut Ui<'_>, label: &str, width: f32, height: f32, primary: bool) -> bool {
    button_base(label).size(width, height).padding(0.).radius(14.).align(Align::Center).justify(Justify::Center)
        .background(if primary { ACCENT } else { PANEL })
        .hover_background(if primary { Color::Literal(0x7caa9a) } else { Color::Literal(0xffffff) })
        .pressed_background(if primary { Color::Literal(0x557f71) } else { HIDDEN })
        .border(if primary { 0. } else { 1. }, LINE)
        .elevation(if primary { elevation(4., 16., 0.18) } else { elevation(2., 8., 0.06) }).show_children(ui, |ui| {
            text(label).font_size(14.).weight(600).color(if primary { Color::Literal(0xffffff) } else { INK })
                .semantic_hidden().show(ui);
        }).clicked()
}

#[rustfmt::skip]
fn chip(ui: &mut Ui<'_>, icon_asset: &plico::SvgAsset, value: &str, width: f32) {
    row().size(width, 40.).radius(12.).background(PANEL).border(1., LINE).align(Align::Center).justify(Justify::Center)
        .gap(8.).show(ui, |ui| {
            svg(icon_asset).size(18., 18.).show(ui);
            text(value).font_size(15.).weight(600).color(INK).show(ui);
        });
}
