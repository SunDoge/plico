//! Expand folders and select a visible tree row.
//! @family Collections

use plico::prelude::*;

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    let source = cx.state(|| (true, "lib.rs"));
    let (mut open, mut selected) = source.get();
    column(cx).width(230.) + |cx| {
        tree(cx, |cx| {
            let root = tree_item(cx, "src", selected == "src", Some(&mut open), 0, |cx| {
                for file in ["lib.rs", "widgets.rs"] {
                    cx.keyed(file, |cx| {
                        if tree_item(cx, file, selected == file, None, 1, |_| {}).clicked() {
                            selected = file;
                        }
                    });
                }
            });
            if root.clicked() {
                selected = "src";
            }
        });
    };
    source.set((open, selected));
}
