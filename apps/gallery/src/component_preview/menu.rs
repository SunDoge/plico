use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || (false, "None"),
        |(open, selected), ui| {
            column().gap(10.).align(Align::Center).show(ui, |ui| {
                let actions = ["Duplicate", "Archive"].map(|label| MenuItem::new(label, label));
                if let Some(command) = menu("Actions", open).show(ui, &actions) {
                    *selected = command;
                }
                fmt!("Last action: {selected}").color(Color::Muted).show(ui);
            });
        },
    );
}
