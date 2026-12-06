//! Indicator, navigation, and structured data widgets composed from `plico-tree` owned builders.
//!
//! Covers: `virtual_list`, `meter`, `progress_ring`, `spinner`, `rating`,
//! `pagination`, `ruby_text`, `link`, `fieldset`, `property_field`,
//! `settings_section`, `settings_row`, `grid_view`, and `outline_row`.

use std::f32::consts::PI;
use std::hash::Hash;

use plico::Track;

use crate::{
    fmt,
    style::{Align, Color, Justify},
    ui::Ui,
    widgets::{
        TableColumn, box_, button, button_base, column, divider, grid, row, scroll, spacer,
        svg_source, text,
    },
};

/// Windowed virtual scrolling list: only declares visible rows (+ overscan) inside `scroll()`.
/// Handles 100,000+ rows in microseconds with constant node count.
#[track_caller]
#[rustfmt::skip]
pub fn virtual_list(
    ui: &mut Ui<'_>,
    count: usize,
    row_height: f32,
    viewport_height: f32,
    reveal: Option<usize>,
    mut render_row: impl FnMut(&mut Ui<'_>, usize),
) {
    let row_h = row_height.max(1.);
    let vh = viewport_height.max(row_h);
    let overscan: usize = 3;
    ui.local(
        || 0.0_f32,
        |scroll_offset, ui| {
            let effective_offset = match reveal {
                Some(idx) if idx < count => {
                    let top = idx as f32 * row_h;
                    let bottom = top + row_h;
                    if top < *scroll_offset {
                        top
                    } else if bottom > *scroll_offset + vh { (bottom - vh).max(0.) } else { *scroll_offset }
                }
                _ => *scroll_offset,
            };
            *scroll_offset = effective_offset;
            let first = ((effective_offset / row_h).floor() as usize).saturating_sub(overscan);
            let visible = (vh / row_h).ceil() as usize + overscan * 2;
            let end = (first + visible).min(count);
            let top_pad = first as f32 * row_h;
            let bottom_pad = count.saturating_sub(end) as f32 * row_h;
            scroll().width_full().height(vh).reveal_item(reveal, row_h).show(ui, |ui| {
                if top_pad > 0. {
                    box_().width_full().height(top_pad).shrink(0.).show(ui);
                }
                for i in first..end {
                    ui.keyed(i, |ui| render_row(ui, i));
                }
                if bottom_pad > 0. {
                    box_().width_full().height(bottom_pad).shrink(0.).show(ui);
                }
            });
        },
    );
}

/// Threshold-colored horizontal meter (`0.0..=1.0`).
#[track_caller]
#[rustfmt::skip]
pub fn meter(ui: &mut Ui<'_>, label: &str, value: f32, low: f32, high: f32) {
    let v = value.clamp(0., 1.);
    let fill = if v >= high {
        Color::Literal(0xef4444)
    } else if v >= low { Color::Literal(0xf59e0b) } else { Color::Literal(0x22c55e) };
    ui.scope(|ui| {
        column().width_full().gap(4.).show(ui, |ui| {
            row().width_full().justify(Justify::SpaceBetween).show(ui, |ui| {
                text(label).font_size(12.).weight(500).show(ui);
                fmt!("{:.0}%", v * 100.).font_size(12.).color(Color::Muted).show(ui);
            });
            box_().width_full().height(8.).radius(4.).background(Color::Control).clip(true).with(ui, |ui| {
                box_().width_percent(v * 100.).height_full().radius(4.).background(fill).show(ui);
            });
        });
    });
}

/// Circular vector progress ring (`0.0..=1.0`).
#[track_caller]
#[rustfmt::skip]
pub fn progress_ring(ui: &mut Ui<'_>, value: f32, size: f32) {
    let v = value.clamp(0., 1.);
    let r = 18.0_f32;
    let c = 2. * PI * r;
    let dash = c * v;
    let gap = (c - dash).max(0.01);
    let accent = ui.theme().resolve(Color::Accent);
    let track = ui.theme().resolve(Color::Border);
    let markup = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 44 44">
            <circle cx="22" cy="22" r="{r}" fill="none" stroke="#{track:06x}" stroke-width="4"/>
            <circle cx="22" cy="22" r="{r}" fill="none" stroke="#{accent:06x}" stroke-width="4"
                stroke-linecap="round" stroke-dasharray="{dash:.2} {gap:.2}"
                transform="rotate(-90 22 22)"/>
        </svg>"##
    );
    ui.scope(|ui| {
        svg_source(markup).size(size, size).show(ui);
    });
}

