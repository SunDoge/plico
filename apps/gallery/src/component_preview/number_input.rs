use plico_tree::prelude::*;

pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || 3.,
        |number, ui| {
            number_input("Copies", number, 1. ..=99., 1.).show(ui);
        },
    );
}
