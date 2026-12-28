//! Command icons and optional check marks share columns independently at each menu level.
//! @name Command icons

use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local_value(
        (true, true, false, false, ""),
        |(icons, marks, pinned, open, last), ui| {
            column().gap(10.).align(Align::Center).show(ui, |ui| {
                row().gap(12.).show(ui, |ui| {
                    checkbox("Icons", &mut *icons).show(ui);
                    checkbox("Marks", &mut *marks).show(ui);
                });
                let formats = [MenuItem::new("PNG", "PNG"), MenuItem::new("SVG", "SVG")];
                let mut save = MenuItem::new("Saved", "Save");
                let mut delete = MenuItem::new("Deleted", "Delete").destructive(true).disabled(*pinned);
                if *icons {
                    save = save.icon(&crate::icons::SAVE).icon_color(Color::Info);
                    delete = delete.icon(&crate::icons::TRASH);
                }
                let mut items = vec![save];
                if *marks {
                    items.push(MenuItem::new("pin", "Pinned").checked(*pinned));
                }
                items.extend([
                    MenuItem::new("Duplicated", "Duplicate"),
                    delete,
                    MenuItem::submenu("export", "Export", &formats),
                ]);
                if let Some(command) = menu("Actions", open).show(ui, &items) {
                    if command == "pin" {
                        *pinned = !*pinned;
                    } else {
                        *last = command;
                    }
                    ui.request_rebuild();
                }
                if !last.is_empty() {
                    text(*last).show(ui);
                }
            });
        },
    );
}
