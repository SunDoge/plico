use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || false,
        |open, ui| {
            column().width(250.).show(ui, |ui| {
                collapsible("Build details", open).show(ui, |ui| {
                    text("9 checks passed.").color(Color::Muted).show(ui);
                });
            });
        },
    );
}
