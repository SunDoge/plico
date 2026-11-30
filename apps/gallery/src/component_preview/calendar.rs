use plico::prelude::*;

#[component]
pub(super) fn preview(cx: &mut UiContext) {
    let month = cx.state(|| {
        let date = plico::CalendarDate::new(2026, 11, 1).expect("valid date");
        plico::CalendarState::new(date)
    });
    let mut value = month.get();
    calendar(cx, &mut value, plico::WeekStart::Monday);
    month.set(value);
}
