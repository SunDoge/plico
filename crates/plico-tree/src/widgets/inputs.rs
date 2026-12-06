//! Complete composed input family built purely from `plico-tree` owned builders.
//!
//! Covers: `search_field`, `find_bar`, `number_input`, `decimal_input`,
//! `editable_text`, `token_field`, `date_input`, `time_input`, `calendar`,
//! `color_well`, and `color_picker`.

use std::ops::RangeInclusive;

use plico::Track;

use crate::{
    fmt,
    style::{Align, Color, Justify},
    ui::Ui,
    widgets::{
        InputNavigation, TextInputResponse, box_, button, button_base, column, grid, row, slider,
        spacer, text, text_input,
    },
};

/// Search input paired with an automatic clear (`×`) button when non-empty.
#[track_caller]
#[rustfmt::skip]
pub fn search_field(
    ui: &mut Ui<'_>,
    label: &str,
    query: &mut String,
    placeholder: &str,
) -> TextInputResponse {
    ui.scope(|ui| {
        row().width_full().gap(6.).align(Align::Center).show(ui, |ui| {
            let mut resp = text_input(label, query).placeholder(placeholder).width(0.).grow(1.).show(ui);
            if !query.is_empty()
                && button("×").aria_label("Clear search").ghost().width(28.).height(28.).show(ui).clicked()
            {
                query.clear();
                resp.changed = true;
            }
            resp
        }).inner
    })
}

/// Action emitted by [`find_bar`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FindAction {
    Previous,
    Next,
    Close,
}

/// Compact in-page find bar with match counter and prev/next/close controls.
#[track_caller]
#[rustfmt::skip]
pub fn find_bar(
    ui: &mut Ui<'_>,
    query: &mut String,
    current_match: usize,
    total_matches: usize,
) -> Option<FindAction> {
    let mut action = None;
    ui.scope(|ui| {
        row().width_full().padding(8.).gap(8.).radius(8.).background(Color::Panel).border(1., Color::Border)
            .align(Align::Center).show(ui, |ui| {
                let resp = text_input("Find", query).placeholder("Find in page…").navigation(true).width(0.).grow(1.)
                    .show(ui);
                if resp.submitted() {
                    action = Some(FindAction::Next);
                } else if resp.navigation() == Some(InputNavigation::Cancel) {
                    action = Some(FindAction::Close);
                }
                if total_matches == 0 {
                    text("0 / 0").font_size(12.).color(Color::Muted).show(ui);
                } else {
                    fmt!("{} / {}", current_match + 1, total_matches).font_size(12.).color(Color::Muted).show(ui);
                }
                if button("↑").aria_label("Previous match").ghost().width(28.).height(28.).disabled(total_matches == 0)
                    .show(ui).clicked()
                {
                    action = Some(FindAction::Previous);
                }
                if button("↓").aria_label("Next match").ghost().width(28.).height(28.).disabled(total_matches == 0)
                    .show(ui).clicked()
                {
                    action = Some(FindAction::Next);
                }
                if button("×").aria_label("Close find bar").ghost().width(28.).height(28.).show(ui).clicked() {
                    action = Some(FindAction::Close);
                }
            });
    });
    action
}

/// Integer numeric input with clamped `−` / `+` steppers; returns `true` when changed.
#[track_caller]
#[rustfmt::skip]
pub fn number_input(
    ui: &mut Ui<'_>,
    label: &str,
    value: &mut i64,
    range: RangeInclusive<i64>,
    step: i64,
) -> bool {
    let step = step.max(1);
    let mut changed = false;
    ui.scope(|ui| {
        row().gap(8.).align(Align::Center).show(ui, |ui| {
            text(label).font_size(13.).show(ui);
            row().padding(2.).gap(4.).radius(6.).background(Color::Panel).border(1., Color::Border).align(Align::Center)
                .show(ui, |ui| {
                    if button("−").aria_label(format!("Decrease {label}")).ghost().width(28.).height(28.)
                        .disabled(*value <= *range.start()).show(ui).clicked()
                    {
                        *value = value.saturating_sub(step).clamp(*range.start(), *range.end());
                        changed = true;
                    }
                    fmt!("{}", *value).font_size(13.).weight(600).show(ui);
                    if button("+").aria_label(format!("Increase {label}")).ghost().width(28.).height(28.)
                        .disabled(*value >= *range.end()).show(ui).clicked()
                    {
                        *value = value.saturating_add(step).clamp(*range.start(), *range.end());
                        changed = true;
                    }
                });
        });
    });
    changed
}

