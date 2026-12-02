//! Tab between buttons to reveal their focus rings at the scroll viewport edges.
//! @name Keyboard focus

// MyGO ui/focus_reveal_test.go (2b2ff53d, MIT).
use plico::prelude::*;

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    scroll(cx).aria_label("Commands").height(152.).width(240.).background(Color::Panel) + |cx| {
        column(cx).padding(12.).gap(10.) + |cx| {
            for label in [
                "New",
                "Open",
                "Save",
                "Duplicate",
                "Rename",
                "Archive",
                "Export",
                "Close",
            ] {
                button(cx).key(label).text(label).focus_ring_offset(3.).focus_ring_color(Color::Info);
            }
        };
    };
}
