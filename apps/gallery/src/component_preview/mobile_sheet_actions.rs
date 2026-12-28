//! A platform-styled list of actions and cancellation choices.
//! @family Overlays

use super::support::controls::mobile_appearance;
use plico_tree::prelude::*;
use plico_tree::widgets::mobile::{ActionSheetOptions, Look, SheetAction, action_sheet};

#[derive(Default)]
struct State {
    open: bool,
    selected: &'static str,
}

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    let actions = [
        SheetAction {
            label: "Share",
            destructive: false,
            disabled: false,
        },
        SheetAction {
            label: "Move",
            destructive: false,
            disabled: true,
        },
        SheetAction {
            label: "Delete",
            destructive: true,
            disabled: false,
        },
    ];
    ui.local(State::default, |state, ui| {
        column().gap(12.).align(Align::Start).show(ui, |ui| {
            let look = mobile_appearance(ui, Look::Cupertino);
            button("Manage photo").on_click(|| state.open = true).show(ui);
            if let Some(i) = action_sheet(
                ui,
                &mut state.open,
                &actions,
                ActionSheetOptions {
                    title: "Photo",
                    message: "Choose an action",
                    look,
                    ..Default::default()
                },
            ) {
                state.selected = actions[i].label;
            }
            if !state.selected.is_empty() {
                fmt!("Selected: {}", state.selected).show(ui);
            }
        });
    });
}
