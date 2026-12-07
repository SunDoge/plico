//! Right-click the target or press Shift+F10 to open a Plico context menu.
//! @family Overlays

use plico::prelude::*;

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    let menu = cx.state(|| std::cell::RefCell::new(ContextMenuState::default()));
    let chosen = cx.state(|| false);
    let source = menu.read();
    let mut state = source.borrow_mut();
    let target = cx.popover_anchor("preview-target");
    column(cx).context_menu_anchor(target) + |cx| {
        button(cx).text("Context menu target").width(175.);
    };
    context_menu_base(cx, target, &mut state, "Actions").panel_style(plico::Style {
        width: Some(160.),
        padding: 6.,
        ..Default::default()
    }).children(|cx| {
        if menu_item(cx, "Duplicate").clicked() {
            chosen.set(true);
        }
        menu_item(cx, "Unavailable").tooltip("Select a project first.").disabled(true);
    });
    if chosen.get() {
        text(cx, "Duplicated");
    }
}
