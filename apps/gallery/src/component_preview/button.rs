use plico::prelude::*;

#[component]
pub(super) fn preview(cx: &mut UiContext) {
    let count = cx.state(|| 0u32);
    column(cx).gap(14).align(Align::Center).children(|cx| {
        row(cx)
            .gap(8)
            .wrap(true)
            .justify(Justify::Center)
            .children(|cx| {
                if button(cx).text("Add one").primary().clicked() {
                    count.set(count.get() + 1);
                }
                if button(cx).text("Reset").ghost().clicked() {
                    count.set(0);
                }
                button(cx).text("Unavailable").disabled(true);
            });
        text!(cx, "Count: {}", count.get()).color(Color::Muted);
    });
}
