//! Drag the glass thumb to the far end to confirm the action.
//! @family Materials

use std::time::Duration;

use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || None::<Duration>,
        |reset, ui| {
            let now = ui.now();
            let (label, state) = if let Some(deadline) = reset.filter(|deadline| *deadline > now) {
                ui.request_rebuild_at(deadline);
                ("Confirmed", liquid::ActionState::Success)
            } else {
                ("Slide to confirm", liquid::ActionState::Idle)
            };
            if liquid::slide_to_confirm(ui, label, state, 246.) {
                *reset = Some(now + Duration::from_millis(2600));
                ui.request_rebuild();
            }
        },
    );
}
