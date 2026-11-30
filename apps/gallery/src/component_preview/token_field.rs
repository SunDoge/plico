use plico::prelude::*;

#[component]
pub(super) fn preview(cx: &mut UiContext) {
    let state = cx.state(|| vec!["Design".to_owned()]);
    let mut tags = state.get();
    token_field(cx, "Tags", &mut tags, &["Design", "Docs", "Release"])
        .placeholder("Add a tag…")
        .width(244)
        .response();
    state.set(tags);
}
