//! Standard high-level widget kit composed purely from `plico-tree` owned builders.
//!
//! Every control here uses only the core primitives (`column`, `row`, `grid`, `box_`,
//! `text`, `button`, `button_base`, `modal`, `divider`, etc.) — zero extra `Widget`
//! kinds and minimal monomorphization.

use crate::{
    style::{Align, Color, Elevation, Justify},
    ui::Ui,
    widgets::{box_, button, button_base, column, divider, grid, modal, row, spacer, text},
};
use plico::Track;

/// Semantic tone for alerts, badges, and toasts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tone {
    #[default]
    Neutral,
    Info,
    Success,
    Warning,
    Danger,
}

impl Tone {
    fn accent(self) -> Color {
        match self {
            Self::Neutral => Color::Muted,
            Self::Info => Color::Accent,
            Self::Success => Color::Literal(0x22c55e),
            Self::Warning => Color::Literal(0xf59e0b),
            Self::Danger => Color::Literal(0xef4444),
        }
    }
}

/// Bordered card panel with optional title and description.
#[track_caller]
#[rustfmt::skip]
pub fn panel<R>(
    ui: &mut Ui<'_>,
    title: Option<&str>,
    description: Option<&str>,
    body: impl FnOnce(&mut Ui<'_>) -> R,
) -> R {
    ui.scope(|ui| {
        column().width_full().padding(16.).gap(12.).radius(10.).background(Color::Panel).border(1., Color::Border)
            .show(ui, |ui| {
                if let Some(title) = title {
                    text(title).font_size(16.).weight(650).show(ui);
                }
                if let Some(desc) = description {
                    text(desc).font_size(13.).color(Color::Muted).show(ui);
                }
                body(ui)
            }).inner
    })
}

/// Compact metric card.
#[track_caller]
#[rustfmt::skip]
pub fn stat(ui: &mut Ui<'_>, label: &str, value: &str, note: Option<&str>) {
    ui.scope(|ui| {
        column().padding(16.).gap(6.).radius(10.).background(Color::Panel).border(1., Color::Border).show(ui, |ui| {
            text(label).font_size(11.).weight(650).color(Color::Muted).show(ui);
            text(value).font_size(26.).weight(750).show(ui);
            if let Some(note) = note {
                text(note).font_size(12.).color(Color::Muted).show(ui);
            }
        });
    });
}

/// Toned status alert banner.
#[track_caller]
#[rustfmt::skip]
pub fn alert(ui: &mut Ui<'_>, tone: Tone, title: &str, message: &str) {
    let accent = tone.accent();
    ui.scope(|ui| {
        row().width_full().padding(12.).gap(10.).radius(8.).background(Color::Panel).border(1., accent)
            .align(Align::Start).show(ui, |ui| {
                box_().width(4.).height(32.).radius(2.).background(accent).show(ui);
                column().width(0.).grow(1.).gap(4.).show(ui, |ui| {
                    text(title).font_size(13.).weight(650).color(accent).show(ui);
                    text(message).font_size(13.).color(Color::Foreground).show(ui);
                });
            });
    });
}

/// Compact non-interactive tag pill.
#[track_caller]
#[rustfmt::skip]
pub fn tag(ui: &mut Ui<'_>, label: &str) {
    ui.scope(|ui| {
        row().padding_x(8.).padding_y(3.).radius(6.).background(Color::Control).border(1., Color::Border)
            .show(ui, |ui| {
                text(label).font_size(12.).weight(500).show(ui);
            });
    });
}

/// Selectable pill chip; returns `true` when clicked.
#[track_caller]
#[rustfmt::skip]
pub fn chip(ui: &mut Ui<'_>, label: &str, selected: bool) -> bool {
    ui.scope(|ui| {
        button_base(label).selected(selected).padding_x(12.).padding_y(5.).radius(999.).corner_smoothing(0.)
            .background(if selected { Color::Selection } else { Color::Control }).hover_background(Color::ControlHover)
            .border(1., if selected { Color::Accent } else { Color::Border }).show_children(ui, |ui| {
                text(label).font_size(12.).weight(if selected { 600 } else { 500 })
                    .color(if selected { Color::Accent } else { Color::Foreground }).show(ui);
            }).clicked()
    })
}

/// Circular initials avatar (`corner_smoothing = 0` for exact circle).
#[track_caller]
#[rustfmt::skip]
pub fn avatar(ui: &mut Ui<'_>, initials: &str, size: f32) {
    ui.scope(|ui| {
        column().width(size).height(size).radius(size / 2.).corner_smoothing(0.).background(Color::Selection)
            .border(1., Color::Accent).align(Align::Center).justify(Justify::Center).show(ui, |ui| {
                text(initials).font_size((size * 0.4).max(10.)).weight(700).color(Color::Accent).show(ui);
            });
    });
}

/// Radio option button; returns `true` when clicked.
#[track_caller]
#[rustfmt::skip]
pub fn radio(ui: &mut Ui<'_>, label: &str, selected: bool) -> bool {
    ui.scope(|ui| {
        button_base(label).selected(selected).gap(8.).padding_y(4.).padding_x(6.).radius(6.)
            .hover_background(Color::ControlHover).align(Align::Center).show_children(ui, |ui| {
                column().width(16.).height(16.).radius(8.).corner_smoothing(0.).border(1.5,
                    if selected { Color::Accent } else { Color::Border }).align(Align::Center).justify(Justify::Center).show(ui, |ui| {
                        if selected {
                            box_().width(8.).height(8.).radius(4.).corner_smoothing(0.).background(Color::Accent)
                                .show(ui);
                        }
                    });
                text(label).font_size(13.).show(ui);
            }).clicked()
    })
}

/// Horizontal tab bar; mutates `*selected` and returns whether it changed.
#[track_caller]
#[rustfmt::skip]
pub fn tabs(ui: &mut Ui<'_>, selected: &mut usize, labels: &[&str]) -> bool {
    let mut changed = false;
    ui.scope(|ui| {
        column().width_full().gap(0.).show(ui, |ui| {
            row().width_full().gap(4.).show(ui, |ui| {
                for (i, &label) in labels.iter().enumerate() {
                    let active = *selected == i;
                    if button_base(label).key(i).selected(active).padding_x(12.).padding_y(8.).radius(6.)
                        .hover_background(Color::ControlHover).show_children(ui, |ui| {
                            column().gap(4.).align(Align::Center).show(ui, |ui| {
                                text(label).font_size(13.).weight(if active { 650 } else { 500 })
                                    .color(if active { Color::Accent } else { Color::Muted }).show(ui);
                                box_().width_full().height(2.).radius(1.)
                                    .background(if active { Color::Accent } else { Color::Surface }).show(ui);
                            });
                        }).clicked()
                        && *selected != i
                    {
                        *selected = i;
                        changed = true;
                    }
                }
            });
            divider().show(ui);
        });
    });
    changed
}

/// Clickable breadcrumb trail; returns the clicked segment index if any.
#[track_caller]
#[rustfmt::skip]
pub fn breadcrumbs(ui: &mut Ui<'_>, items: &[&str]) -> Option<usize> {
    let mut clicked = None;
    ui.scope(|ui| {
        row().gap(6.).align(Align::Center).wrap(true).show(ui, |ui| {
            let last = items.len().saturating_sub(1);
            for (i, &item) in items.iter().enumerate() {
                if i > 0 {
                    text("/").key(("sep", i)).font_size(12.).color(Color::Muted).show(ui);
                }
                if i == last {
                    text(item).key(i).font_size(13.).weight(600).show(ui);
                } else if button_base(item).key(i).padding_x(4.).padding_y(2.).radius(4.)
                    .hover_background(Color::ControlHover).show_children(ui, |ui| {
                        text(item).font_size(13.).color(Color::Muted).show(ui);
                    }).clicked()
                {
                    clicked = Some(i);
                }
            }
        });
    });
    clicked
}

/// Centered empty-state placeholder.
#[track_caller]
#[rustfmt::skip]
pub fn empty_state(ui: &mut Ui<'_>, title: &str, description: &str) {
    ui.scope(|ui| {
        column().width_full().padding(32.).gap(8.).radius(10.).background(Color::Panel).border(1., Color::Border)
            .align(Align::Center).justify(Justify::Center).show(ui, |ui| {
                text(title).font_size(16.).weight(650).show(ui);
                text(description).font_size(13.).color(Color::Muted).show(ui);
            });
    });
}

/// Horizontal toolbar strip.
#[track_caller]
#[rustfmt::skip]
pub fn toolbar<R>(ui: &mut Ui<'_>, body: impl FnOnce(&mut Ui<'_>) -> R) -> R {
    ui.scope(|ui| {
        row().width_full().padding_x(8.).padding_y(6.).gap(8.).radius(8.).background(Color::Panel)
            .border(1., Color::Border).align(Align::Center).wrap(true).show(ui, body).inner
    })
}

