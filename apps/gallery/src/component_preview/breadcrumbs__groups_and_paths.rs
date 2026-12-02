//! Open a folder, return to an ancestor, and manage notification subscriptions.
//! @name Groups and paths
//! @tall

// MyGO examples/gallery/main.go, controls (2b2ff53d, MIT).
use plico::prelude::*;

const PATH: [&str; 5] = ["Macintosh HD", "Users", "ada", "Documents", "Reports"];

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    let reverse = cx.state(|| false);
    let mut rtl = reverse.get();
    checkbox(cx, "Right to left", &mut rtl).changed();
    reverse.set(rtl);
    let subscriptions = cx.state(|| [true, false, false]);
    let depth = cx.state(|| PATH.len() - 1);
    column(cx).direction(if rtl { Direction::Rtl } else { Direction::Ltr }).width_percent(100.).gap(12.) + |cx| {
        let [mut mail, mut calendar, mut messages] = subscriptions.get();
        checkbox_group(
            cx,
            "Notifications",
            &mut [
                CheckboxGroupItem::new("mail", "Mail", &mut mail),
                CheckboxGroupItem::new("calendar", "Calendar", &mut calendar),
                CheckboxGroupItem::new("messages", "Messages", &mut messages),
            ],
        );
        subscriptions.set([mail, calendar, messages]);
        let mut current = depth.get();
        if breadcrumbs_named(cx, "Path", &PATH[..=current], &mut current) {
            depth.set(current);
        }
        if let Some(next) = PATH.get(current + 1)
            && button(cx).text(format!("Open {next}")).clicked()
        {
            depth.set(current + 1);
        }
    };
}
