use plico_tree::{prelude::*, widgets::InputNavigation};

use super::{ACCENT, HIDDEN, INK, LINE, MUTED, Mines, PANEL, TINTS, action, elevation};

impl Mines {
    #[rustfmt::skip]
    pub(super) fn retained_setup(&mut self, ui: &mut Ui<'_>, width: f32, height: f32) {
        if self.fields.iter().all(String::is_empty) {
            self.fields = [self.columns, self.rows, self.mine_count].map(|value| value.to_string());
        }
        let scale = ((width - 32.) / 440.).min((height - 24.) / 490.).clamp(0.5, 1.);
        let content_width = 440. * scale;
        let preview_height = ((height - 438. * scale - 48.) / scale).clamp(0., 150.);
        column().size_full().align(Align::Center).justify(Justify::Center).show(ui, |ui| {
            column().width(content_width).align(Align::Center).show(ui, |ui| {
                text("Mines").font_size(34. * scale).weight(700).color(INK).show(ui);
                box_().height(8. * scale).show(ui);
                text("Choose a field and how many mines hide in it.").font_size(14. * scale).color(MUTED)
                    .show(ui);
                if preview_height >= 48. {
                    box_().height(24. * scale).show(ui);
                    preview(ui, self.columns, self.rows, content_width * 0.66, preview_height * scale);
                }
                box_().height(28. * scale).show(ui);
                row().align(Align::Center).justify(Justify::Center).show(ui, |ui| {
                    for (index, caption) in
                        ["COLUMNS", "ROWS", "MINES"].into_iter().enumerate()
                    {
                        if index == 1 {
                            column().width(44. * scale).align(Align::Center).show(
                                ui,
                                |ui| {
                                    text("×").font_size(24.).color(MUTED).show(ui);
                                },
                            );
                        } else if index == 2 {
                            column().width(37. * scale).align(Align::Center).show(
                                ui,
                                |ui| {
                                    box_().size(1., 40. * scale).background(LINE).show(ui);
                                },
                            );
                        }
                        ui.keyed(caption, |ui| {
                            self.retained_field(ui, index, caption, scale)
                        });
                    }
                });
                box_().height(12. * scale).show(ui);
                let count = self.columns * self.rows;
                let density = self.mine_count as f64 / count as f64 * 100.;
                let hint = if self.custom_mines {
                    format!(
                        "{density:.1}% of {count} tiles · {} suggested",
                        Self::suggested_mines(self.columns, self.rows)
                    )
                } else {
                    format!("{density:.1}% of {count} tiles")
                };
                text(hint).font_size(12. * scale).color(MUTED).show(ui);
                box_().height(24. * scale).show(ui);
                if action(ui, "Start sweeping", 220. * scale, 48. * scale, true) {
                    self.restart();
                    ui.request_rebuild();
                }
                box_().height(28. * scale).show(ui);
                row().width_full().gap(12.).align(Align::Center).show(ui, |ui| {
                    box_().height(1.).width(0.).grow(1.).background(LINE).show(ui);
                    text("or pick a classic").font_size(12. * scale).color(MUTED).show(ui);
                    box_().height(1.).width(0.).grow(1.).background(LINE).show(ui);
                });
                box_().height(16. * scale).show(ui);
                self.retained_presets(ui, (content_width - 24. * scale) / 3., scale);
                box_().height(20. * scale).show(ui);
                text("Tab to select · ↑ ↓ adjust · type a number · Enter to start").font_size(11. * scale)
                    .color(MUTED).show(ui);
            });
        });
    }

