//! Edit a workspace name, toggle notifications and save the changes in this preview.
//! @family Controls

use plico_shadcn::{self as shadcn, TextRole};
use plico_tree::prelude::*;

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
            shadcn::card().max_width(320.).gap(12.).show(ui, |ui| {
                TextRole::Headline.text("Workspace settings").show(ui);
                shadcn::field(text_input("Workspace name", &mut draft.name)).width_full().show(ui);
                shadcn::switch("Notifications", &mut draft.notify).show(ui);
                let changed = draft.name != saved.name || draft.notify != saved.notify;
                row().gap(8.).justify(Justify::End).show(ui, |ui| {
                    shadcn::button("Reset").ghost().disabled(!changed).on_click(|| draft.clone_from(saved)).show(ui);
                    shadcn::button("Save changes").primary().disabled(draft.name.trim().is_empty())
                        .on_click(|| saved.clone_from(draft)).show(ui);
                });
            });
        },
    );
}
