//! A help bubble springs out with puffs and lettering.
//! @name Sakuga VFX
use plico::prelude::*;

pub(super) fn preview(cx: &mut UiContext) {
    crate::sakuga::speech_tooltip(cx);
}
