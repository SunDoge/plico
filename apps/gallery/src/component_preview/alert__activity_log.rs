//! Follow upload events as they are appended to an accessible log.
//! @name Activity log
use plico::prelude::*;

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    let completed = cx.state(|| 0u32);
    let failed = cx.state(|| false);
    column(cx).gap(8).max_width(px(360.)) + |cx| {
        if button(cx).text("Complete upload").clicked() {
            completed.set(completed.get().saturating_add(1));
            failed.set(false);
        }
        if button(cx).text("Report upload failure").clicked() {
            failed.set(true);
        }
        if failed.get() {
            alert(cx, "Upload failed", "Retry the upload.", Tone::Danger);
        }
        column(cx).aria_log("Upload activity").gap(4) + |cx| {
            for index in 0..=completed.get() {
                cx.keyed(u64::from(index), |cx| {
                    if index == 0 {
                        text(cx, "Uploads ready");
                    } else {
                        text!(cx, "Upload {index} complete");
                    }
                });
            }
        };
    };
}
