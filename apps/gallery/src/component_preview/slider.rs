use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || 40.,
        |value, ui| {
            column().width(220.).gap(10.).show(ui, |ui| {
                fmt!("Volume: {:.0}%", *value).show(ui);
                slider("Volume", value, 0. ..=100.).width(220.).show(ui);
            });
        },
    );
}
