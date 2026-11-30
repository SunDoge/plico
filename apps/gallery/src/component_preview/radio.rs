use plico::prelude::*;

#[component]
pub(super) fn preview(cx: &mut UiContext) {
    let selected = cx.state(|| "Medium");
    radio_group(cx, |cx| {
        for size in ["Small", "Medium", "Large"] {
            cx.keyed(size, |cx| {
                if radio(cx, size, selected.get() == size).clicked() {
                    selected.set(size);
                }
            });
        }
    });
}
