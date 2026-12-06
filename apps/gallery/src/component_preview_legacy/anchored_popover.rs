//! Popover attached to points of its trigger, with viewport-aware flipping.
//! @family Overlays
use plico::prelude::*;

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    let state = cx.state(PopoverState::default);
    let reminders = cx.state(|| true);
    let mut open = state.get();
    let mut enabled = reminders.get();

    column(cx).width_percent(100.).height_percent(100.).padding(12).align(Align::Center).justify(Justify::End) + |cx| {
        popover(cx, &mut open, "Review settings").attach_to(AttachmentPoint::Bottom, AttachmentPoint::Top)
            .attach_edge_margin(12.).attached_origin().anchor_gap(8.).width(220.) + |cx|
        {
            column(cx).padding(12).gap(8) + |cx| {
                switch(cx, "Review reminders", &mut enabled);
                if button(cx).text("Done").clicked() {
                    cx.close_popover();
                }
            };
        };
    };
    state.set(open);
    reminders.set(enabled);
}
