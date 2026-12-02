//! Navigate settings headers with the keyboard and edit the controls inside each section.
//! @name Preferences
//! @tall

// MyGO examples/gallery/main.go, controls / Disclosure (2b2ff53d, MIT).
use plico::prelude::*;

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    let sections = cx.state(|| [false, true, false, false]);
    let preferences = cx.state(|| [false; 2]);
    let [mut advanced, mut general, mut privacy, mut keyboard] = sections.get();
    let [mut verbose, mut share] = preferences.get();
    column(cx).width_percent(100.).max_width(px(480.)).gap(12.) + |cx| {
        collapsible(cx, "Advanced options", &mut advanced, |cx| {
            checkbox(cx, "Verbose logging", &mut verbose).changed();
        });
        accordion(cx, |cx| {
            accordion_item(cx, "General", &mut general, |cx| {
                text(cx, "Startup, appearance and updates.");
            });
            accordion_item(cx, "Privacy", &mut privacy, |cx| {
                checkbox(cx, "Share usage data", &mut share).changed();
            });
            accordion_item(cx, "Keyboard", &mut keyboard, |cx| {
                text(cx, "Up and Down move between the headers, as do Home and End; Enter and Space open and close them.")
                    .color(Color::Muted);
            });
        });
    };
    sections.set([advanced, general, privacy, keyboard]);
    preferences.set([verbose, share]);
}
