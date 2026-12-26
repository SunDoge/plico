//! Edit a workspace name, toggle notifications and save the changes in this preview.
//! @family Controls

use plico_tree::prelude::*;
use plico_ui::nova::{self, TextRole};

#[derive(Clone)]
struct Workspace {
    name: String,
    notify: bool,
}

#[component]
#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || {
            let saved = Workspace {
                name: "Design studio".into(),
                notify: true,
            };
            (saved.clone(), saved)
        },
        |(draft, saved), ui| {
            nova::card().max_width(320.).gap(12.).show(ui, |ui| {
                TextRole::Headline.text("Workspace settings").show(ui);
                nova::field(text_input("Workspace name", &mut draft.name)).width_full().show(ui);
                nova::switch("Notifications", &mut draft.notify).show(ui);
                let changed = draft.name != saved.name || draft.notify != saved.notify;
                row().gap(8.).justify(Justify::End).show(ui, |ui| {
                    nova::button("Reset").ghost().disabled(!changed).show(ui).on_click(ui, || draft.clone_from(saved));
                    nova::button("Save changes").primary().disabled(draft.name.trim().is_empty()).show(ui)
                        .on_click(ui, || saved.clone_from(draft));
                });
            });
        },
    );
}
