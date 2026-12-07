//! Enter a query and navigate its matches.
//! @family Controls

use plico::prelude::*;

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    const DOCUMENT: &str = "A build produces logs. Read the build logs to find errors.";
    let state = cx.state(|| (true, "build".to_owned(), 0));
    let (mut open, mut query, mut active) = state.get();
    column(cx).width_percent(100.).max_width(px(440.)).gap(14) + |cx| {
        if !open && button(cx).text("Find in document").clicked() {
            open = true;
        }
        let count = if query.is_empty() { 0 } else { DOCUMENT.matches(&query).count() };
        find_bar(cx, &mut open, &mut query, count, &mut active);
        text(cx, DOCUMENT).color(Color::Muted);
    };
    state.set((open, query, active));
}
