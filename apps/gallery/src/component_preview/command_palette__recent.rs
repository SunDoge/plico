//! Recent commands arrive while the palette is open. The keyboard choice follows the command ID.
//! @family Overlays
use crate::i18n::{Language, catalog};
use plico::Localizer;
use plico_tree::prelude::*;
use std::time::Duration;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || (CommandPalette::default(), None::<Duration>, 0),
        |(palette, deadline, language), ui| {
            column().align(Align::Center).gap(8.).show(ui, |ui| {
                if segmented(language, &["English", "简体中文"]).aria_label("Palette language").show(ui) {
                    let locale = catalog(if *language == 0 { Language::English } else { Language::Chinese });
                    palette.label = locale.text("search-placeholder", "Search").into_owned();
                    palette.placeholder.clone_from(&palette.label);
                    palette.empty_text =
                        locale.text("command-no-results", "No results").into_owned();
                }
                if button("Search recent files").show(ui).clicked() {
                    palette.open = true;
                    *deadline = Some(ui.now() + Duration::from_secs(2));
                }
                let mut items = vec![
                    CommandItem::new("draft", "Draft"),
                    CommandItem::new("notes", "Notes"),
                ];
                if let Some(at) = deadline.filter(|_| palette.open) {
                    if ui.now() >= at {
                        items.insert(0, CommandItem::new("inbox", "Inbox"));
                    } else {
                        ui.request_rebuild_at(at);
                    }
                }
                command_palette(ui, palette, &items);
            });
        },
    );
}
