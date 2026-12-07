use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || "router",
        |selected, ui| {
            let columns = [
                TableColumn::new("Project", 2.),
                TableColumn::new("Status", 1.),
            ];
            let mut next = *selected;
            column().width_full().max_width(Length::Px(420.)).show(ui, |ui| {
                table_header(ui, &columns);
                for (id, name, status) in [
                    ("router", "Router", "Active"),
                    ("cache", "Resource cache", "Review"),
                    ("editor", "Editor", "Paused"),
                ] {
                    if table_row(ui, id, next == id, &columns, &[name, status]) {
                        next = id;
                    }
                }
            });
            if next != *selected {
                *selected = next;
                ui.request_rebuild();
            }
        },
    );
}
