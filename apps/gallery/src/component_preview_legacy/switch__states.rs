//! Compare interactive and disabled switches in both positions.
//! @name States

use plico::prelude::*;

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    let state = cx.state(|| (false, true));
    let (mut off, mut on) = state.get();
    let (mut locked_off, mut locked_on) = (false, true);
    column(cx).gap(10) + |cx| {
        switch(cx, "Notifications", &mut off);
        switch(cx, "Live sync", &mut on);
        switch(cx, "Beta features", &mut locked_off).disabled(true);
        switch(cx, "Audit log", &mut locked_on).disabled(true);
    };
    state.set((off, on));
}