/// Fixed-precision decimal input with clamped steppers; returns `true` when changed.
#[track_caller]
#[rustfmt::skip]
pub fn decimal_input(
    ui: &mut Ui<'_>,
    label: &str,
    value: &mut f64,
    range: RangeInclusive<f64>,
    step: f64,
    precision: usize,
) -> bool {
    let step = step.abs().max(1e-6);
    let mut changed = false;
    ui.scope(|ui| {
        row().gap(8.).align(Align::Center).show(ui, |ui| {
            text(label).font_size(13.).show(ui);
            row().padding(2.).gap(4.).radius(6.).background(Color::Panel).border(1., Color::Border).align(Align::Center)
                .show(ui, |ui| {
                    if button("−").aria_label(format!("Decrease {label}")).ghost().width(28.).height(28.)
                        .disabled(*value <= *range.start() + 1e-9).show(ui).clicked()
                    {
                        *value = (*value - step).clamp(*range.start(), *range.end());
                        changed = true;
                    }
                    fmt!("{:.*}", precision, *value).font_size(13.).weight(600).show(ui);
                    if button("+").aria_label(format!("Increase {label}")).ghost().width(28.).height(28.)
                        .disabled(*value >= *range.end() - 1e-9).show(ui).clicked()
                    {
                        *value = (*value + step).clamp(*range.start(), *range.end());
                        changed = true;
                    }
                });
        });
    });
    changed
}

/// Click-to-edit inline text; Enter or Escape exits editing mode. Returns `true` if committed.
#[track_caller]
#[rustfmt::skip]
pub fn editable_text(ui: &mut Ui<'_>, label: &str, value: &mut String, editing: &mut bool) -> bool {
    let mut committed = false;
    ui.scope(|ui| {
        if *editing {
            let resp = text_input(label, value).autofocus(true).navigation(true).width(220.).show(ui);
            if resp.submitted() {
                *editing = false;
                committed = true;
            } else if resp.navigation() == Some(InputNavigation::Cancel) {
                *editing = false;
            }
        } else if button_base(label).padding_x(8.).padding_y(4.).radius(6.).hover_background(Color::ControlHover)
            .show_children(ui, |ui| {
                text(if value.is_empty() { label } else { value.as_str() }).font_size(14.)
                    .color(if value.is_empty() { Color::Muted } else { Color::Foreground }).show(ui);
            }).clicked()
        {
            *editing = true;
        }
    });
    committed
}

/// Multi-token tag editor: Enter appends `draft`, clicking `×` or EmptyBackspace removes tokens.
#[track_caller]
#[rustfmt::skip]
pub fn token_field(
    ui: &mut Ui<'_>,
    label: &str,
    tokens: &mut Vec<String>,
    draft: &mut String,
) -> bool {
    let mut changed = false;
    ui.scope(|ui| {
        row().width_full().padding(6.).gap(6.).radius(8.).background(Color::Panel).border(1., Color::Border)
            .align(Align::Center).wrap(true).show(ui, |ui| {
                let mut remove_idx = None;
                for (i, token) in tokens.iter().enumerate() {
                    row().key(i).padding_x(8.).padding_y(3.).gap(4.).radius(999.).corner_smoothing(0.)
                        .background(Color::Selection).align(Align::Center).show(ui, |ui| {
                            text(token.as_str()).font_size(12.).weight(600).color(Color::Accent).show(ui);
                            if button_base(format!("Remove {token}")).padding_x(3.).radius(999.)
                                .hover_background(Color::ControlHover).show_children(ui, |ui| {
                                    text("×").font_size(11.).color(Color::Accent).show(ui);
                                }).clicked()
                            {
                                remove_idx = Some(i);
                            }
                        });
                }
                if let Some(idx) = remove_idx {
                    tokens.remove(idx);
                    changed = true;
                }
                let resp = text_input(label, draft).placeholder("Add tag…").navigation(true).borderless().padding_zero()
                    .width(120.).height(26.).show(ui);
                if resp.submitted() {
                    let trimmed = draft.trim();
                    if !trimmed.is_empty() && !tokens.iter().any(|t| t == trimmed) {
                        tokens.push(trimmed.to_owned());
                        draft.clear();
                        changed = true;
                    }
                } else if resp.navigation() == Some(InputNavigation::EmptyBackspace)
                    && tokens.pop().is_some()
                {
                    changed = true;
                }
            });
    });
    changed
}

