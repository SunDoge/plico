//! Open a glass dropdown, popover, or select above the backdrop.
//! @family Materials

use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || (false, false, false, 0usize),
        |(menu_open, settings_open, suppress_menu, value), ui| {
            column().width_full().max_width(px(390.)).padding(14.).gap(10.).align(Align::Center).radius(14.)
                .background(Color::Literal(0xe1d6e7)).show(ui, |ui| {
                    row().gap(10.).wrap(true).show(ui, |ui| {
                        let settings_was_open = *settings_open;
                        let items = [
                            MenuItem::new("duplicate", "Duplicate"),
                            MenuItem::separator(),
                            MenuItem::new("archive", "Archive"),
                        ];
                        liquid::dropdown_menu(ui, "Actions", &mut *menu_open, &items);
                        liquid::popover(ui, "Settings", &mut *settings_open, |ui| {
                            text("Workspace settings").show(ui);
                        });
                        if settings_was_open && !*settings_open {
                            *suppress_menu = true;
                            *menu_open = false;
                            ui.request_rebuild();
                        } else if *suppress_menu && *menu_open {
                            *menu_open = false;
                            *suppress_menu = false;
                            ui.request_rebuild();
                        }
                    });
                    let options = [
                        SelectOption::new("stable", 0, "Stable"),
                        SelectOption::new("preview", 1, "Preview"),
                    ];
                    liquid::select(ui, "Channel", value, &options, 200.);
                });
        },
    );
}
