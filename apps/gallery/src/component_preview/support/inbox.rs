use plico_tree::widgets::mobile::{SwipeAction, SwipeOptions, SwipeSelection};

pub(in crate::component_preview) const MAIL_ACTIONS: SwipeOptions<'static> = SwipeOptions {
    leading: &[SwipeAction {
        label: "Pin",
        color: None,
        destructive: false,
    }],
    trailing: &[
        SwipeAction {
            label: "Archive",
            color: None,
            destructive: false,
        },
        SwipeAction {
            label: "Delete",
            color: None,
            destructive: true,
        },
    ],
};

pub(in crate::component_preview) fn action_label(selection: SwipeSelection) -> &'static str {
    match selection {
        SwipeSelection::Leading(index) => MAIL_ACTIONS.leading[index].label,
        SwipeSelection::Trailing(index) => MAIL_ACTIONS.trailing[index].label,
    }
}
