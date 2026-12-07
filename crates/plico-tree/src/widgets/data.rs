//! Navigation and structured data widgets composed from `plico-tree` owned builders.
//!
//! Covers: `pagination`, `ruby_text`, `link`, `fieldset`, `property_field`,
//! `settings_section`, `settings_row`, `grid_view`, and `outline_row`.

use std::hash::Hash;

use plico::Track;

use crate::{
    style::{Align, Color},
    ui::Ui,
    widgets::{TableColumn, button, button_base, column, divider, grid, row, spacer, text},
};

/// One-based pagination with at most five numeric buttons regardless of the total.
#[track_caller]
#[rustfmt::skip]
pub fn pagination(ui: &mut Ui<'_>, page: &mut usize, total_pages: usize) -> bool {
    let total = total_pages.max(1);
    let current = (*page).clamp(1, total);
    let pages = [
        1,
        current.saturating_sub(1).max(1),
        current,
        current.saturating_add(1).min(total),
        total,
    ];
    let result = row().named_semantics(plico_renderer::SemanticRole::Navigation, "Pagination").gap(4.).wrap(true)
        .align(Align::Center).show(ui, |ui| {
            let mut selected = current;
            if button("Previous").aria_label("Previous page").ghost().disabled(current == 1).show(ui).clicked()
                && current > 1
            {
                selected = current - 1;
            }
            let mut previous = 0;
            for number in pages {
                if number == previous {
                    continue;
                }
                if previous > 0 && number - previous > 1 {
                    text("…").key(("gap", number)).color(Color::Muted).semantic_hidden().show(ui);
                }
                let control = button(number.to_string()).aria_label(format!("Page {number}")).key(number)
                    .current_page(number == current);
                let control = if current == number { control.primary() } else { control.ghost() };
                if control.show(ui).clicked() {
                    selected = number;
                }
                previous = number;
            }
            if button("Next").aria_label("Next page").ghost().disabled(current == total).show(ui).clicked()
                && current < total
            {
                selected = current + 1;
            }
            selected
        }).inner;
    *page = result;
    result != current
}

#[must_use = "call .show(ui) to render"]
pub struct RubyText<'a> {
    base: &'a str,
    annotation: Option<&'a str>,
    font_size: Option<f32>,
}

pub fn ruby_text(base: &str) -> RubyText<'_> {
    RubyText {
        base,
        annotation: None,
        font_size: None,
    }
}

impl<'a> RubyText<'a> {
    pub fn annotation(mut self, annotation: &'a str) -> Self {
        self.annotation = Some(annotation);
        self
    }

    pub fn font_size(mut self, size: f32) -> Self {
        if size.is_finite() && size > 0. {
            self.font_size = Some(size);
        }
        self
    }

    /// Keep the reading slot even when a fragment has no annotation, aligning adjacent baselines.
    #[track_caller]
    #[rustfmt::skip]
    pub fn show(self, ui: &mut Ui<'_>) {
        let metrics = ui.theme().metrics;
        let base_size = self.font_size.unwrap_or(f32::from(metrics.font_size));
        let annotation_size = f32::from(metrics.label_size);
        column().align(Align::Center).shrink(0.).show(ui, |ui| {
            row().height(annotation_size * 1.5).shrink(0.).align(Align::Center).show(ui, |ui| {
                if let Some(annotation) = self.annotation {
                    text(annotation).font_size(annotation_size).color(Color::Muted).show(ui);
                }
            });
            text(self.base).font_size(base_size).show(ui);
        });
    }
}

/// Clickable accented link; returns `true` when clicked.
#[track_caller]
#[rustfmt::skip]
pub fn link(ui: &mut Ui<'_>, label: &str) -> bool {
    ui.scope(|ui| {
        button_base(label).choice(plico_renderer::SemanticRole::Link, false).padding_x(4.).padding_y(2.).radius(4.)
            .hover_background(Color::ControlHover).show_children(ui, |ui| {
                text(label).font_size(13.).weight(500).color(Color::Accent).semantic_hidden().show(ui);
            }).clicked()
    })
}

