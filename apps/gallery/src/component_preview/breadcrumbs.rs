//! Select an ancestor in a navigation path.
//! @family Navigation

use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    const ITEMS: &[&str] = &["Projects", "Plico", "Examples"];
    ui.local(
        || 2,
        |selected, ui| {
            column().gap(12.).align(Align::Center).show(ui, |ui| {
                if let Some(parent) = breadcrumbs(ITEMS).show(ui) {
                    *selected = parent;
                    ui.request_rebuild();
                }
                fmt!("Selected: {}", ITEMS[*selected]).show(ui);
            });
        },
    );
}
