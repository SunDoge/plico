//! Grouped rows with accessories and platform-specific disclosure and press feedback.
//! @family Navigation
use plico::{
    prelude::*,
    widgets::mobile::{self, Look, RowOptions},
};

#[component]
pub(super) fn preview(cx: &mut UiContext) {
    let appearance = cx.state(|| 0);
    let selected = cx.state(|| "");
    let mut index = appearance.get();
    segmented_control(cx, &mut index, &["Cupertino", "Material"])
        .label("Appearance")
        .changed();
    appearance.set(index);
    let look = if index == 0 {
        Look::Cupertino
    } else {
        Look::Material
    };
    mobile::section(
        cx,
        "Library",
        look,
        ["Downloads", "Archive"],
        |title| *title,
        |cx, title| {
            let first = title == "Downloads";
            if mobile::list_row(
                cx,
                title,
                RowOptions {
                    look,
                    subtitle: if first { "On this device" } else { "" },
                    disclosure: first,
                },
                |cx| {
                    if first {
                        text(cx, "↓");
                    }
                },
                |cx| {
                    if first {
                        text(cx, "12");
                    }
                },
            ) {
                selected.set(title);
            }
        },
    );
    text!(cx, "Selected: {}", selected.get());
}
