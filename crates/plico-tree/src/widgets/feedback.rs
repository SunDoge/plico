//! Inline feedback composed from retained layout, icon and button primitives.

use crate::{
    Component, component_view,
    style::{Align, Color},
    ui::Ui,
    widgets::{button_base, column, icon, row, text},
};

pub use plico::Tone;

/// A compact status pill. Neutral styling follows MyGO's badge.
///
/// Geometry adapted from MyGO `ui/sidebar.go` at `e577a4d7` (MIT).
#[rustfmt::skip]
pub fn badge(label: &str, tone: Tone) -> impl Component<Response = ()> + '_ {
    component_view(move |ui| {
        let theme = *ui.theme();
        let foreground = if tone == Tone::Neutral { Color::Foreground } else { tone.color() };
        ui.scope(|ui| {
            row().padding_x(f32::from(theme.metrics.space(1)) * 1.5).radius(999.).shrink(0.)
                .background(theme.with_alpha(foreground, 0.1)).show(ui, |ui| {
                    text(label).font_size(f32::from(theme.metrics.font_size.saturating_sub(2))).color(foreground).show(ui);
                });
        });
    })
}

/// A titled inline message announced without moving keyboard focus.
#[rustfmt::skip]
pub fn alert(ui: &mut Ui<'_>, tone: Tone, title: &str, message: &str) {
    let label = match (title.is_empty(), message.is_empty()) {
        (true, _) => message.to_owned(),
        (_, true) => title.to_owned(),
        _ => format!("{title} {message}"),
    };
    ui.scope(|ui| {
        let metrics = ui.theme().metrics;
        row().aria_alert(label).width_full().shrink(0.).gap(12.).padding(14.).radius(f32::from(metrics.panel_radius()))
            .background(Color::Control).border(1., Color::Border).align(Align::Start).show(ui, |ui| {
                icon(&plico::icons::INFO).size(20., 20.).color(tone.color()).show(ui);
                column().width(0.).grow(1.).min_width(0.).gap(5.).show(ui, |ui| {
                    if !title.is_empty() {
                        text(title).weight(600).show(ui);
                    }
                    if !message.is_empty() {
                        text(message).color(Color::Muted).show(ui);
                    }
                });
            });
    });
}

/// A dismissible message. Returns true when the user dismisses it.
#[rustfmt::skip]
pub fn notification(ui: &mut Ui<'_>, message: &str, visible: &mut bool, tone: Tone) -> bool {
    if !*visible {
        return false;
    }
    let metrics = ui.theme().metrics;
    let dismissed = ui.scope(|ui| {
        row().width_full().shrink(0.).padding(12.).gap(12.).radius(f32::from(metrics.panel_radius()))
            .background(Color::Control).border(1., Color::Border).align(Align::Center).show(ui, |ui| {
                column().width(0.).grow(1.).min_width(0.).show(ui, |ui| {
                    text(message).color(tone.color()).show(ui);
                });
                button_base("Dismiss notification").size(24., 24.).shrink(0.).center().radius(f32::from(metrics.radius))
                    .hover_background(Color::ControlHover).show_children(ui, |ui| {
                        icon(&plico::icons::X).size(14., 14.).color(Color::Muted).show(ui);
                    }).clicked()
            }).inner
    });
    if dismissed {
        *visible = false;
    }
    dismissed
}
