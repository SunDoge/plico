//! A text input with drifting dust puffs.
//! @name Sakuga VFX
use plico_tree::prelude::*;

#[component]
pub(super) fn preview(ui: &mut Ui<'_>) {
    component_view(crate::sakuga::retained_input_demo).show(ui);
}
