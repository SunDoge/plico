//! Drag the glass thumb to the far end to confirm the action.
//! @family Materials

use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local_value(None::<Duration>, |reset, ui| {
        let now = ui.now();
        let (label, state) = reset.filter(|deadline| *deadline > now).map_or(
            ("Slide to confirm", liquid::ActionState::Idle),
            |deadline| {
                ui.request_rebuild_at(deadline);
                ("Confirmed", liquid::ActionState::Success)
            },
        );
        if liquid::slide_to_confirm(ui, label, state, 246.) {
            *reset = Some(now + Duration::from_millis(2600));
            ui.request_rebuild();
        }
    });
}
