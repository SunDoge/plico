//! Select a card with one click or rename its title with two.
//! @name Selectable card

use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || ("Notes".to_owned(), "Loose note".to_owned(), 0u32, 0u32),
        |(title, subtitle, cards, singles), ui| {
            column().gap(12.).show(ui, |ui| {
                let card = button_base("Project card").padding(12.).background(Color::Surface).show_children(ui, |ui| {
                    column().gap(4.).show(ui, |ui| {
                        let title_clicked = editable_text(title).show(ui).clicked;
                        text("3 files").show(ui);
                        title_clicked
                    }).inner
                });
                if card.clicked() || card.inner {
                    *cards += 1;
                }
                if editable_text(subtitle).show(ui).clicked {
                    *singles += 1;
                }
                text_fmt(format_args!("Card selections: {}", *cards)).show(ui);
                text_fmt(format_args!("Standalone clicks: {}", *singles)).show(ui);
            });
        },
    );
}
