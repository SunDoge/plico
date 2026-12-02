//! Replace a symbol about its center; reduced motion keeps the crossfade.
//! @name Replacement
use plico::prelude::*;

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    let selection = cx.state(|| 0);
    let mut selected = selection.get();
    column(cx).gap(16).align(Align::Center) + |cx| {
        segmented_control(cx, &mut selected, &["Sun", "Moon"]).label("Symbol").changed();
        let (asset, name) = if selected == 0 { (&crate::icons::SUN, "Sun") } else { (&crate::icons::MOON, "Moon") };
        icon(cx, asset).size(64., 64.).color(Color::Foreground).aria_label(name).content_transition();
    };
    selection.set(selected);
}
