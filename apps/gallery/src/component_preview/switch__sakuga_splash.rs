//! A switch with a splash burst.
//! @name Sakuga VFX
use plico_tree::prelude::*;

#[component]
pub(super) fn preview(ui: &mut Ui<'_>) {
    crate::sakuga::retained_switch_demo(ui);
}
