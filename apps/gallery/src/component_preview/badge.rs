use plico_tree::Ui;

use super::support::controls::badge_tones;

pub(super) fn preview(ui: &mut Ui<'_>) {
    badge_tones(ui, false);
}
