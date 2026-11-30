use plico::prelude::*;

#[component]
pub(super) fn preview(cx: &mut UiContext) {
    let selected = cx.state(|| "Inter".to_owned());
    let mut value = selected.get();
    combobox(
        cx,
        "Font",
        &mut value,
        &["Inter", "Instrument Sans", "IBM Plex Mono"],
    );
    selected.set(value);
}
