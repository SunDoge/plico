use plico::prelude::*;

#[component]
pub(super) fn preview(cx: &mut UiContext) {
    row(cx)
        .gap(8)
        .wrap(true)
        .justify(Justify::Center)
        .children(|cx| {
            badge(cx, "Draft");
            badge_tone(cx, "Synced", Tone::Success);
            badge_tone(cx, "Review", Tone::Warning);
        });
}