fn days_in_month(year: i32, month: u8) -> u8 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if (year % 4 == 0 && year % 100 != 0) || year % 400 == 0 {
                29
            } else {
                28
            }
        }
        _ => 30,
    }
}

/// Sakamoto's algorithm: weekday of `year-month-1` (`0 = Sunday .. 6 = Saturday`).
fn first_weekday_sunday(year: i32, month: u8) -> usize {
    const T: [i32; 12] = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
    let y = if month < 3 { year - 1 } else { year };
    let m = usize::from(month.clamp(1, 12)) - 1;
    ((y + y / 4 - y / 100 + y / 400 + T[m] + 1).rem_euclid(7)) as usize
}

/// Structured YYYY-MM-DD date input with calendar-valid clamping.
#[track_caller]
#[rustfmt::skip]
pub fn date_input(
    ui: &mut Ui<'_>,
    label: &str,
    year: &mut i32,
    month: &mut u8,
    day: &mut u8,
) -> bool {
    let mut changed = false;
    let mut y = i64::from(*year);
    let mut m = i64::from(*month);
    let max_d = days_in_month(*year, *month);
    let mut d = i64::from((*day).clamp(1, max_d));
    ui.scope(|ui| {
        row().gap(8.).align(Align::Center).wrap(true).show(ui, |ui| {
            text(label).font_size(13.).weight(500).show(ui);
            if number_input(ui, "Y", &mut y, 1900..=2100, 1) {
                *year = y as i32;
                changed = true;
            }
            if number_input(ui, "M", &mut m, 1..=12, 1) {
                *month = m as u8;
                changed = true;
            }
            let max_after = i64::from(days_in_month(*year, *month));
            d = d.clamp(1, max_after);
            if number_input(ui, "D", &mut d, 1..=max_after, 1) {
                changed = true;
            }
            *day = d as u8;
        });
    });
    changed
}

/// Structured 24-hour HH:MM time input.
#[track_caller]
#[rustfmt::skip]
pub fn time_input(ui: &mut Ui<'_>, label: &str, hour: &mut u8, minute: &mut u8) -> bool {
    let mut changed = false;
    let mut h = i64::from((*hour).min(23));
    let mut m = i64::from((*minute).min(59));
    ui.scope(|ui| {
        row().gap(8.).align(Align::Center).show(ui, |ui| {
            text(label).font_size(13.).weight(500).show(ui);
            if number_input(ui, "H", &mut h, 0..=23, 1) {
                *hour = h as u8;
                changed = true;
            }
            if number_input(ui, "Min", &mut m, 0..=59, 5) {
                *minute = m as u8;
                changed = true;
            }
        });
    });
    changed
}

/// Interactive month calendar grid with prev/next month navigation; returns `true` when day clicked.
#[track_caller]
#[rustfmt::skip]
pub fn calendar(
    ui: &mut Ui<'_>,
    year: &mut i32,
    month: &mut u8,
    selected_day: &mut Option<u8>,
) -> bool {
    calendar_with_week_start(ui, year, month, selected_day, plico::WeekStart::Sunday)
}

