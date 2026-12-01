//! A destination bar with a count badge and platform-specific selection treatment.
//! @family Navigation
use plico::{
    prelude::*,
    widgets::mobile::{self, BottomBarOptions, Destination, Look},
};

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    let platform = cx.state(|| 1);
    let page = cx.state(|| 0);
    let mut index = platform.get();
    let mut selected = page.get();
    let items = [
        Destination {
            label: "Folders",
            icon: Some(&crate::icons::FOLDER),
            badge: "",
        },
        Destination {
            label: "Messages",
            icon: Some(&crate::icons::MESSAGE_SQUARE),
            badge: "3",
        },
        Destination {
            label: "Archive",
            icon: Some(&crate::icons::ARCHIVE),
            badge: "",
        },
    ];
    column(cx).width_percent(100.).max_width(px(440.)).gap(16) + |cx| {
        segmented_control(cx, &mut index, &["Cupertino", "Material"]).label("Appearance").changed();
        text(cx, items[selected].label).aria_heading(1).font_size(22).weight(600);
        mobile::bottom_bar(
            cx,
            &mut selected,
            &items,
            BottomBarOptions {
                label: Some("Destinations"),
                look: if index == 0 { Look::Cupertino } else { Look::Material },
                ..Default::default()
            },
        );
    };
    platform.set(index);
    page.set(selected);
}
