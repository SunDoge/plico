//! A text input with drifting dust puffs.
//! @name Sakuga VFX
use plico_tree::prelude::*;

#[component]
pub(super) fn preview(ui: &mut Ui<'_>) {
    crate::sakuga::retained_input_demo(ui);
}
