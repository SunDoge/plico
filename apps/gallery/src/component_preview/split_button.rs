use plico::prelude::*;

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    let popover = cx.state(plico::PopoverState::default);
    let selected = cx.state(|| "None");
    let mut state = popover.get();
    column(cx).gap(10).align(Align::Center) + |cx| {
        let result = split_button(cx, &mut state, "Export").children(|cx| {
            if menu_item(cx, "Export as SVG").clicked() {
                selected.set("SVG");
            }
        });
        if result.action.clicked() {
            selected.set("PNG");
        }
        text!(cx, "Format: {}", selected.get()).color(Color::Muted);
    };
    popover.set(state);
}
