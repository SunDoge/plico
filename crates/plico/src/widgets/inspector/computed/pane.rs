//! Visual box model for the Inspector's Computed pane.
use super::super::markup::{Markup, Palette};
use super::{Computed, num};
use crate::{Entity, prelude::*};
impl Computed {
    pub fn show(&self, cx: &mut UiContext, id: Entity) {
        let palette = Palette::new(cx.theme().is_dark());
        column(cx)
            .key(id.raw())
            .max_height(Length::Percent(45.))
            .scroll_y(true)
            .padding(10.)
            .gap(4.)
            .children(|cx| {
                layer(
                    cx,
                    "margin",
                    0xf9cc9d,
                    self.model.margin,
                    self.auto_margin,
                    |cx| {
                        layer(
                            cx,
                            "border",
                            0xfddd9b,
                            self.model.border,
                            [false; 4],
                            |cx| {
                                layer(
                                    cx,
                                    "padding",
                                    0xc3d08b,
                                    self.model.padding,
                                    [false; 4],
                                    |cx| {
                                        column(cx)
                                            .align(Align::Center)
                                            .background(Color::Literal(0x8cb6c0))
                                            .padding_y(6.)
                                            .children(|cx| {
                                                text(
                                                    cx,
                                                    format!(
                                                        "{} × {}",
                                                        num(self.model.content_size[0]),
                                                        num(self.model.content_size[1])
                                                    ),
                                                )
                                                .font_size(11)
                                                .color(Color::Literal(0x202124));
                                            });
                                    },
                                );
                            },
                        );
                    },
                );
                column(cx)
                    .selectable(true)
                    .font_family(crate::FontFamily::Monospace)
                    .children(|cx| {
                        for (key, val) in &self.values {
                            row(cx)
                                .key(*key)
                                .gap(4.)
                                .align(Align::Center)
                                .children(|cx| {
                                    if *key == "color" {
                                        column(cx)
                                            .width(10.)
                                            .height(10.)
                                            .border(1., Color::Border)
                                            .background(self.foreground)
                                            .end();
                                    }
                                    let mut line = Markup::default();
                                    line.push(key, palette.property);
                                    line.push(": ", palette.text);
                                    line.push(val, palette.text);
                                    text(cx, &line.label).spans(&line.spans).font_size(12);
                                });
                        }
                    });
            });
    }
}

fn layer(
    cx: &mut UiContext,
    name: &str,
    bg: u32,
    sides: [f32; 4],
    auto: [bool; 4],
    inner: impl FnOnce(&mut UiContext),
) {
    let ink = Color::Literal(0x202124);
    let side = |i: usize| {
        if auto[i] {
            "auto".into()
        } else if sides[i] == 0. {
            "-".into()
        } else {
            num(sides[i])
        }
    };
    column(cx)
        .background(Color::Literal(bg))
        .border(1., Color::Literal(0x808080))
        .align(Align::Stretch)
        .shrink(0.)
        .children(|cx| {
            column(cx).absolute(4., 2.).children(|cx| {
                text(cx, name).font_size(10).color(ink);
            });
            text(cx, side(0))
                .text_align(Align::Center)
                .font_size(11)
                .color(ink);
            row(cx).align(Align::Center).children(|cx| {
                text(cx, side(3))
                    .width(30.)
                    .text_align(Align::Center)
                    .font_size(11)
                    .color(ink);
                column(cx).grow(1.).min_width(0.).children(inner);
                text(cx, side(1))
                    .width(30.)
                    .text_align(Align::Center)
                    .font_size(11)
                    .color(ink);
            });
            text(cx, side(2))
                .text_align(Align::Center)
                .font_size(11)
                .color(ink);
        });
}
