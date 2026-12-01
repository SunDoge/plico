//! Select a card with one click or rename its title with two.
//! @name Selectable card

use plico::prelude::*;

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    let title = cx.state(|| "Notes".to_owned());
    let subtitle = cx.state(|| "Loose note".to_owned());
    let cards = cx.state(|| 0u32);
    let singles = cx.state(|| 0u32);
    column(cx).gap(12) + |cx| {
        let mut name = title.get();
        if column(cx).clickable("Project card").padding(12).background(Color::Surface).children(|cx| {
            column(cx).gap(4) + |cx| {
                editable_text(cx, &mut name).response();
                text(cx, "3 files");
            };
        }).clicked()
        {
            cards.update(|n| *n += 1);
        }
        title.set(name);
        let mut name = subtitle.get();
        if editable_text(cx, &mut name).response().clicked() {
            singles.update(|n| *n += 1);
        }
        subtitle.set(name);
        text!(cx, "Card selections: {}", cards.get());
        text!(cx, "Standalone clicks: {}", singles.get());
    };
}
