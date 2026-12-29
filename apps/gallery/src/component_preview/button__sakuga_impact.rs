//! A confirmation button with an anime impact burst.
//! @name Sakuga VFX
use plico_tree::prelude::*;

#[component]
pub(super) fn preview(ui: &mut Ui<'_>) {
    crate::sakuga::retained_impact_demo(ui);
}