/// Vertical sidebar container.
#[track_caller]
#[rustfmt::skip]
pub fn sidebar<R>(ui: &mut Ui<'_>, width: f32, body: impl FnOnce(&mut Ui<'_>) -> R) -> R {
    ui.scope(|ui| {
        column().width(width).height_full().shrink(0.).padding(12.).gap(8.).background(Color::Panel)
            .border(1., Color::Border).show(ui, body).inner
    })
}

/// Bordered accordion container for [`crate::widgets::collapsible`] sections.
#[track_caller]
#[rustfmt::skip]
pub fn accordion<R>(ui: &mut Ui<'_>, body: impl FnOnce(&mut Ui<'_>) -> R) -> R {
    ui.scope(|ui| {
        column().width_full().padding(10.).gap(6.).radius(10.).background(Color::Panel).border(1., Color::Border)
            .show(ui, body).inner
    })
}

/// Hierarchical tree item row with optional disclosure toggle and nested children.
#[track_caller]
#[rustfmt::skip]
pub fn tree_item(
    ui: &mut Ui<'_>,
    label: &str,
    selected: bool,
    open: Option<&mut bool>,
    depth: usize,
    children: impl FnOnce(&mut Ui<'_>),
) -> bool {
    ui.scope(|ui| {
        let mut clicked = false;
        let indent = depth as f32 * 16.;
        let (has_children, is_open) = match &open {
            Some(flag) => (true, **flag),
            None => (false, false),
        };
        column().width_full().gap(2.).show(ui, |ui| {
            let prefix = if has_children {
                if is_open { "▾ " } else { "▸ " }
            } else {
                "  "
            };
            if button_base(label).selected(selected).width_full().padding_left(8. + indent).padding_right(8.)
                .padding_y(5.).radius(6.).background(if selected { Color::Selection } else { Color::Panel })
                .hover_background(Color::ControlHover).align(Align::Center).show_children(ui, |ui| {
                    text(prefix).font_size(12.).color(Color::Muted).show(ui);
                    text(label).font_size(13.).weight(if selected { 600 } else { 400 })
                        .color(if selected { Color::Accent } else { Color::Foreground }).show(ui);
                }).clicked()
            {
                clicked = true;
                if let Some(flag) = open {
                    *flag = !*flag;
                }
            }
            if has_children && is_open {
                children(ui);
            }
        });
        clicked
    })
}

/// Column descriptor for [`table_header`] and [`table_row`].
#[derive(Clone, Copy, Debug)]
pub struct TableColumn<'a> {
    pub label: &'a str,
    pub weight: f32,
}

