//! A storm cloud follows loading and bursts at completion.
//! @name Sakuga VFX
use plico::prelude::*;

pub(super) fn preview(cx: &mut UiContext) {
    crate::sakuga::storm_progress(cx);
}
