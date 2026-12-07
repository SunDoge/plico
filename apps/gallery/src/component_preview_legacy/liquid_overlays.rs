//! Open a glass dropdown, popover, or select above the backdrop.
//! @family Materials

use plico::{prelude::*, widgets::liquid};

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    let source = cx.state(|| {
        (
            PopoverState::default(),
            PopoverState::default(),
            PopoverState::default(),
            0,
        )
    });
    let (mut menu, mut settings, mut select, mut value) = source.get();
    column(cx).style(super::liquid_preview_surface(390., 14, 10, 0xe1d6e7)) + |cx| {
        row(cx).gap(10).wrap(true) + |cx| {
            liquid::dropdown_menu(cx, &mut menu, "Actions") + |cx| {
                menu_item(cx, "Duplicate");
                liquid::menu_separator(cx);
                menu_item(cx, "Archive");
            };
            liquid::popover(cx, &mut settings, "Settings") + |cx| {
                text(cx, "Workspace settings");
            };
        };
        let options = [
            SelectOption::new("stable", 0, "Stable"),
            SelectOption::new("preview", 1, "Preview"),
        ];
        liquid::select(cx, &mut select, "Channel", &mut value, &options).width(200.);
    };
    source.set((menu, settings, select, value));
}
