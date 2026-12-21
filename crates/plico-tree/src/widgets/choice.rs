//! A choice button bound to application-owned state and an arbitrary value.

use crate::{
    Align, Color, Justify, Ui,
    widgets::{button_base, text},
};

#[must_use = "call .show(ui) to render"]
pub struct Choice<'a, T> {
    label: &'a str,
    selected: &'a mut T,
    value: T,
}

pub fn choice<'a, T: PartialEq>(label: &'a str, selected: &'a mut T, value: T) -> Choice<'a, T> {
    Choice {
        label,
        selected,
        value,
    }
}

impl<T: PartialEq> Choice<'_, T> {
    #[rustfmt::skip]
    pub fn show(self, ui: &mut Ui<'_>) -> bool {
        let metrics = ui.theme().metrics;
        let selected = *self.selected == self.value;
        let response = button_base(self.label).selected(selected).min_height(f32::from(metrics.control_height))
            .radius(f32::from(metrics.radius)).padding_x(f32::from(metrics.space(3)))
            .padding_y(metrics.control_inset(f32::from(metrics.spacing))).align(Align::Center).justify(Justify::Center)
            .background(if selected { Color::Selection } else { Color::Control })
            .hover_background(if selected { Color::Selection } else { Color::ControlHover }).show_children(ui, |ui| {
                text(self.label).semantic_hidden().weight(if selected { 600 } else { 400 })
                    .color(if selected { Color::Accent } else { Color::Foreground }).show(ui);
            });
        if response.clicked() && !selected {
            *self.selected = self.value;
            ui.request_rebuild();
            true
        } else {
            false
        }
    }
}
