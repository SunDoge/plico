//! Reveal actions on a message while scrolling the inbox.
//! @name Scrollable inbox
use plico::{
    prelude::*,
    widgets::mobile::{SwipeAction, SwipeOptions, SwipeSelection, swipe_row},
};

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    let right_to_left = cx.state(|| false);
    let result = cx.state(|| None::<(usize, &'static str)>);
    let mut rtl = right_to_left.get();
    checkbox(cx, "Right-to-left layout", &mut rtl);
    right_to_left.set(rtl);
    let leading = [SwipeAction {
        label: "Pin",
        ..Default::default()
    }];
    let trailing = [
        SwipeAction {
            label: "Archive",
            ..Default::default()
        },
        SwipeAction {
            label: "Delete",
            destructive: true,
            ..Default::default()
        },
    ];
    column(cx).direction(if rtl { Direction::Rtl } else { Direction::Ltr }).width_percent(100.).height(164.)
        .scroll_y(true) + |cx|
    {
        for i in 1..=12usize {
            cx.keyed(i, |cx| {
                column(cx).height(48.).shrink(0.) + |cx| {
                    let selection = swipe_row(
                        cx,
                        None,
                        SwipeOptions {
                            leading: &leading,
                            trailing: &trailing,
                        },
                        |cx| {
                            if button(cx).text(format!("Message {i}")).height(48.).width_percent(100.).clicked() {
                                result.set(Some((i, "Open")));
                            }
                        },
                    );
                    if let Some(selection) = selection {
                        let label = match selection {
                            SwipeSelection::Leading(index) => leading[index].label,
                            SwipeSelection::Trailing(index) => trailing[index].label,
                        };
                        result.set(Some((i, label)));
                    }
                };
            });
        }
    };
    if let Some((i, action)) = result.get() {
        text!(cx, "{action} message {i}");
    }
}