    #[rustfmt::skip]
    fn retained_field(&mut self, ui: &mut Ui<'_>, index: usize, caption: &str, scale: f32) {
        let value = [self.columns, self.rows, self.mine_count][index];
        let selected = self.selected_field == index;
        let digits = self.fields[index].len().clamp(1, 4);
        let font = if digits >= 4 { 31. } else { 40. };
        column().width(112. * scale).align(Align::Center).gap(10. * scale).show(ui, |ui| {
            let response = column().size(112. * scale, 84. * scale).radius(18. * scale).background(PANEL).border(
                if selected { 2. } else { 1.5 },
                if selected { ACCENT } else { LINE },
            ).elevation(elevation(3., 12., 0.07)).align(Align::Center).justify(Justify::Center).show(ui, |ui| {
                text_input(caption, &mut self.fields[index]).borderless().padding_zero()
                    .size(112. * scale, 84. * scale).padding_x(
                    ((112. - digits as f32 * font * 0.63 - 4.) * 0.5).max(0.) * scale,
                ).font_size(font * scale).background(Color::Rgba(0)).color(INK).navigation(true)
                    .autofocus(index == 0).show(ui)
            }).inner;
            text(caption).font_size(11. * scale).weight(600).color(MUTED).show(ui);
            if response.focused && self.selected_field != index {
                self.selected_field = index;
                ui.request_rebuild();
            }
            if response.changed() {
                self.selected_field = index;
                self.fields[index].retain(|ch| ch.is_ascii_digit());
                if let Ok(number) = self.fields[index].parse() {
                    self.edit_number(number);
                    self.sync_field(index);
                }
                ui.request_rebuild();
            }
            if let Some(navigation) = response.navigation() {
                let next = match navigation {
                    InputNavigation::Previous => value.saturating_add(1),
                    InputNavigation::Next => value.saturating_sub(1),
                    _ => value,
                };
                self.selected_field = index;
                self.edit_number(next);
                self.sync_field(index);
                ui.request_rebuild();
            } else if !response.focused {
                let next = value.to_string();
                if self.fields[index] != next {
                    self.fields[index] = next;
                    ui.request_rebuild();
                }
            }
            if response.submitted() {
                self.restart();
                ui.request_rebuild();
            }
        });
    }

    fn sync_field(&mut self, index: usize) {
        self.fields[index] = [self.columns, self.rows, self.mine_count][index].to_string();
    }

    #[rustfmt::skip]
    fn retained_presets(&mut self, ui: &mut Ui<'_>, width: f32, scale: f32) {
        row().gap(12. * scale).show(ui, |ui| {
            for (label, columns, rows, mines) in [
                ("Easy", 9, 9, 10),
                ("Medium", 16, 16, 40),
                ("Hard", 30, 16, 99),
            ] {
                if button_base(label).key(label).size(width, 72. * scale).padding(0.).radius(14. * scale)
                    .align(Align::Center).justify(Justify::Center).gap(5.).background(PANEL)
                    .hover_background(Color::Literal(0xffffff)).pressed_background(HIDDEN).border(1., LINE)
                    .elevation(elevation(2., 8., 0.08)).show_children(ui, |ui| {
                        text(label).font_size(14. * scale).weight(600).color(INK).semantic_hidden().show(ui);
                        text_fmt(format_args!("{columns} × {rows} · {mines} mines")).font_size(11. * scale).color(MUTED)
                            .show(ui);
                    }).clicked()
                {
                    self.custom_mines = false;
                    self.configure(columns, rows, mines);
                    ui.request_rebuild();
                }
            }
        });
    }
}

#[rustfmt::skip]
fn preview(ui: &mut Ui<'_>, columns: usize, rows: usize, width: f32, height: f32) {
    let pitch = (width / columns as f32).min(height / rows as f32).min(15.);
    let max_side = columns.max(rows) as f32;
    column().size(pitch * columns as f32, pitch * rows as f32).show(ui, |ui| {
        for y in 0..rows {
            for x in 0..columns {
                let mut hash = (x as u32).wrapping_mul(374761393).wrapping_add((y as u32).wrapping_mul(668265263));
                hash = (hash ^ (hash >> 13)).wrapping_mul(1274126177);
                hash ^= hash >> 16;
                let u = (x as f32 + 0.5 - columns as f32 * 0.4) / max_side;
                let v = (y as f32 + 0.5 - rows as f32 * 0.56) / max_side;
                let distance = u.hypot(v) + (hash & 255) as f32 / 255. * 0.07;
                let color = if distance < 0.2 {
                    TINTS[0]
                } else if distance < 0.26 { TINTS[1 + hash as usize % 3] } else { 0xcbd1c8 };
                box_().key(y * columns + x).absolute(x as f32 * pitch, y as f32 * pitch)
                    .size(pitch * 0.88, pitch * 0.88).radius((pitch * 0.22).min(3.))
                    .background(Color::Literal(color)).show(ui);
            }
        }
    });
}
