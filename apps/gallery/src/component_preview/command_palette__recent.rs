//! Recent commands arrive while the palette is open. The keyboard choice follows the command ID.
//! @family Overlays
use crate::i18n::{Language, catalog};
use plico::prelude::*;
use std::time::Duration;

#[component]
pub(super) fn preview(cx: &mut UiContext) {
    let state = cx.state(CommandPalette::default);
    let deadline = cx.state(|| None::<Duration>);
    let language = cx.state(|| 0);
    let mut index = language.get();
    segmented_control(cx, &mut index, &["English", "简体中文"])
        .label("Palette language")
        .changed();
    language.set(index);
    let mut palette = state.get();
    if button(cx).text("Search recent files").clicked() {
        palette.open = true;
        deadline.set(Some(cx.now() + Duration::from_secs(2)));
    }
    let mut items = vec![
        CommandItem::new("draft", "Draft"),
        CommandItem::new("notes", "Notes"),
    ];
    if let Some(at) = deadline.get().filter(|_| palette.open) {
        if cx.now() >= at {
            items.insert(0, CommandItem::new("inbox", "Inbox"));
        } else {
            cx.request_rebuild_at(at);
        }
    }
    let language = if index == 0 {
        Language::English
    } else {
        Language::Chinese
    };
    cx.localized(catalog(language), |cx| {
        command_palette(cx, &mut palette, &items);
    });
    state.set(palette);
}
