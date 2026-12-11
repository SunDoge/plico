use plico::AttachmentPoint;
use plico_tree::prelude::*;

pub(in crate::component_preview) fn review_settings(
    ui: &mut Ui<'_>,
    open: &mut bool,
    reminders: &mut bool,
    attachment: Option<(AttachmentPoint, AttachmentPoint)>,
) {
    let popover = anchored_popover("Review settings", open).width(220.);
    let popover = if let Some((anchor, panel)) = attachment {
        popover.attachment(anchor, panel)
    } else {
        popover
    };
    let closed = popover.show(ui, |ui| {
        column()
            .gap(8.)
            .show(ui, |ui| {
                switch("Review reminders", reminders).show(ui);
                button("Done").show(ui).clicked()
            })
            .inner
    });
    if closed == Some(true) {
        *open = false;
        ui.request_rebuild();
    }
}
