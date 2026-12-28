//! Grouped mobile lists for `plico-tree` following MyGO `ui/mobile/list.go` (MIT).

use crate::{BuilderExt, Component, FULL};
use std::{borrow::Cow, hash::Hash};

pub use plico::widgets::mobile::RowOptions;
use plico::{Align, Color, Justify, Position};

use super::{Look, ink, is_cupertino};
use crate::Ui;
use crate::widgets::{button_base, column, text};

/// Tappable list item with a single accessible name and optional accessory slots.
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
    let row = button_base(label).width_full().min_height(if apple { 44. } else { 56. }).align(Align::Center)
        .justify(Justify::Start).padding([10., 16.]).gap(12.).position(Position::Relative)
        .when(!apple, |row| row.clip(true));
    row.show_children(ui, |ui| {
        leading(ui);
        column().flex_width().min_width(0.).gap(2.).show(ui, |ui| {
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
    }).clicked()
}

/// Group rows by business key. Dividers occupy no layout space.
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
    column().width_full().gap(6.).padding_x(if apple { 16. } else { 0. }).show(ui, |ui| {
        if !header.is_empty() {
            column().padding_x(if apple { 0. } else { 16. }).child(text(header).font_size(13.).color(Color::Muted))
                .show(ui);
        }
        column().width_full().when(apple, |body| {
            body.background(Color::Panel).radius(10.).clip(true)
        }).show(ui, |ui| {
            for (index, item) in rows.into_iter().enumerate() {
                ui.keyed(key(&item), |ui| {
                    column().width_full().position(Position::Relative).show(ui, |ui| {
                        render(ui, item);
                        if index > 0 {
                            column().absolute(0., -0.25).size(FULL, 0.5).background(Color::Border)
                                .show_empty(ui);
                        }
                    });
                });
            }
        });
    });
}
