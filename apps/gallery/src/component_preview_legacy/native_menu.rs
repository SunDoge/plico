//! Compare desktop menu triggers with the working in-canvas browser menu.
//! @family Overlays

use plico::{prelude::*, widgets::menu_button};

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    let source = cx.state(PopoverState::default);
    let mut state = source.get();
    let result = cx.state(|| "");
    column(cx).gap(10).align(Align::Center) + |cx| {
        row(cx).gap(8).wrap(true).justify(Justify::Center) + |cx| {
            let trigger = menu_button(cx, "Desktop menu").disabled(cfg!(target_arch = "wasm32")).items(actions);
            let split = native_split_button(cx, "Desktop split").disabled(cfg!(target_arch = "wasm32"))
                .items(actions);
            if split.action.clicked() {
                result.set("Duplicated");
            }
            if let Some(selected) = trigger.or(split.menu) {
                result.set(match selected.command.as_str() {
                    "duplicate" => "Duplicated",
                    "pdf" => "Exported as PDF",
                    _ => "",
                });
            }
        };
        menu(cx, &mut state, "In-canvas menu") + |cx| {
            if menu_item(cx, "Duplicate").clicked() {
                result.set("Duplicated");
            }
        };
        if !result.get().is_empty() {
            text(cx, result.get());
        }
    };
    source.set(state);
}

fn actions() -> Vec<ContextMenuItem> {
    vec![
        ContextMenuCommand::new("duplicate", "Duplicate").into(),
        ContextMenuItem::Separator,
        ContextMenuItem::Submenu {
            label: "Export".into(),
            items: vec![
                ContextMenuCommand::new("pdf", "PDF").into(),
                ContextMenuCommand::new("svg", "SVG").enabled(false).into(),
            ],
        },
    ]
}
