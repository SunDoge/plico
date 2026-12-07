//! Select a mailbox in a sectioned sidebar.
//! @family Navigation

use plico::prelude::*;

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    let state = cx.state(|| "inbox".to_owned());
    let mut mailbox = state.get();
    sidebar(cx).width(216.).height(168.) + |cx| {
        sidebar_section(cx, "Mailboxes", None, |cx| {
            sidebar_choice(cx, "inbox", &mut mailbox, "Inbox", None);
            sidebar_choice(cx, "sent", &mut mailbox, "Sent", None);
            sidebar_choice(cx, "archive", &mut mailbox, "Archive", None);
        });
    };
    state.set(mailbox);
}
