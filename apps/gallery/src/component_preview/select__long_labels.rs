//! Open a menu with a long option inside a fixed-width trigger.
//! @name Long labels

use plico_tree::prelude::*;

pub(super) fn preview(ui: &mut Ui<'_>) {
    let options = [
        SelectOption::new("stable", 0, "Stable"),
        SelectOption::new(
            "candidate",
            1,
            "Release candidate with extended compatibility",
        ),
        SelectOption::new("nightly", 2, "Nightly"),
    ];
    ui.local(
        || 0,
        |selected, ui| {
            select("Release channel", selected, &options)
                .width(208.)
                .show(ui);
        },
    );
}