impl<'a> TableColumn<'a> {
    pub const fn new(label: &'a str, weight: f32) -> Self {
        Self { label, weight }
    }
}

/// Aligned table header row.
#[track_caller]
#[rustfmt::skip]
pub fn table_header(ui: &mut Ui<'_>, columns: &[TableColumn<'_>]) {
    ui.scope(|ui| {
        let tracks = columns.iter().map(|c| Track::Fr(c.weight));
        grid().width_full().grid_columns(tracks).gap(12.).padding_x(12.).padding_y(8.).background(Color::Control)
            .show(ui, |ui| {
                for (i, col) in columns.iter().enumerate() {
                    text(col.label).key(i).font_size(12.).weight(650).color(Color::Muted).show(ui);
                }
            });
    });
}

/// Aligned table body row; returns `true` when clicked.
#[track_caller]
#[rustfmt::skip]
pub fn table_row(
    ui: &mut Ui<'_>,
    key: impl std::hash::Hash,
    selected: bool,
    columns: &[TableColumn<'_>],
    cells: &[&str],
) -> bool {
    ui.keyed(key, |ui| {
        let tracks = columns.iter().map(|c| Track::Fr(c.weight));
        let label = cells.first().copied().unwrap_or("");
        button_base(label).selected(selected).width_full().padding(0.)
            .background(if selected { Color::Selection } else { Color::Panel }).hover_background(Color::ControlHover)
            .show_children(ui, |ui| {
                grid().width_full().grid_columns(tracks).gap(12.).padding_x(12.).padding_y(8.).show(ui, |ui| {
                    for (i, &cell) in cells.iter().enumerate() {
                        text(cell).key(i).font_size(13.).show(ui);
                    }
                });
            }).clicked()
    })
}

/// Dropdown select control; mutates `*selected` and `*open` and returns whether selection changed.
#[track_caller]
#[rustfmt::skip]
pub fn select(
    ui: &mut Ui<'_>,
    label: &str,
    selected: &mut usize,
    options: &[&str],
    open: &mut bool,
) -> bool {
    let mut changed = false;
    ui.scope(|ui| {
        let current = options.get(*selected).copied().unwrap_or(label);
        column().gap(4.).show(ui, |ui| {
            if button_base(label).width(220.).height(34.).padding_x(10.).radius(6.).background(Color::Control)
                .hover_background(Color::ControlHover).border(1., Color::Border).align(Align::Center)
                .justify(Justify::SpaceBetween).show_children(ui, |ui| {
                    text(current).font_size(13.).show(ui);
                    spacer().show(ui);
                    text(if *open { "▴" } else { "▾" }).font_size(12.).color(Color::Muted).show(ui);
                }).clicked()
            {
                *open = !*open;
            }
            if *open {
                column().width(220.).padding(4.).gap(2.).radius(8.).background(Color::Panel).border(1., Color::Border)
                    .elevation(Elevation::FLOATING).show(ui, |ui| {
                        for (i, &opt) in options.iter().enumerate() {
                            let active = *selected == i;
                            if button_base(opt).key(i).selected(active).width_full().padding_x(10.).padding_y(6.)
                                .radius(6.).background(if active { Color::Selection } else { Color::Panel })
                                .hover_background(Color::ControlHover).show_children(ui, |ui| {
                                    text(opt).font_size(13.).weight(if active { 600 } else { 400 })
                                        .color(if active { Color::Accent } else { Color::Foreground }).show(ui);
                                }).clicked()
                            {
                                if *selected != i {
                                    *selected = i;
                                    changed = true;
                                }
                                *open = false;
                            }
                        }
                    });
            }
        });
    });
    changed
}

/// Trigger button paired with a portal overlay dialog/popover.
#[track_caller]
#[rustfmt::skip]
pub fn popover<R>(
    ui: &mut Ui<'_>,
    trigger_label: &str,
    open: &mut bool,
    width: f32,
    body: impl FnOnce(&mut Ui<'_>) -> R,
) -> Option<R> {
    ui.scope(|ui| {
        if button(trigger_label).show(ui).clicked() {
            *open = !*open;
        }
        let resp = modal(trigger_label, *open).width(width).show(ui, body);
        if resp.dismissed() {
            *open = false;
        }
        resp.inner
    })
}

/// Floating toast notification pill.
#[track_caller]
#[rustfmt::skip]
pub fn toast(ui: &mut Ui<'_>, tone: Tone, message: &str) {
    let accent = tone.accent();
    ui.scope(|ui| {
        row().padding_x(14.).padding_y(10.).gap(8.).radius(10.).background(Color::Panel).border(1., accent)
            .elevation(Elevation::FLOATING).align(Align::Center).show(ui, |ui| {
                box_().width(8.).height(8.).radius(4.).corner_smoothing(0.).background(accent).show(ui);
                text(message).font_size(13.).weight(500).show(ui);
            });
    });
}

/// Two-pane proportional horizontal split.
#[track_caller]
#[rustfmt::skip]
pub fn split_pane(
    ui: &mut Ui<'_>,
    ratio: f32,
    left: impl FnOnce(&mut Ui<'_>),
    right: impl FnOnce(&mut Ui<'_>),
) {
    let clamped = ratio.clamp(0.1, 0.9);
    ui.scope(|ui| {
        row().size_full().gap(12.).align(Align::Stretch).show(ui, |ui| {
            column().width(0.).grow(clamped).height_full().show(ui, left);
            box_().width(1.).height_full().background(Color::Border).show(ui);
            column().width(0.).grow(1. - clamped).height_full().show(ui, right);
        });
    });
}

/// Rounded placeholder block for loading states.
#[track_caller]
#[rustfmt::skip]
pub fn skeleton(ui: &mut Ui<'_>, width: f32, height: f32) {
    ui.scope(|ui| {
        box_().width(width).height(height).radius(6.).background(Color::Control).show(ui);
    });
}

/// Compact numeric stepper (`−` / value / `+`); returns `true` when changed.
#[track_caller]
#[rustfmt::skip]
pub fn stepper(ui: &mut Ui<'_>, label: &str, value: &mut i32, min: i32, max: i32) -> bool {
    let mut changed = false;
    ui.scope(|ui| {
        row().gap(8.).align(Align::Center).show(ui, |ui| {
            text(label).font_size(13.).show(ui);
            if button("−").width(30.).height(30.).disabled(*value <= min).show(ui).clicked() {
                *value = (*value - 1).max(min);
                changed = true;
            }
            crate::fmt!("{}", *value).font_size(13.).weight(600).show(ui);
            if button("+").width(30.).height(30.).disabled(*value >= max).show(ui).clicked() {
                *value = (*value + 1).min(max);
                changed = true;
            }
        });
    });
    changed
}
