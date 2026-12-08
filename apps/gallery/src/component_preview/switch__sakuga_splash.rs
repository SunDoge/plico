//! A switch with a splash burst.
//! @name Sakuga VFX
use plico_tree::prelude::*;

#[component]
pub(super) fn preview(ui: &mut Ui<'_>) {
    component_view(crate::sakuga::retained_switch_demo).show(ui);
}
