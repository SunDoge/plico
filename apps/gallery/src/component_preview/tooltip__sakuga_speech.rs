//! A speech-bubble tooltip.
//! @name Sakuga VFX
use plico_tree::prelude::*;

#[component]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.component(crate::sakuga::retained_tooltip_demo);
}
