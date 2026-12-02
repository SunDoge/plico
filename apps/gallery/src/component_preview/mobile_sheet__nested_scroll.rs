//! Scroll a list or swipe across a shelf inside a draggable sheet.
//! @name Nested scrolling
use plico::{
    prelude::*,
    widgets::mobile::{SheetOptions, sheet},
};

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    let active = cx.state(|| false);
    let selected = cx.state(|| None::<usize>);
    let route_name = cx.state(|| "Coastal");
    let zoom = cx.state(|| 1.);
    let mut open = active.get();
    if button(cx).text("Choose a stop").clicked() {
        open = true;
    }
    sheet(
        cx,
        &mut open,
        "Stops",
        SheetOptions {
            detents: &[0.5, 0.92],
            ..Default::default()
        },
        |cx| {
            column(cx).height(120.).width_percent(100.).scroll_y(true) + |cx| {
                for i in 0..12 {
                    cx.keyed(i, |cx| {
                        if button(cx).text(format!("Stop {}", i + 1)).height(40.).shrink(0.).clicked() {
                            selected.set(Some(i + 1));
                        }
                    });
                }
            };
            row(cx).height(42.).width_percent(100.).scroll_x(true) + |cx| {
                for route in ["Coastal", "Airport", "Mountain", "City"] {
                    cx.keyed(route, |cx| {
                        if button(cx).text(route).width(160.).shrink(0.).clicked() {
                            route_name.set(route);
                        }
                    });
                }
            };
            text!(cx, "{} route", route_name.get());
            let mut scale = zoom.get();
            slider(cx, "Map scale", &mut scale, 0.0..=4.0);
            zoom.set(scale);
            if let Some(i) = selected.get() {
                text!(cx, "Selected stop {i}");
            }
        },
    );
    active.set(open);
}
