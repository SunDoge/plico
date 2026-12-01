//! Change the appearance of a group of mobile controls together.
//! @name Inherited appearance
use plico::{
    prelude::*,
    widgets::mobile::{self, Look, RowOptions},
};

#[component]
pub(super) fn preview(cx: &mut UiContext) {
    let appearance = cx.state(|| 0);
    let mut index = appearance.get();
    segmented_control(cx, &mut index, &["System", "Cupertino", "Material"])
        .label("Appearance")
        .changed();
    appearance.set(index);
    let look = [Look::Automatic, Look::Cupertino, Look::Material][index];
    mobile::with_look(cx, look, |cx| {
        let online = cx.state(|| true);
        let mut on = online.get();
        row(cx).align(Align::Center).gap(8).children(|cx| {
            text(cx, "Notifications");
            mobile::mobile_switch(cx, "Allow notifications", &mut on, Look::Automatic);
        });
        online.set(on);
        mobile::with_look(cx, Look::Material, |cx| {
            mobile::list_row(
                cx,
                "Material example",
                RowOptions::default(),
                |_| {},
                |_| {},
            );
        });
        let privacy = cx.state(|| false);
        let mut open = privacy.get();
        if mobile::list_row(cx, "Privacy", RowOptions::default(), |_| {}, |_| {}) {
            open = true;
        }
        mobile::sheet(
            cx,
            &mut open,
            "Privacy settings",
            Default::default(),
            |cx| {
                if mobile::list_row(cx, "Done", RowOptions::default(), |_| {}, |_| {}) {
                    cx.close_modal();
                }
            },
        );
        privacy.set(open);
    });
}
