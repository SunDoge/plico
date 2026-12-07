//! Spin through a list of sizes, or move the choice with the keyboard.
//! @family Controls
use plico::{prelude::*, widgets::mobile::wheel};

#[component]
pub(super) fn preview(cx: &mut UiContext) {
    let selected = cx.state(|| 0usize);
    let changes = cx.state(|| 0u32);
    let mut index = selected.get();
    let sizes = ["XS", "S", "M", "L", "XL", "2XL", "3XL", "4XL", "5XL", "6XL"];
    if wheel(cx, "Size", &mut index, &sizes) {
        changes.update(|n| *n += 1);
    }
    selected.set(index);
    text!(cx, "Size: {} ({})", sizes[index], changes.get());
}
