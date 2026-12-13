//! Compare the neutral badge with success, warning, and danger tones.
//! @name Tones

use plico_tree::Ui;

use super::support::controls::badge_tones;

pub(super) fn preview(ui: &mut Ui<'_>) {
    badge_tones(ui, true);
}
