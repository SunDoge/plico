//! Swipe across a message to reveal its mail actions.
//! @family Navigation
use plico::{
    prelude::*,
    widgets::mobile::{SwipeAction, SwipeOptions, SwipeSelection, SwipeState, swipe_row},
};

#[component]
pub(super) fn preview(cx: &mut UiContext) {
    let state = cx.state(SwipeState::default);
    let last = cx.state(|| "None");
    let mut swipe = state.get();
    if button(cx).text("Close actions").clicked() {
        swipe.close();
    }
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
    let selected = swipe_row(
        cx,
        Some(&mut swipe),
        SwipeOptions {
            leading: &leading,
            trailing: &trailing,
        },
        |cx| {
            row(cx)
                .justify(Justify::Center)
                .width_percent(100.)
                .padding(14)
                .children(|cx| {
                    text(cx, "Project notes");
                });
        },
    );
    if let Some(action) = selected {
        last.set(match action {
            SwipeSelection::Leading(i) => leading[i].label,
            SwipeSelection::Trailing(i) => trailing[i].label,
        });
    }
    state.set(swipe);
    text!(cx, "Action: {}", last.get());
}
