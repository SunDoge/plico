use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(String::new, |query, ui| {
        search_field("Search projects", query).placeholder("Search projects…").width(220.).show(ui);
    });
}
