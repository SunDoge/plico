use crate::icons;
use plico_tree::prelude::*;
use plico_ui::{PathItem, path_control};

pub(in crate::component_preview) fn location(ui: &mut Ui<'_>, popup: bool) {
    let items = [
        PathItem::new("Studio", &icons::FOLDER),
        PathItem::new("Documents", &icons::FOLDER_OPEN),
        PathItem::new("Report.pdf", &icons::FILE_TEXT),
    ];
    ui.local(
        || 2usize,
        |selected, ui| {
            column()
                .width_full()
                .max_width(380.)
                .gap(12.)
                .align(Align::Center)
                .show(ui, |ui| {
                    let path = path_control("Location", &items);
                    if let Some(index) = (if popup { path.popup() } else { path }).show(ui) {
                        *selected = index;
                    }
                    fmt!("Selected {}", items[*selected].name)
                        .color(Color::Muted)
                        .show(ui);
                });
        },
    );
}
