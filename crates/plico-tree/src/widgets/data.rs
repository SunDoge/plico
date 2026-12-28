//! Navigation and structured data widgets composed from `plico-tree` owned builders.
//!
//! Covers: `pagination`, `ruby_text`, `link`, `fieldset`, `property_field`,
//! `settings_section`, `settings_row` and `grid_view`.

use crate::Component;

use crate::{
    style::{Align, Color},
    ui::Ui,
    widgets::{button, button_base, column, control_row, divider, grid, row, spacer, text},
};

/// One-based pagination with at most five numeric buttons regardless of the total.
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
    let result = control_row(4.).named_semantics(plico_renderer::SemanticRole::Navigation, "Pagination")
        .wrap(true).show(ui, |ui| {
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
#[derive(plico::Defaults)]
#[required(base)]
pub struct RubyText<'a> {
    base: &'a str,
    annotation: Option<&'a str>,
    font_size: Option<f32>,
}

pub fn ruby_text(base: &str) -> RubyText<'_> {
    RubyText::with_defaults(base)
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

leaf_component!(RubyText<'_> => ());

/// Clickable accented link; returns `true` when clicked.
#[rustfmt::skip]
pub fn link(ui: &mut Ui<'_>, label: &str) -> bool {
    ui.scope(|ui| {
        button_base(label).choice(plico_renderer::SemanticRole::Link).padding([2., 4.]).radius(4.)
            .hover_background(Color::ControlHover).child(
                text(label).font_size(13.).weight(500).color(Color::Accent).semantic_hidden()).show(ui).clicked()
    })
}

/// Structured settings section card.
#[rustfmt::skip]
pub fn settings_section<R>(
    ui: &mut Ui<'_>,
    title: &str,
    description: Option<&str>,
    body: impl FnOnce(&mut Ui<'_>) -> R,
) -> R {
    ui.scope(|ui| {
        column().width_full().padding(16.).gap(12.).radius(10.).background(Color::Panel)
            .border(1., Color::Border).show(ui, |ui| {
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
#[rustfmt::skip]
pub fn settings_row<R>(
    ui: &mut Ui<'_>,
    title: &str,
    description: Option<&str>,
    control: impl FnOnce(&mut Ui<'_>) -> R,
) -> R {
    ui.scope(|ui| {
        control_row(12.).width_full().show(ui, |ui| {
            column().flex_width().gap(2.).show(ui, |ui| {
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
#[rustfmt::skip]
pub fn grid_view(
    ui: &mut Ui<'_>,
    columns: usize,
    count: usize,
    mut render_item: impl FnMut(&mut Ui<'_>, usize),
) {
    ui.scope(|ui| {
        grid().width_full().equal_columns(columns).gap(12.).show(ui, |ui| {
            for i in 0..count {
                ui.keyed(i, |ui| render_item(ui, i));
            }
        });
    });
}
