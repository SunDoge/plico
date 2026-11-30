//! Double-click or press Enter to edit a label in place.
//! @family Controls

use plico::prelude::*;

#[component]
pub(super) fn preview(cx: &mut UiContext) {
    let path = cx.state(|| "release-notes.md".to_owned());
    let mut label = path.get();
    editable_text(cx, &mut label).response();
    path.set(label);
}
