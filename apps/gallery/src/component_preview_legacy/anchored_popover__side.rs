//! Logical side attachment with flipping on narrow viewports.
//! @name Side attachment
use plico::{Style, prelude::*};

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    let state = cx.state(PopoverState::default);
    let direction = cx.state(|| false);
    let reminders = cx.state(|| true);
    let mut open = state.get();
    let mut rtl = direction.get();
    let mut enabled = reminders.get();
    let theme = cx.theme();
    let style = Style {
        width: Some(220.),
        padding: 12.,
        gap: 8.,
        radius: f32::from(theme.metrics.panel_radius()),
        background: Some(Color::Panel),
        scroll_y: true,
        border_width: 1.,
        border_color: Color::Border,
        ..Default::default()
    };

    column(cx).width_percent(100.).height_percent(100.).padding(12).gap(12).align(Align::End).justify(Justify::Center)
    + |cx|
    {
        switch(cx, "Right to left", &mut rtl);
        column(cx).direction(if rtl { Direction::Rtl } else { Direction::Ltr }) + |cx| {
            let trigger_node = cx.node_handle("review settings");
            let trigger = button_base(cx, "Review settings").handle(trigger_node).expanded(open.is_open())
                .padding(8).radius(f32::from(theme.metrics.radius)).background(Color::Control)
                .hover_background(Color::ControlHover) + |cx|
            {
                text(cx, "Review settings");
            };
            if trigger.response.clicked() {
                if open.is_open() {
                    open.close();
                } else {
                    open.open();
                }
                cx.request_rebuild();
            }
            popover_base(cx, trigger_node.popover_anchor(), &mut open).title("Review preferences")
                .attach_to(AttachmentPoint::TopEnd, AttachmentPoint::TopStart).attach_edge_margin(12.)
                .attached_origin().anchor_gap(8.).panel_style(style) + |cx|
            {
                switch(cx, "Review reminders", &mut enabled);
                if button(cx).text("Done").clicked() {
                    cx.close_popover();
                }
            };
        };
    };
    state.set(open);
    direction.set(rtl);
    reminders.set(enabled);
}
