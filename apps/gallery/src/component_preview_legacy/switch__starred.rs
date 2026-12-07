//! MyGO gallery's pill switch built on SwitchBase (2b2ff53d, MIT).
//! @name Starred
use plico::prelude::*;

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    let state = cx.state(|| false);
    let mut on = state.get();
    let border = if on { Color::Accent } else { Color::Border };
    let ink = if on { Color::OnAccent } else { Color::Foreground };
    let face = if on { Color::Accent } else { Color::Rgba(0) };
    switch_base(cx, "Starred", &mut on).gap(6).padding_y(5.).padding_x(12.).radius(999.).border(1., border)
        .background(face).children(|cx, response| {
        icon(cx, &crate::icons::STAR).size(16., 16.).color(ink);
        text(cx, "Starred").color(ink);
        if response.changed() {
            cx.request_rebuild();
        }
    });
    state.set(on);
}
