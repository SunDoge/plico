use plico::prelude::*;

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    let state = cx.state(plico::PopoverState::default);
    let notifications = cx.state(|| true);
    let mut overlay = state.get();
    let mut enabled = notifications.get();
    popover(cx, &mut overlay, "Quick settings") + |cx| {
        switch(cx, "Notifications", &mut enabled);
    };
    state.set(overlay);
    notifications.set(enabled);
}
