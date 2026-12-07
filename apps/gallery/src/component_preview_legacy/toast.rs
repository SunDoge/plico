//! Show a transient message using the toast host.
//! @family Feedback

use plico::prelude::*;

#[component]
pub(super) fn preview(cx: &mut UiContext) {
    let source = cx.state(|| std::cell::RefCell::new(ToastHost::default()));
    let state = source.read();
    let mut toasts = state.borrow_mut();
    if button(cx).text("Save project").clicked() {
        toasts.add(Toast::message("Project saved"));
    }
    toast_viewport(cx, &mut toasts);
}
