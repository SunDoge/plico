//! Open a menu with a long option inside a fixed-width trigger.
//! @name Long labels

use plico::prelude::*;

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    let selected = cx.state(|| 0);
    let popup = cx.state(PopoverState::default);
    let mut value = selected.get();
    let mut menu = popup.get();
    let options = [
        SelectOption::new("stable", 0, "Stable"),
        SelectOption::new("candidate", 1, "Release candidate with extended compatibility"),
        SelectOption::new("nightly", 2, "Nightly"),
    ];
    select(cx, &mut menu, "Release channel", &mut value, &options).width(208.);
    selected.set(value);
    popup.set(menu);
}
