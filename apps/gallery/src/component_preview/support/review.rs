use plico::AttachmentPoint;
use plico_tree::prelude::*;

#[rustfmt::skip]
pub(in crate::component_preview) fn review_settings(
    ui: &mut Ui<'_>,
    open: &mut bool,
    reminders: &mut bool,
    attachment: Option<(AttachmentPoint, AttachmentPoint)>,
) {
    let popover = anchored_popover("Review settings", open).width(220.)
        .when_some(attachment, |popover, (anchor, panel)| {
        popover.attachment(anchor, panel)
    });
    let closed = popover.show(ui, |ui| {
        column().gap(8.).show(ui, |ui| {
            switch("Review reminders", reminders).show(ui);
            button("Done").show(ui).clicked()
        }).inner
    });
    if closed == Some(true) {
        *open = false;
        ui.request_rebuild();
    }
}
