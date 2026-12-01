//! A toast streaks in, lands in dust, then shrinks away.
//! @name Sakuga VFX
use plico::prelude::*;

pub(super) fn preview(cx: &mut UiContext) {
    crate::sakuga::streak_toast(cx);
}
