//! Search commands by title or keyword. Use the arrows or Page Down to choose an action.
//! @family Overlays
use plico::prelude::*;

#[component]
pub(super) fn preview(cx: &mut UiContext) {
    let commands = cx.state(|| {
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
        items.extend(
            (1..=32).map(|i| CommandItem::new(format!("file-{i}"), format!("Open file {i}"))),
        );
        items
    });
    let state = cx.state(CommandPalette::default);
    let result = cx.state(String::new);
    let mut palette = state.get();
    if button(cx).text("Open commands").clicked() {
        palette.open = true;
    }
    if let Some(id) = command_palette(cx, &mut palette, &commands.read()) {
        result.set(id);
    }
    state.set(palette);
    if !result.read().is_empty() {
        text!(cx, "Executed {}", result.read());
    }
}
