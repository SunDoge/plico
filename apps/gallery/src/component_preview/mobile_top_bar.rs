//! A screen title with leading and trailing actions and an optional large title.
//! @family Navigation
use plico::{
    prelude::*,
    widgets::mobile::{self, Look, TopBarOptions},
};

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    let platform = cx.state(|| 0);
    let large = cx.state(|| false);
    let editing = cx.state(|| false);
    let mut index = platform.get();
    column(cx).width_percent(100.).max_width(px(440.)).gap(16) + |cx| {
        segmented_control(cx, &mut index, &["Cupertino", "Material"]).label("Appearance").changed();
        let options = TopBarOptions {
            look: if index == 0 { Look::Cupertino } else { Look::Material },
            large: large.get(),
            background: Some(Color::Panel),
        };
        mobile::top_bar(
            cx,
            if editing.get() { "Edit folders" } else { "Folders" },
            options,
            |cx| {
                if button(cx).icon(&plico::icons::CHEVRON_LEFT).aria_label("Back").clicked() {
                    editing.set(false);
                }
            },
            |cx| {
                if button(cx).text(if editing.get() { "Done" } else { "Edit" }).clicked() {
                    editing.set(!editing.get());
                }
            },
        );
        let mut enabled = large.get();
        switch(cx, "Large title", &mut enabled);
        large.set(enabled);
    };
    platform.set(index);
}
