//! Toggle a group of checkboxes with mixed selection.
//! @family Controls

use plico::prelude::*;

#[component]
pub(super) fn preview(cx: &mut UiContext) {
    let items = cx.state(|| (true, false));
    let (mut mail, mut calendar) = items.get();
    checkbox_group(
        cx,
        "Notifications",
        &mut [
            CheckboxGroupItem::new("mail", "Mail", &mut mail),
            CheckboxGroupItem::new("calendar", "Calendar", &mut calendar),
        ],
    );
    items.set((mail, calendar));
}
