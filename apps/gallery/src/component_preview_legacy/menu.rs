use plico::prelude::*;

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    let state = cx.state(plico::PopoverState::default);
    let selected = cx.state(|| "None");
    let mut overlay = state.get();
    column(cx).gap(10).align(Align::Center) + |cx| {
        menu(cx, &mut overlay, "Actions") + |cx| {
            if menu_item(cx, "Duplicate").clicked() {
                selected.set("Duplicate");
            }
            if menu_item(cx, "Archive").clicked() {
                selected.set("Archive");
            }
        };
        text!(cx, "Last action: {}", selected.get()).color(Color::Muted);
    };
    state.set(overlay);
}
