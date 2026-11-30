use plico::prelude::*;

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    column(cx).width_percent(100.).max_width(Length::Px(360.)) + |cx| {
        alert(cx, "Storage is nearly full", "Free up space to continue uploading.", Tone::Warning);
    };
}
