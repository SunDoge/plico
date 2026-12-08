//! A slider with speed lines.
//! @name Sakuga VFX
use plico_tree::prelude::*;

#[component]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.component(crate::sakuga::retained_slider_demo);
}
