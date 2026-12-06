//! Complete selection & overlay control family composed from `plico-tree` owned builders.
//!
//! Covers: `toggle_button`, `checkbox_group`, `radio_group`, `range_slider`,
//! `menu_button`, `split_button`, `combobox`, `command_palette`, `alert_dialog`,
//! `tooltip`, and `toast_host`.

use std::ops::RangeInclusive;

use crate::{
    fmt,
    style::{Align, Color, Elevation, Justify},
    ui::Ui,
    widgets::{
        InputNavigation, Tone, button, button_base, checkbox, column, divider, modal, radio, row,
        scroll, slider, spacer, text, text_input, toast,
    },
};

/// Stateful toggle button; flips `*active` on click and returns `true` when toggled.
#[track_caller]
#[rustfmt::skip]
pub fn toggle_button(ui: &mut Ui<'_>, label: &str, active: &mut bool) -> bool {
    let mut toggled = false;
    ui.scope(|ui| {
        if button_base(label).selected(*active).padding_x(12.).padding_y(6.).radius(6.)
            .background(if *active { Color::Accent } else { Color::Control })
            .hover_background(if *active { Color::AccentHover } else { Color::ControlHover }).border(1.,
                if *active { Color::Accent } else { Color::Border }).show_children(ui, |ui| {
                    text(label).font_size(13.).weight(if *active { 600 } else { 500 })
                        .color(if *active { Color::OnAccent } else { Color::Foreground }).show(ui);
                }).clicked()
        {
            *active = !*active;
            toggled = true;
        }
    });
    toggled
}

/// Vertical stack of checkboxes; returns `true` if any item changed.
#[track_caller]
#[rustfmt::skip]
pub fn checkbox_group(ui: &mut Ui<'_>, items: &[&str], checked: &mut [bool]) -> bool {
    let mut changed = false;
    ui.scope(|ui| {
        column().gap(6.).show(ui, |ui| {
            for (i, (&label, state)) in items.iter().zip(checked.iter_mut()).enumerate() {
                if checkbox(label, state).key(i).show(ui).changed() {
                    changed = true;
                }
            }
        });
    });
    changed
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

/// Dual-bound range slider keeping `*low <= *high`; returns `true` when either end changes.
#[track_caller]
#[rustfmt::skip]
pub fn range_slider(
    ui: &mut Ui<'_>,
    label: &str,
    low: &mut f64,
    high: &mut f64,
    range: RangeInclusive<f64>,
) -> bool {
    let before = (*low, *high);
    ui.scope(|ui| {
        column().width_full().gap(6.).show(ui, |ui| {
            row().width_full().justify(Justify::SpaceBetween).show(ui, |ui| {
                text(label).font_size(13.).weight(500).show(ui);
                fmt!("{:.0} – {:.0}", *low, *high).font_size(12.).color(Color::Muted).show(ui);
            });
            slider(format!("{label} min"), low, range.clone()).width_full().show(ui);
            if *low > *high {
                *high = *low;
            }
            slider(format!("{label} max"), high, range).width_full().show(ui);
            if *high < *low {
                *low = *high;
            }
        });
    });
    (*low - before.0).abs() > 1e-9 || (*high - before.1).abs() > 1e-9
}

/// Dropdown action menu button; returns the index of the clicked menu item if any.
#[track_caller]
#[rustfmt::skip]
pub fn menu_button(ui: &mut Ui<'_>, label: &str, items: &[&str], open: &mut bool) -> Option<usize> {
    let mut chosen = None;
    ui.scope(|ui| {
        column().gap(4.).show(ui, |ui| {
            if button_base(label).padding_x(12.).padding_y(6.).gap(6.).radius(6.).background(Color::Control)
                .hover_background(Color::ControlHover).border(1., Color::Border).align(Align::Center)
                .show_children(ui, |ui| {
                    text(label).font_size(13.).weight(500).show(ui);
                    text(if *open { "▴" } else { "▾" }).font_size(11.).color(Color::Muted).show(ui);
                }).clicked()
            {
                *open = !*open;
            }
            if *open {
                column().width(200.).padding(4.).gap(2.).radius(8.).background(Color::Panel).border(1., Color::Border)
                    .elevation(Elevation::FLOATING).show(ui, |ui| {
                        for (i, &item) in items.iter().enumerate() {
                            if button_base(item).key(i).width_full().padding_x(10.).padding_y(6.).radius(6.)
                                .hover_background(Color::ControlHover).show_children(ui, |ui| {
                                    text(item).font_size(13.).show(ui);
                                }).clicked()
                            {
                                chosen = Some(i);
                                *open = false;
                            }
                        }
                    });
            }
        });
    });
    chosen
}

/// Action emitted by [`split_button`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SplitAction {
    Primary,
    Menu(usize),
}

