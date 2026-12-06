use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || (false, "None"),
        |(open, selected), ui| {
            column().gap(10.).align(Align::Center).show(ui, |ui| {
                let actions = ["Duplicate", "Archive"];
                if let Some(index) = action_menu("Actions", open).show(ui, &actions) {
                    *selected = actions[index];
                }
                fmt!("Last action: {selected}").color(Color::Muted).show(ui);
            });
        },
    );
}
