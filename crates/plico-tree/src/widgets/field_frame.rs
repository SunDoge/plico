use plico::Metrics;

use super::{
    Button, Flex, InputNavigation, TextInput, TextInputResponse, button, button_base, row,
};
use crate::{Align, Color, Length, Ui};

pub(super) fn field_row(metrics: Metrics) -> Flex {
    row()
        .min_height(f32::from(metrics.control_height))
        .align(Align::Center)
        .radius(f32::from(metrics.radius))
        .background(Color::Surface)
        .border(1., Color::Border)
}

pub(super) fn choice_chevron(ui: &mut Ui<'_>, size: f32) {
    super::icon(&plico::icons::CHEVRON_DOWN)
        .size(size, size)
        .color(Color::Muted)
        .show(ui);
}

pub(super) fn choice_trigger(label: &str, metrics: Metrics) -> Button<'_> {
    let spacing = f32::from(metrics.spacing);
    button_base(label)
        .min_height(f32::from(metrics.control_height))
        .max_width(Length::Percent(100.))
        .padding_x(spacing * 2.5)
        .padding_y(metrics.control_inset(spacing * 1.5))
        .align(Align::Center)
        .radius(f32::from(metrics.radius))
        .background(Color::Control)
        .hover_background(Color::ControlHover)
        .pressed_background(Color::ControlPressed)
        .border(1., Color::Border)
}

pub(super) fn input_border(focused: bool) -> Color {
    if focused {
        Color::Accent
    } else {
        Color::Border
    }
}

#[rustfmt::skip]
pub(super) fn stepped_input(
    ui: &mut Ui<'_>,
    label: &str,
    input: TextInput<'_>,
    [at_min, at_max]: [bool; 2],
) -> (TextInputResponse, i32) {
    let metrics = ui.theme().metrics;
    let space = |units| f32::from(metrics.space(units));
    row().gap(space(1)).shrink(0.).align(Align::Center).show(ui, |ui| {
        let response = input.width(space(20)).min_width(0.).shrink(1.).show(ui);
        let mut direction = match response.navigation() {
            Some(InputNavigation::Previous) => 1,
            Some(InputNavigation::Next) => -1,
            _ => 0,
        };
        for (symbol, action, delta, disabled) in
            [("−", "Decrease", -1, at_min), ("+", "Increase", 1, at_max)]
        {
            if button(symbol).aria_label(format!("{action} {label}")).padding_y(metrics.control_inset(space(1)))
                .padding_x(space(2)).disabled(disabled).key(action).show(ui).clicked()
            {
                direction = delta;
            }
        }
        (response, direction)
    }).inner
}
