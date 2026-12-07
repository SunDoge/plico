//! Complete selection & overlay control family composed from `plico-tree` owned builders.
//!
//! Covers: `toggle_button`, `radio_group`,
//! `command_palette` and `toast_host`.

use crate::{
    style::{Align, Color},
    ui::Ui,
    widgets::{
        InputNavigation, Tone, button, button_base, column, divider, modal, radio, row, scroll,
        spacer, text, text_input, toast,
    },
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

/// Vertical stack of radio buttons; mutates `*selected` and returns `true` if changed.
#[track_caller]
#[rustfmt::skip]
pub fn radio_group(ui: &mut Ui<'_>, items: &[&str], selected: &mut usize) -> bool {
    let mut changed = false;
    ui.scope(|ui| {
        column().gap(4.).show(ui, |ui| {
            for (i, &label) in items.iter().enumerate() {
                ui.keyed(i, |ui| {
                    if radio(ui, label, *selected == i) && *selected != i {
                        *selected = i;
                        changed = true;
                    }
                });
            }
        });
    });
    changed
}

/// Modal keyboard-navigated command palette; returns the activated command index if any.
#[track_caller]
#[rustfmt::skip]
pub fn command_palette(
    ui: &mut Ui<'_>,
    open: &mut bool,
    query: &mut String,
    selected: &mut usize,
    commands: &[&str],
) -> Option<usize> {
    let mut activated = None;
    ui.scope(|ui| {
        let resp = modal("Command Palette", *open).width(460.).show(ui, |ui| {
            let needle = query.trim().to_lowercase();
            let matches: Vec<(usize, &str)> = commands.iter().copied().enumerate()
                .filter(|(_, cmd)| needle.is_empty() || cmd.to_lowercase().contains(&needle)).collect();
            if !matches.is_empty() {
                *selected = (*selected).min(matches.len() - 1);
            } else {
                *selected = 0;
            }
            column().width_full().gap(8.).show(ui, |ui| {
                let input = text_input("Command search", query).placeholder("Type a command…").autofocus(true)
                    .navigation(true).width_full().show(ui);
                if input.changed() {
                    *selected = 0;
                }
                match input.navigation() {
                    Some(InputNavigation::Next) if !matches.is_empty() => {
                        *selected = (*selected + 1).min(matches.len() - 1);
                    }
                    Some(InputNavigation::Previous) => {
                        *selected = selected.saturating_sub(1);
                    }
                    Some(InputNavigation::Cancel) => {
                        *open = false;
                    }
                    _ => {}
                }
                if input.submitted()
                    && let Some(&(idx, _)) = matches.get(*selected)
                {
                    activated = Some(idx);
                    *open = false;
                }
                divider().show(ui);
                scroll().width_full().height(220.).gap(2.).reveal_item(Some(*selected), 36.).show(ui, |ui| {
                    for (pos, &(idx, label)) in matches.iter().enumerate() {
                        let active = pos == *selected;
                        if button_base(label).key(idx).selected(active).width_full().height(34.).padding_x(10.)
                            .radius(6.).background(if active { Color::Selection } else { Color::Panel })
                            .hover_background(Color::ControlHover).align(Align::Center).show_children(ui, |ui| {
                                text(label).font_size(13.).weight(if active { 600 } else { 400 })
                                    .color(if active { Color::Accent } else { Color::Foreground }).show(ui);
                            }).clicked()
                        {
                            activated = Some(idx);
                            *open = false;
                        }
                    }
                });
            });
        });
        if resp.dismissed() {
            *open = false;
        }
    });
    activated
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