/// Structured settings section card.
#[track_caller]
#[rustfmt::skip]
pub fn settings_section<R>(
    ui: &mut Ui<'_>,
    title: &str,
    description: Option<&str>,
    body: impl FnOnce(&mut Ui<'_>) -> R,
) -> R {
    ui.scope(|ui| {
        column().width_full().padding(16.).gap(12.).radius(10.).background(Color::Panel).border(1., Color::Border)
            .show(ui, |ui| {
                column().gap(3.).show(ui, |ui| {
                    text(title).font_size(15.).weight(650).show(ui);
                    if let Some(desc) = description {
                        text(desc).font_size(12.).color(Color::Muted).show(ui);
                    }
                });
                divider().show(ui);
                body(ui)
            }).inner
    })
}

/// Single settings row with title/description on the left and control on the right.
#[track_caller]
#[rustfmt::skip]
pub fn settings_row<R>(
    ui: &mut Ui<'_>,
    title: &str,
    description: Option<&str>,
    control: impl FnOnce(&mut Ui<'_>) -> R,
) -> R {
    ui.scope(|ui| {
        row().width_full().gap(12.).align(Align::Center).show(ui, |ui| {
            column().width(0.).grow(1.).gap(2.).show(ui, |ui| {
                text(title).font_size(13.).weight(550).show(ui);
                if let Some(desc) = description {
                    text(desc).font_size(12.).color(Color::Muted).show(ui);
                }
            });
            spacer().show(ui);
            control(ui)
        }).inner
    })
}

/// Equal-track multi-column card grid view.
#[track_caller]
#[rustfmt::skip]
pub fn grid_view(
    ui: &mut Ui<'_>,
    columns: usize,
    count: usize,
    mut render_item: impl FnMut(&mut Ui<'_>, usize),
) {
    let cols = columns.max(1);
    ui.scope(|ui| {
        grid().width_full().grid_columns(std::iter::repeat_n(Track::Fr(1.), cols)).gap(12.).show(ui, |ui| {
            for i in 0..count {
                ui.keyed(i, |ui| render_item(ui, i));
            }
        });
    });
}

/// Expandable hierarchical outline-table row; returns `true` when clicked.
#[track_caller]
#[rustfmt::skip]
pub fn outline_row(
    ui: &mut Ui<'_>,
    key: impl Hash,
    depth: usize,
    selected: bool,
    open: Option<&mut bool>,
    columns: &[TableColumn<'_>],
    cells: &[&str],
) -> bool {
    ui.keyed(key, |ui| {
        let indent = depth as f32 * 16.;
        let prefix = match &open {
            Some(flag) => {
                if **flag { "▾ " } else { "▸ " }
            }
            None => "  ",
        };
        let label = cells.first().copied().unwrap_or("");
        let tracks = columns.iter().map(|c| Track::Fr(c.weight));
        let clicked = button_base(label).selected(selected).width_full().padding(0.)
            .background(if selected { Color::Selection } else { Color::Panel }).hover_background(Color::ControlHover)
            .show_children(ui, |ui| {
                grid().width_full().grid_columns(tracks).gap(12.).padding_x(12.).padding_y(7.).show(ui, |ui| {
                    for (i, &cell) in cells.iter().enumerate() {
                        if i == 0 {
                            row().key(i).padding_left(indent).gap(4.).align(Align::Center).show(ui, |ui| {
                                text(prefix).font_size(12.).color(Color::Muted).show(ui);
                                text(cell).font_size(13.).weight(if selected { 600 } else { 400 }).show(ui);
                            });
                        } else {
                            text(cell).key(i).font_size(13.).color(Color::Muted).show(ui);
                        }
                    }
                });
            }).clicked();
        if clicked && let Some(flag) = open {
            *flag = !*flag;
        }
        clicked
    })
}
