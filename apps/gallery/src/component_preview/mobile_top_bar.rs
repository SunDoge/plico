//! A screen title with leading and trailing actions and an optional large title.
//! @family Navigation

use plico_tree::prelude::*;
use plico_tree::widgets::mobile::{self, Look, TopBarOptions};

#[derive(Default)]
struct State {
    platform: usize,
    large: bool,
    editing: bool,
}

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(State::default, |state, ui| {
        column().width_percent(100.).max_width(px(440.)).gap(16.).show(ui, |ui| {
            segmented(&mut state.platform, &["Cupertino", "Material"]).aria_label("Appearance").show(ui);
            let options = TopBarOptions {
                look: if state.platform == 0 { Look::Cupertino } else { Look::Material },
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
                    if button("").icon(&plico::icons::CHEVRON_LEFT).aria_label("Back").show(ui).clicked() {
                        next_editing.set(false);
                    }
                },
                |ui| {
                    if button(if editing { "Done" } else { "Edit" }).show(ui).clicked() {
                        next_editing.set(!editing);
                    }
                },
            );
            state.editing = next_editing.get();
            switch("Large title", &mut state.large).show(ui);
        });
    });
}
