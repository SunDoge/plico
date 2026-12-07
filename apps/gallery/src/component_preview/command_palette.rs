//! Search commands by title or keyword. Use the arrows or Page Down to choose an action.
//! @family Overlays
use plico::Shortcut;
use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || {
            let mut items = vec![
                CommandItem {
                    detail: "Show the navigation pane".into(),
                    keywords: "navigation panel".into(),
                    shortcut: Some(Shortcut::primary("b")),
                    ..CommandItem::new("sidebar", "Show Sidebar")
                },
                CommandItem {
                    disabled: true,
                    ..CommandItem::new("close", "Close workspace")
                },
                CommandItem {
                    detail: "Search across documents".into(),
                    keywords: "find text".into(),
                    ..CommandItem::new("search", "Workspace Search")
                },
                CommandItem::new("side", "Side"),
                CommandItem::new("omega", "Ὀδυσσεύς"),
            ];
            items.extend((1..=32).map(|i| CommandItem::new(format!("file-{i}"), format!("Open file {i}"))));
            (items, CommandPalette::default(), String::new())
        },
        |(commands, palette, result), ui| {
            column().align(Align::Center).show(ui, |ui| {
                if button("Open commands").show(ui).clicked() {
                    palette.open = true;
                }
                if let Some(id) = command_palette(ui, palette, commands) {
                    *result = id;
                }
                if !result.is_empty() {
                    plico_tree::fmt!("Executed {result}").show(ui);
                }
            });
        },
    );
}
