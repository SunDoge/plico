//! Press and hold a custom surface to spread Material ink from the point of contact.
//! @family Controls
use plico::{prelude::*, widgets::mobile::ink};

#[component]
pub(super) fn preview(cx: &mut UiContext) {
    let presses = cx.state(|| 0);
    if button_base(cx, "Ink surface")
        .width(216.)
        .height(72.)
        .radius(16.)
        .clip(true)
        .align(Align::Center)
        .justify(Justify::Center)
        .background(Color::Surface)
        .border(1., Color::Border)
        .children(|cx| {
            text(cx, "Press and hold");
            ink(cx);
        })
        .clicked()
    {
        presses.set(presses.get() + 1);
    }
    text!(cx, "Presses: {}", presses.get());
}
