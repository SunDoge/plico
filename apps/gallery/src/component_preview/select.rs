use plico::{PopoverState, SelectOption, prelude::*};

#[component]
pub(super) fn preview(cx: &mut UiContext) {
    let selected = cx.state(|| 0usize);
    let popover = cx.state(PopoverState::default);
    let mut value = selected.get();
    let mut menu = popover.get();
    let options = [
        SelectOption::new("stable", 0, "Stable"),
        SelectOption::new("beta", 1, "Beta"),
        SelectOption::new("nightly", 2, "Nightly"),
    ];
    select(cx, &mut menu, "Release channel", &mut value, &options).width(190.);
    popover.set(menu);
    selected.set(value);
}
