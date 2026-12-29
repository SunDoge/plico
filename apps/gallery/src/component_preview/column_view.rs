//! Browse a hierarchy and drag the column dividers.
//! @family Navigation

use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || ([125., 130.], "Work".to_owned(), 0usize),
        |(widths, folder, file), ui| {
            column().width_full().max_width(480.).show(ui, |ui| {
                plico_ui::column_view(widths).height(136.).show(ui, |ui, index| {
                    let names = if folder == "Work" { ["Brief", "Schedule"] } else { ["Travel", "Recipes"] };
                    column().size_full().padding(6.).gap(2.).show(ui, |ui| match index {
                        0 => {
                            sidebar_choice("Work", folder, "Work").show(ui);
                            sidebar_choice("Home", folder, "Home").show(ui);
                        }
                        1 => {
                            for (i, name) in names.iter().enumerate() {
                                sidebar_entry(*name, *file == i).key(*name).on_click(|| *file = i).show(ui);
                            }
                        }
                        _ => {
                            icon(&crate::icons::FILE_TEXT).square(32.).show(ui);
                            fmt!("{}.pdf", names[*file]).show(ui);
                        }
                    });
                });
            });
        },
    );
}
