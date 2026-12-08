//! A platform-styled list of actions and cancellation choices.
//! @family Overlays

use plico_tree::prelude::*;
use plico_tree::widgets::mobile::{ActionSheetOptions, Look, SheetAction, action_sheet};

#[derive(Default)]
struct State {
    open: bool,
    platform: usize,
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
            segmented(&mut state.platform, &["Cupertino", "Material"]).aria_label("Appearance").show(ui);
            let look = if state.platform == 0 { Look::Cupertino } else { Look::Material };
            if button("Manage photo").show(ui).clicked() {
                state.open = true;
            }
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
                text_fmt(format_args!("Selected: {}", state.selected)).show(ui);
            }
        });
    });
}