/// Animated vector loading spinner driven by `ui.now()`.
#[track_caller]
#[rustfmt::skip]
pub fn spinner(ui: &mut Ui<'_>, size: f32) {
    let angle = if ui.display_preferences().reduce_motion {
        0.
    } else {
        ui.request_animation_frame();
        (ui.now().as_secs_f32() * 360.) % 360.
    };
    let accent = ui.theme().resolve(Color::Accent);
    let track = ui.theme().resolve(Color::Border);
    let markup = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 44 44">
            <circle cx="22" cy="22" r="18" fill="none" stroke="#{track:06x}" stroke-width="4"/>
            <circle cx="22" cy="22" r="18" fill="none" stroke="#{accent:06x}" stroke-width="4"
                stroke-linecap="round" stroke-dasharray="32 90"
                transform="rotate({angle:.1} 22 22)"/>
        </svg>"##
    );
    ui.scope(|ui| {
        svg_source(markup).size(size, size).show(ui);
    });
}

/// Interactive star rating (`1..=max`); mutates `*value` and returns `true` when changed.
#[track_caller]
#[rustfmt::skip]
pub fn rating(ui: &mut Ui<'_>, label: &str, value: &mut usize, max: usize) -> bool {
    let mut changed = false;
    ui.scope(|ui| {
        row().gap(4.).align(Align::Center).show(ui, |ui| {
            if !label.is_empty() {
                text(label).font_size(13.).show(ui);
            }
            for star in 1..=max.max(1) {
                let filled = star <= *value;
                if button_base(format!("{label} {star} star")).key(star).width(26.).height(26.).radius(6.)
                    .align(Align::Center).justify(Justify::Center).hover_background(Color::ControlHover)
                    .show_children(ui, |ui| {
                        text(if filled { "★" } else { "☆" }).font_size(16.)
                            .color(if filled { Color::Literal(0xf59e0b) } else { Color::Muted }).show(ui);
                    }).clicked()
                    && *value != star
                {
                    *value = star;
                    changed = true;
                }
            }
        });
    });
    changed
}

/// Page navigation strip (`1..=total_pages`); mutates `*page` and returns `true` when changed.
#[track_caller]
#[rustfmt::skip]
pub fn pagination(ui: &mut Ui<'_>, page: &mut usize, total_pages: usize) -> bool {
    let total = total_pages.max(1);
    *page = (*page).clamp(1, total);
    let before = *page;
    ui.scope(|ui| {
        row().gap(4.).align(Align::Center).show(ui, |ui| {
            if button("Prev").disabled(*page <= 1).show(ui).clicked() {
                *page = page.saturating_sub(1).max(1);
            }
            for p in 1..=total.min(7) {
                let active = *page == p;
                let label = format!("{p}");
                if button_base(label.as_str()).key(p).selected(active).width(30.).height(30.).radius(6.)
                    .align(Align::Center).justify(Justify::Center)
                    .background(if active { Color::Accent } else { Color::Control })
                    .hover_background(if active { Color::AccentHover } else { Color::ControlHover })
                    .show_children(ui, |ui| {
                        text(label.as_str()).font_size(12.).weight(if active { 700 } else { 500 })
                            .color(if active { Color::OnAccent } else { Color::Foreground }).show(ui);
                    }).clicked()
                {
                    *page = p;
                }
            }
            if button("Next").disabled(*page >= total).show(ui).clicked() {
                *page = (*page + 1).min(total);
            }
        });
    });
    *page != before
}

/// Base text with a smaller phonetic ruby annotation centered above it.
#[track_caller]
#[rustfmt::skip]
pub fn ruby_text(ui: &mut Ui<'_>, base: &str, annotation: &str) {
    ui.scope(|ui| {
        column().align(Align::Center).gap(1.).show(ui, |ui| {
            text(annotation).font_size(10.).color(Color::Muted).show(ui);
            text(base).font_size(15.).weight(500).show(ui);
        });
    });
}

/// Clickable accented link; returns `true` when clicked.
#[track_caller]
#[rustfmt::skip]
pub fn link(ui: &mut Ui<'_>, label: &str) -> bool {
    ui.scope(|ui| {
        button_base(label).padding_x(4.).padding_y(2.).radius(4.).hover_background(Color::ControlHover)
            .show_children(ui, |ui| {
                text(label).font_size(13.).weight(500).color(Color::Accent).show(ui);
            }).clicked()
    })
}

/// Titled form fieldset container.
#[track_caller]
#[rustfmt::skip]
pub fn fieldset<R>(ui: &mut Ui<'_>, legend: &str, body: impl FnOnce(&mut Ui<'_>) -> R) -> R {
    ui.scope(|ui| {
        column().width_full().padding(14.).gap(10.).radius(8.).background(Color::Panel).border(1., Color::Border)
            .show(ui, |ui| {
                text(legend).font_size(12.).weight(700).color(Color::Muted).show(ui);
                divider().show(ui);
                body(ui)
            }).inner
    })
}

/// Compact key/value inspector property row.
#[track_caller]
#[rustfmt::skip]
pub fn property_field(ui: &mut Ui<'_>, label: &str, value: &str) {
    ui.scope(|ui| {
        row().width_full().justify(Justify::SpaceBetween).gap(12.).align(Align::Center).show(ui, |ui| {
            text(label).font_size(12.).color(Color::Muted).show(ui);
            text(value).font_size(12.).weight(600).show(ui);
        });
    });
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
