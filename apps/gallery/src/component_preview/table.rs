use plico::{prelude::*, widgets::TableColumn};

#[component]
pub(super) fn preview(cx: &mut UiContext) {
    let selected = cx.state(|| "router");
    let columns = [
        TableColumn::new("Project", 2.),
        TableColumn::new("Status", 1.),
    ];
    column(cx)
        .width_percent(100.)
        .max_width(Length::Px(420.))
        .children(|cx| {
            table_header(cx, &columns);
            for (id, name, status) in [
                ("router", "Router", "Active"),
                ("cache", "Resource cache", "Review"),
                ("editor", "Editor", "Paused"),
            ] {
                cx.keyed(id, |cx| {
                    if table_row(cx, name, selected.get() == id, &columns, &[name, status])
                        .clicked()
                    {
                        selected.set(id);
                    }
                });
            }
        });
}
