//! Document commands from MyGO examples/gallery at 2b2ff53d (MIT).
//! @name Document
use plico::prelude::*;

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    let menu = cx.state(plico::PopoverState::default);
    let mut menu_state = menu.get();
    let choices = cx.state(|| ([false; 3], 0, false));
    let (mut styles, mut view, mut inspector) = choices.get();
    let status = cx.state(|| "");
    column(cx).width_percent(100.).gap(8) + |cx| {
        toolbar(cx).aria_label("Document").width_percent(100.).border(1., Color::Border).radius(8.) + |cx| {
            let new = split_button(cx, &mut menu_state, "New") + |cx| {
                for label in ["New Letter", "New Report", "New Résumé"] {
                    if menu_item(cx, label).key(label).clicked() {
                        status.set(label);
                    }
                }
            };
            if new.action.clicked() {
                status.set("New document");
            }
            if button(cx).text("Open").clicked() {
                status.set("Opened");
            }
            toggle_group(cx, "Style") + |cx| {
                for (label, on) in
                    ["Bold", "Italic", "Underline"].into_iter().zip(&mut styles)
                {
                    toggle_button(cx, label, on).key(label).response();
                }
            };
            segmented_control(cx, &mut view, &["List", "Grid", "Columns"]).label("View").changed();
            toolbar_spacer(cx);
            toggle_button(cx, "Inspector", &mut inspector).response();
        };
        if !status.get().is_empty() {
            text(cx, status.get()).color(Color::Muted);
        }
    };
    menu.set(menu_state);
    choices.set((styles, view, inspector));
}
