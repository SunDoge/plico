//! Complete selection & overlay control family composed from `plico-tree` owned builders.
//!
//! Covers `toggle_button` and `toast_host`.

use crate::{
    style::{Align, Color},
    ui::Ui,
    widgets::{Tone, button, button_base, column, row, spacer, text, toast},
};

/// Controlled toggle button with a pressed accessibility state.
#[must_use = "call .show(ui) to render"]
pub struct ToggleButton<'a> {
    label: &'a str,
    active: &'a mut bool,
    disabled: bool,
}

pub fn toggle_button<'a>(label: &'a str, active: &'a mut bool) -> ToggleButton<'a> {
    ToggleButton {
        label,
        active,
        disabled: false,
    }
}

impl ToggleButton<'_> {
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    #[track_caller]
    #[rustfmt::skip]
    pub fn show(self, ui: &mut Ui<'_>) -> bool {
        let response = button_base(self.label).toggle_state(*self.active).selected(*self.active).disabled(self.disabled)
            .padding_x(12.).padding_y(6.).radius(6.)
            .background(if *self.active { Color::Accent } else { Color::Control })
            .hover_background(if *self.active { Color::AccentHover } else { Color::ControlHover }).border(1.,
                if *self.active { Color::Accent } else { Color::Border }).show_children(ui, |ui| {
            text(self.label).font_size(13.).weight(if *self.active { 600 } else { 500 })
                .color(if *self.active { Color::OnAccent } else { Color::Foreground }).semantic_hidden().show(ui);
        });
        if response.clicked() {
            *self.active = !*self.active;
            ui.request_rebuild();
        }
        response.clicked()
    }
}

/// Managed stack of dismissible toast notifications.
#[track_caller]
#[rustfmt::skip]
pub fn toast_host(ui: &mut Ui<'_>, toasts: &mut Vec<(Tone, String)>) {
    ui.scope(|ui| {
        let mut dismiss = None;
        column().gap(8.).show(ui, |ui| {
            for (i, (tone, msg)) in toasts.iter().enumerate() {
                row().key(i).gap(6.).align(Align::Center).show(ui, |ui| {
                    toast(ui, *tone, msg);
                    spacer().show(ui);
                    if button("×").aria_label(format!("Dismiss toast {i}")).ghost().width(24.).height(24.).show(ui)
                        .clicked()
                    {
                        dismiss = Some(i);
                    }
                });
            }
        });
        if let Some(i) = dismiss {
            toasts.remove(i);
        }
    });
}
