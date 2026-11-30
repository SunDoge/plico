use plico::prelude::*;

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    let selected = cx.state(|| plico::CalendarDate::new(2026, 11, 30).expect("valid date"));
    let is_open = cx.state(plico::ModalState::default);
    let (mut date, mut open) = (selected.get(), is_open.get());
    column(cx).height(350.) + |cx| {
        date_input(cx, "Publish date", &mut date, &mut open);
    };
    selected.set(date);
    is_open.set(open);
}
