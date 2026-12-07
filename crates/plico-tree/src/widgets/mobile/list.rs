//! Grouped mobile lists for `plico-tree` following MyGO `ui/mobile/list.go` (MIT).

use std::borrow::Cow;
use std::hash::Hash;

pub use plico::widgets::mobile::RowOptions;
use plico::{Align, Color, Justify, Position};

use super::{Look, ink, is_cupertino};
use crate::Ui;
use crate::widgets::{button_base, column, text};

/// Tappable list item with a single accessible name and optional accessory slots.
#[track_caller]
#[rustfmt::skip]
pub fn list_row(
    ui: &mut Ui<'_>,
    title: &str,
    options: RowOptions<'_>,
    leading: impl FnOnce(&mut Ui<'_>),
    trailing: impl FnOnce(&mut Ui<'_>),
) -> bool {
    let label = if options.subtitle.is_empty() {
        Cow::Borrowed(title)
    } else {
        Cow::Owned(format!("{title}, {}", options.subtitle))
    };
    let apple = is_cupertino(ui, options.look);
    let mut row = button_base(label).width_percent(100.).min_height(if apple { 44. } else { 56. }).align(Align::Center)
        .justify(Justify::Start).padding_x(16.).padding_y(10.).gap(12.).position(Position::Relative);
    if !apple {
        row = row.clip(true);
    }
    row.show_children(ui, |ui| {
        leading(ui);
        column().grow(1.).width(0.).min_width(0.).gap(2.).show(ui, |ui| {
            text(title).show(ui);
            if !options.subtitle.is_empty() {
                text(options.subtitle).font_size(14.).color(Color::Muted).show(ui);
            }
        });
        trailing(ui);
        if options.disclosure && apple {
            text("›").font_size(20.).color(Color::Muted).show(ui);
        }
        if !apple {
            ink(ui);
        }
    }).response.clicked()
}

/// Group rows by business key. Dividers occupy no layout space.
#[track_caller]
#[rustfmt::skip]
pub fn section<I, K>(
    ui: &mut Ui<'_>,
    header: &str,
    look: Look,
    rows: I,
    key: impl Fn(&I::Item) -> K,
    mut render: impl FnMut(&mut Ui<'_>, I::Item),
) where
    I: IntoIterator,
    K: Hash,
{
    let apple = is_cupertino(ui, look);
    column().width_percent(100.).gap(6.).padding_x(if apple { 16. } else { 0. }).show(ui, |ui| {
        if !header.is_empty() {
            column().padding_x(if apple { 0. } else { 16. }).show(ui, |ui| {
                text(header).font_size(13.).color(Color::Muted).show(ui);
            });
        }
        let mut body = column().width_percent(100.);
        if apple {
            body = body.background(Color::Panel).radius(10.).clip(true);
        }
        body.show(ui, |ui| {
            for (index, item) in rows.into_iter().enumerate() {
                ui.keyed(key(&item), |ui| {
                    column().width_percent(100.).position(Position::Relative).show(ui, |ui| {
                        render(ui, item);
                        if index > 0 {
                            column().absolute(0., -0.25).width_percent(100.).height(0.5)
                                .background(Color::Border).show(ui, |_| {});
                        }
                    });
                });
            }
        });
    });
}
