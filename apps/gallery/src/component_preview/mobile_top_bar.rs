//! A screen title with leading and trailing actions and an optional large title.
//! @family Navigation

use super::support::controls::mobile_appearance;
use plico_tree::prelude::*;
use plico_tree::widgets::mobile::{self, Look, TopBarOptions};

#[derive(Default)]
struct State {
    large: bool,
    editing: bool,
}

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(State::default, |state, ui| {
        column().width_full().max_width(px(440.)).gap(16.).show(ui, |ui| {
            let look = mobile_appearance(ui, Look::Cupertino);
            let options = TopBarOptions {
                look,
                large: state.large,
                background: Some(Color::Panel),
            };
            let editing = state.editing;
            let next_editing = std::cell::Cell::new(editing);
            mobile::top_bar(
                ui,
                if editing { "Edit folders" } else { "Folders" },
                options,
                |ui| {
                    button("").icon(&plico::icons::CHEVRON_LEFT).aria_label("Back")
                        .on_click(|| next_editing.set(false)).show(ui);
                },
                |ui| {
                    button(if editing { "Done" } else { "Edit" }).on_click(|| next_editing.set(!editing)).show(ui);
                },
            );
            state.editing = next_editing.get();
            switch("Large title", &mut state.large).show(ui);
        });
    });
}
