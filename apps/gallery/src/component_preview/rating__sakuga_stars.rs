//! A star rating with burst effects.
//! @name Sakuga VFX
use plico_tree::prelude::*;

#[component]
pub(super) fn preview(ui: &mut Ui<'_>) {
    component_view(crate::sakuga::retained_rating_demo).show(ui);
}