/// Calendar grid whose weekday headers and day positions share the requested week start.
#[track_caller]
#[rustfmt::skip]
pub fn calendar_with_week_start(
    ui: &mut Ui<'_>,
    year: &mut i32,
    month: &mut u8,
    selected_day: &mut Option<u8>,
    week_start: plico::WeekStart,
) -> bool {
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    const WEEKDAYS: [&str; 7] = ["Su", "Mo", "Tu", "We", "Th", "Fr", "Sa"];
    let mut changed = false;
    *month = (*month).clamp(1, 12);
    ui.scope(|ui| {
        column().width(260.).padding(12.).gap(8.).radius(10.).background(Color::Panel).border(1., Color::Border)
            .show(ui, |ui| {
                row().width_full().align(Align::Center).justify(Justify::SpaceBetween).show(ui, |ui| {
                    if button("‹").aria_label("Previous month").ghost().width(28.).height(28.).show(ui).clicked() {
                        if *month == 1 {
                            *month = 12;
                            *year -= 1;
                        } else {
                            *month -= 1;
                        }
                    }
                    fmt!("{} {}", MONTHS[usize::from(*month) - 1], *year).font_size(14.).weight(650).show(ui);
                    if button("›").aria_label("Next month").ghost().width(28.).height(28.).show(ui).clicked() {
                        if *month == 12 {
                            *month = 1;
                            *year += 1;
                        } else {
                            *month += 1;
                        }
                    }
                });
                grid().width_full().grid_columns([Track::Fr(1.); 7]).gap(2.).show(ui, |ui| {
                    let first = week_start as usize;
                    for i in 0..WEEKDAYS.len() {
                        let wd = WEEKDAYS[(i + first) % WEEKDAYS.len()];
                        row().key(("wd", i)).justify(Justify::Center).show(ui, |ui| {
                            text(wd).font_size(11.).weight(600).color(Color::Muted).show(ui);
                        });
                    }
                    let offset = (first_weekday_sunday(*year, *month) + 7 - first) % 7;
                    for i in 0..offset {
                        box_().key(("blank", i)).height(28.).show(ui);
                    }
                    let days = days_in_month(*year, *month);
                    for day in 1..=days {
                        let active = *selected_day == Some(day);
                        let day_label = format!("{day}");
                        if button_base(day_label.as_str()).key(("day", day)).selected(active).height(28.).radius(6.)
                            .align(Align::Center).justify(Justify::Center)
                            .background(if active { Color::Accent } else { Color::Panel })
                            .hover_background(if active { Color::AccentHover } else { Color::ControlHover })
                            .show_children(ui, |ui| {
                                text(day_label.as_str()).font_size(12.).weight(if active { 700 } else { 400 })
                                    .color(if active { Color::OnAccent } else { Color::Foreground }).show(ui);
                            }).clicked()
                        {
                            *selected_day = Some(day);
                            changed = true;
                        }
                    }
                });
            });
    });
    changed
}

/// Compact color swatch preview.
#[track_caller]
#[rustfmt::skip]
pub fn color_well(ui: &mut Ui<'_>, rgb: u32, size: f32) {
    ui.scope(|ui| {
        box_().width(size).height(size).radius(6.).background(Color::Literal(rgb & 0x00ff_ffff))
            .border(1., Color::Border).show(ui);
    });
}

/// Interactive RGB color picker with preset swatches and channel sliders; returns `true` if changed.
#[track_caller]
#[rustfmt::skip]
pub fn color_picker(ui: &mut Ui<'_>, rgb: &mut u32) -> bool {
    const PRESETS: [u32; 6] = [0x3b82f6, 0x22c55e, 0xf59e0b, 0xef4444, 0xa855f7, 0x14b8a6];
    let before = *rgb & 0x00ff_ffff;
    let mut r = f64::from((before >> 16) & 0xff);
    let mut g = f64::from((before >> 8) & 0xff);
    let mut b = f64::from(before & 0xff);
    ui.scope(|ui| {
        column().width(260.).padding(12.).gap(10.).radius(10.).background(Color::Panel).border(1., Color::Border)
            .show(ui, |ui| {
                row().width_full().gap(10.).align(Align::Center).show(ui, |ui| {
                    color_well(ui, before, 32.);
                    fmt!("#{before:06X}").font_size(14.).weight(650).show(ui);
                    spacer().show(ui);
                });
                slider("Red", &mut r, 0. ..=255.).width_full().show(ui);
                slider("Green", &mut g, 0. ..=255.).width_full().show(ui);
                slider("Blue", &mut b, 0. ..=255.).width_full().show(ui);
                let mut next =
                    ((r.round() as u32) << 16) | ((g.round() as u32) << 8) | (b.round() as u32);
                row().width_full().gap(6.).show(ui, |ui| {
                    for &preset in &PRESETS {
                        if button_base(format!("#{preset:06X}")).key(preset).width(24.).height(24.).radius(6.)
                            .background(Color::Literal(preset))
                            .border(if next == preset { 2. } else { 1. }, Color::Foreground).show_children(ui, |_| {})
                            .clicked()
                        {
                            next = preset;
                        }
                    }
                });
                *rgb = next;
            });
    });
    (*rgb & 0x00ff_ffff) != before
}
