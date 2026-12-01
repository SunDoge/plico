//! Swipe between pages or select one programmatically.
//! @family Navigation
use plico::{
    prelude::*,
    widgets::mobile::{page_dots, page_view},
};

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    let selected = cx.state(|| 0usize);
    let mut page = selected.get();
    let names = ["Inbox", "Projects", "Notes", "Archive", "Trash"];
    column(cx).width_percent(100.).gap(8) + |cx| {
        row(cx).gap(8) + |cx| {
            if button(cx).text("Previous").clicked() {
                page = page.saturating_sub(1usize);
            }
            if button(cx).text("Next").clicked() {
                page = (page + 1).min(names.len() - 1);
            }
        };
        column(cx).height(180.).width_percent(100.) + |cx| {
            page_view(cx, "Pages", &mut page, names.len(), |cx, i| {
                column(cx).height_percent(100.).align(Align::Center).justify(Justify::Center)
                    .background(Color::Panel) + |cx|
                {
                    text(cx, names[i]).aria_heading(2);
                };
            });
        };
        page_dots(cx, page, names.len());
        text!(cx, "Page {} of {}", page + 1, names.len());
    };
    selected.set(page);
}
