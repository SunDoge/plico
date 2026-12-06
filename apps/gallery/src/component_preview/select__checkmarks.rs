//! MyGO gallery's select with a check beside the committed value (2b2ff53d, MIT).
//! @name Checkmarks

use plico_tree::prelude::*;

pub(super) fn preview(ui: &mut Ui<'_>) {
    let options =
        ["Apple", "Banana", "Cherry", "Durian"].map(|name| SelectOption::new(name, name, name));
    ui.local(
        || "Apple",
        |selected, ui| {
            select("Fruit", selected, &options)
                .checkmarks(true)
                .show(ui);
        },
    );
}
