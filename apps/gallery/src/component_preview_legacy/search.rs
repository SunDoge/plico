use plico::prelude::*;

#[component]
pub(super) fn preview(cx: &mut UiContext) {
    let state = cx.state(String::new);
    let mut query = state.get();
    search_box(cx, "Search projects", &mut query)
        .placeholder("Search projects…")
        .width(220)
        .response();
    state.set(query);
}
