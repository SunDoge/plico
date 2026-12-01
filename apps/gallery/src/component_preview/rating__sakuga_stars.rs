//! Ratings light up one star at a time.
//! @name Sakuga VFX
use plico::prelude::*;

pub(super) fn preview(cx: &mut UiContext) {
    crate::sakuga::rating_demo(cx);
}
