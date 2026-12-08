//! Compare desktop menu triggers with the working in-canvas browser menu.
//! @family Overlays

use plico_tree::prelude::*;

use plico::{ContextMenuCommand, ContextMenuItem};
fn result_for(command: &str) -> &'static str {
    match command {
        "duplicate" => "Duplicated",
        "pdf" => "Exported as PDF",
        _ => "",
    }
}

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || (false, ""),
        |(open, result), ui| {
            column().gap(10.).align(Align::Center).show(ui, |ui| {
                row().gap(8.).wrap(true).justify(Justify::Center).show(ui, |ui| {
                    if let Some(command) = native_menu_button("Desktop menu").show(ui, actions) {
                        *result = result_for(&command);
                    }
                    row().gap(1.).show(ui, |ui| {
                        if button("Desktop split").disabled(cfg!(target_arch = "wasm32")).show(ui).clicked() {
                            *result = "Duplicated";
                        }
                        if let Some(command) =
                            native_menu_button("Desktop split menu").show(ui, actions)
                        {
                            *result = result_for(&command);
                        }
                    });
                });
                if menu("In-canvas menu", open).show(ui, &[MenuItem::new("Duplicate", "Duplicate")]).is_some() {
                    *result = "Duplicated";
                }
                if !result.is_empty() {
                    text(*result).show(ui);
                }
            });
        },
    );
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
