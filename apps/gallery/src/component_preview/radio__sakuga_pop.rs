//! A radio group with a springy dot, wedges, and drifting dust.
//! @name Sakuga VFX
use plico_tree::prelude::*;

#[component]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.component(crate::sakuga::retained_radio_demo);
}
