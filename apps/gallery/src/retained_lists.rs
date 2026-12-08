//! Fixed-height virtual list with animated moves for retained rows.

use plico::Localizer;
use plico_tree::prelude::*;

use crate::i18n;

#[derive(Default)]
pub struct ListsPage {
    swapped: bool,
}

impl ListsPage {
    #[rustfmt::skip]
    #[plico_tree::component]
    pub fn show(&mut self, ui: &mut Ui<'_>, language: i18n::Language) {
        let l = i18n::catalog(language);
        column().gap(8.).show(ui, |ui| {
            text(l.text("virtual-lists", "Virtual lists")).font_size(22.).weight(650).show(ui);
            text(l.text(
                "a-bounded-viewport-over-a-large-data-set",
                "A bounded viewport over a large data set.",
            )).color(Color::Muted).show(ui);
        });
        panel(
            Some(&l.text("virtual-rows", "10,000 virtual rows")),
            Some(&l.text("only-the-visible-rows-are-built-scroll-to-explore",
                "Only the visible rows are built. Scroll to explore.")),
            |ui| {
                if button(l.text("swap-virtual-rows", "Swap rows 2 and 3")).show(ui).clicked() {
                    self.swapped = !self.swapped;
                }
                let record = |index| match (self.swapped, index) {
                    (true, 1) => 2,
                    (true, 2) => 1,
                    _ => index,
                };
                virtual_list_keyed(
                    ui,
                    10_000,
                    36.,
                    216.,
                    record,
                    Animation::SMOOTH,
                    |ui, index| {
                        row().height(36.).padding(8.).align(Align::Center).show(ui, |ui| {
                            text_fmt(format_args!("Record {:05}", record(index) + 1)).show(ui);
                        });
                    },
                );
            },
        ).show(ui);
    }
}
