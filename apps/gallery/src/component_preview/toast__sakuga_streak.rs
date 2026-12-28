//! A toast with a streak entrance.
//! @name Sakuga VFX
use plico_tree::prelude::*;

#[component]
pub(super) fn preview(ui: &mut Ui<'_>) {
    crate::sakuga::retained_toast_demo(ui);
}
