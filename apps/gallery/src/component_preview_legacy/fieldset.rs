//! Group related inputs under a shared legend.
//! @family Controls

use plico::prelude::*;

#[component]
pub(super) fn preview(cx: &mut UiContext) {
    let preferences = cx.state(|| (true, false));
    let (mut email, mut digest) = preferences.get();
    fieldset(cx, "Delivery preferences", |cx| {
        checkbox(cx, "Email updates", &mut email);
        checkbox(cx, "Weekly digest", &mut digest);
    });
    preferences.set((email, digest));
}
