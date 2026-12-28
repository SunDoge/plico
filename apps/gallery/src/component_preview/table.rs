use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local_value("router", |selected, ui| {
        let columns = [
            TableColumn::new("Project", 2.),
            TableColumn::new("Status", 1.),
        ];
        let mut next = *selected;
        column().width_full().max_width(Length::Px(420.)).show(ui, |ui| {
            table_header(&columns).show(ui);
            for (id, name, status) in [
                ("router", "Router", "Active"),
                ("cache", "Resource cache", "Review"),
                ("editor", "Editor", "Paused"),
            ] {
                table_row(id, &columns, &[name, status]).selected(next == id).on_click(|| next = id).show(ui);
            }
        });
        ui.set_if_changed(selected, next);
    });
}
