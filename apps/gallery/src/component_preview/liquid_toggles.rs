//! Toggle a glass switch and checkbox, and adjust the glass slider.
//! @family Materials

use plico::{prelude::*, widgets::liquid};

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    let state = cx.state(|| (true, false, false, 0.55));
    let (mut enabled, mut checked, mut archived, mut volume) = state.get();
    column(cx).style(super::liquid_preview_surface(400., 20, 10, 0xe1dce9)) + |cx| {
        liquid::glass_switch_with_description(cx, "Notifications", "Send a daily summary", &mut enabled);
        liquid::glass_checkbox(cx, "Include archived", &mut archived);
        liquid::glass_checkbox_circle(cx, "Include attachments", &mut checked);
        liquid::glass_slider(cx, "Volume", &mut volume, 0.0..=1.0, 0.01, 200.);
    };
    state.set((enabled, checked, archived, volume));
}