/// Primary action button paired with an attached dropdown menu.
#[track_caller]
#[rustfmt::skip]
pub fn split_button(
    ui: &mut Ui<'_>,
    primary_label: &str,
    items: &[&str],
    open: &mut bool,
) -> Option<SplitAction> {
    let mut action = None;
    ui.scope(|ui| {
        column().gap(4.).show(ui, |ui| {
            row().gap(1.).align(Align::Center).show(ui, |ui| {
                if button(primary_label).primary().show(ui).clicked() {
                    action = Some(SplitAction::Primary);
                    *open = false;
                }
                if button("▾").aria_label(format!("{primary_label} menu")).primary().width(30.).show(ui).clicked() {
                    *open = !*open;
                }
            });
            if *open {
                column().width(200.).padding(4.).gap(2.).radius(8.).background(Color::Panel).border(1., Color::Border)
                    .elevation(Elevation::FLOATING).show(ui, |ui| {
                        for (i, &item) in items.iter().enumerate() {
                            if button_base(item).key(i).width_full().padding_x(10.).padding_y(6.).radius(6.)
                                .hover_background(Color::ControlHover).show_children(ui, |ui| {
                                    text(item).font_size(13.).show(ui);
                                }).clicked()
                            {
                                action = Some(SplitAction::Menu(i));
                                *open = false;
                            }
                        }
                    });
            }
        });
    });
    action
}

/// Filterable combobox / autocomplete input; returns the chosen option index when selected.
#[track_caller]
#[rustfmt::skip]
pub fn combobox(
    ui: &mut Ui<'_>,
    label: &str,
    query: &mut String,
    options: &[&str],
    open: &mut bool,
) -> Option<usize> {
    let mut chosen = None;
    ui.scope(|ui| {
        column().width(240.).gap(4.).show(ui, |ui| {
            let resp = text_input(label, query).placeholder("Filter options…").navigation(true).width_full().show(ui);
            if resp.changed() || resp.focused {
                *open = true;
            }
            if resp.navigation() == Some(InputNavigation::Cancel) {
                *open = false;
            }
            if *open {
                let needle = query.trim().to_lowercase();
                let matches: Vec<(usize, &str)> = options.iter().copied().enumerate()
                    .filter(|(_, opt)| needle.is_empty() || opt.to_lowercase().contains(&needle)).collect();
                if resp.submitted()
                    && let Some(&(idx, opt)) = matches.first()
                {
                    *query = opt.to_owned();
                    *open = false;
                    chosen = Some(idx);
                } else if !matches.is_empty() {
                    column().width_full().padding(4.).gap(2.).radius(8.).background(Color::Panel)
                        .border(1., Color::Border).elevation(Elevation::FLOATING).show(ui, |ui| {
                            for (idx, opt) in matches {
                                if button_base(opt).key(idx).width_full().padding_x(10.).padding_y(6.).radius(6.)
                                    .hover_background(Color::ControlHover).show_children(ui, |ui| {
                                        text(opt).font_size(13.).show(ui);
                                    }).clicked()
                                {
                                    *query = opt.to_owned();
                                    *open = false;
                                    chosen = Some(idx);
                                }
                            }
                        });
                }
            }
        });
    });
    chosen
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
                scroll().width_full().height(220.).gap(2.).reveal_row(Some(*selected), 36.).show(ui, |ui| {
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

/// Outcome of [`alert_dialog`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AlertChoice {
    Confirm,
    Cancel,
}

/// Modal confirmation dialog with confirm/cancel actions and Escape dismissal.
#[track_caller]
#[rustfmt::skip]
pub fn alert_dialog(
    ui: &mut Ui<'_>,
    open: &mut bool,
    title: &str,
    message: &str,
    confirm_label: &str,
    cancel_label: &str,
) -> Option<AlertChoice> {
    let mut choice = None;
    ui.scope(|ui| {
        let resp = modal(title, *open).width(380.).show(ui, |ui| {
            column().width_full().gap(12.).show(ui, |ui| {
                text(title).font_size(17.).weight(700).show(ui);
                text(message).font_size(13.).color(Color::Muted).show(ui);
                row().width_full().justify(Justify::End).gap(8.).show(ui, |ui| {
                    if button(cancel_label).show(ui).clicked() {
                        choice = Some(AlertChoice::Cancel);
                        *open = false;
                    }
                    if button(confirm_label).primary().show(ui).clicked() {
                        choice = Some(AlertChoice::Confirm);
                        *open = false;
                    }
                });
            });
        });
        if resp.dismissed() {
            *open = false;
            choice.get_or_insert(AlertChoice::Cancel);
        }
    });
    choice
}

/// Hover-aware tooltip wrapper showing a floating hint label above/below its anchor.
#[track_caller]
#[rustfmt::skip]
pub fn tooltip<R>(ui: &mut Ui<'_>, tip: &str, body: impl FnOnce(&mut Ui<'_>) -> R) -> R {
    ui.scope(|ui| {
        let out = column().gap(4.).show(ui, body);
        if out.response.hovered {
            row().padding_x(8.).padding_y(4.).radius(6.).background(Color::Panel).border(1., Color::Border)
                .elevation(Elevation::FLOATING).show(ui, |ui| {
                    text(tip).font_size(11.).color(Color::Foreground).show(ui);
                });
        }
        out.inner
    })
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
