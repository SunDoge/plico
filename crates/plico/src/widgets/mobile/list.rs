//! Grouped mobile lists from MyGO ui/mobile/list.go (MIT, 2b2ff53d).
use super::Look;
use crate::prelude::*;
use std::borrow::Cow;

#[derive(Clone, Copy, Default)]
pub struct RowOptions<'a> {
    pub look: Look,
    pub subtitle: &'a str,
    pub disclosure: bool,
}

/// Tappable list item with a single accessible name and optional accessory slots.
#[component]
#[rustfmt::skip]
pub fn list_row(
    cx: &mut UiContext,
    title: &str,
    options: RowOptions<'_>,
    leading: impl FnOnce(&mut UiContext),
    trailing: impl FnOnce(&mut UiContext),
) -> bool {
    let label = if options.subtitle.is_empty() {
        Cow::Borrowed(title)
    } else {
        Cow::Owned(format!("{title}, {}", options.subtitle))
    };
    let apple = options.look.resolve(cx) == Look::Cupertino;
    let row = button_base(cx, label).width_percent(100.).min_height(if apple { 44. } else { 56. }).align(Align::Center)
        .justify(Justify::Start).padding_x(16).padding_y(10).gap(12);
    let row = if apple { row.pressed_background(Color::ControlPressed) } else { row.clip(true) };
    row.children(|cx| {
        leading(cx);
        column(cx).grow(1.).flex_basis(0.).min_width(0.).gap(2) + |cx| {
            text(cx, title);
            if !options.subtitle.is_empty() {
                text(cx, options.subtitle).font_size(14).color(Color::Muted);
            }
        };
        trailing(cx);
        if options.disclosure && apple {
            text(cx, "›").font_size(20).color(Color::Muted);
        }
        if !apple {
            super::ink(cx);
        }
    }).clicked()
}

/// Group rows by business key. Dividers occupy no layout space.
#[component]
#[rustfmt::skip]
pub fn section<I, K>(
    cx: &mut UiContext,
    header: &str,
    look: Look,
    rows: I,
    key: impl Fn(&I::Item) -> K,
    mut render: impl FnMut(&mut UiContext, I::Item),
) where
    I: IntoIterator,
    K: Into<crate::Key>,
{
    let apple = look.resolve(cx) == Look::Cupertino;
    column(cx).width_percent(100.).gap(6).padding_x(if apple { 16 } else { 0 }) + |cx| {
        if !header.is_empty() {
            text(cx, header).font_size(13).color(Color::Muted).padding_x(if apple { 0 } else { 16 });
        }
        let body = column(cx).width_percent(100.);
        let body = if apple { body.background(Color::Panel).radius(10.).clip(true) } else { body };
        body.children(|cx| {
            for (index, item) in rows.into_iter().enumerate() {
                column(cx).key(key(&item)).width_percent(100.).position(Position::Relative) + |cx| {
                    render(cx, item);
                    if index > 0 {
                        column(cx).absolute(0., -0.25).width_percent(100.).height(0.5).background(Color::Border)
                            .children(|_| {});
                    }
                };
            }
        });
    };
}
