//! Combine rows, columns, spacers, dividers, and a responsive grid.
//! @family Layout

use plico::prelude::*;

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    column(cx).width_percent(100.).max_width(px(370.)).gap(12) + |cx| {
        row(cx).gap(8).align(Align::Center) + |cx| {
            text(cx, "Workspace").weight(650);
            spacer(cx);
            text(cx, "Synced").color(Color::Muted);
        };
        divider(cx);
        grid(cx).grid_columns([fr(1.), fr(1.)]).gap(8) + |cx| {
            for title in ["Sources", "Assets", "Logs", "Notes"] {
                cx.keyed(title, |cx| {
                    column(cx).padding(10).radius(8.).background(Color::Panel) + |cx| {
                        text(cx, title);
                    };
                });
            }
        };
    };
}
