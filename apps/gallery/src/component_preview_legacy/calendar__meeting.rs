//! Choose the meeting date and time, change its tint, or browse for a separate due date.
//! @name Meeting
//! @tall

// MyGO examples/gallery/main.go, controls / Dates, times and colors (2b2ff53d, MIT).
use plico::prelude::*;
use plico::{CalendarState, TimeOfDay};

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    let meeting = cx.state(|| {
        let day = CalendarDate::new(2026, 10, 15).expect("valid initial meeting");
        CalendarState::new(day).with_selected(day)
    });
    let time = cx.state(|| TimeOfDay::new(9, 30).expect("valid initial time"));
    let tint = cx.state(|| Color::Literal(0x2563eb));
    let tint_open = cx.state(|| false);
    let due = cx.state(|| CalendarDate::new(2026, 10, 29).expect("valid initial due date"));
    let due_open = cx.state(PopoverState::default);
    let (mut date, mut clock) = (meeting.get(), time.get());
    let (mut ink, mut editing_tint) = (tint.get(), tint_open.get());
    let mut popup = due_open.get();
    row(cx).width_percent(100.).wrap(true).gap(20.).align(Align::Start) + |cx| {
        calendar(cx, &mut date, cx.localizer().week_start());
        column(cx).gap(12.) + |cx| {
            form(cx, |cx| {
                field(cx, "Time") + |cx| {
                    time_input(cx, "Meeting", &mut clock);
                };
                field(cx, "Tint") + |cx| {
                    color_well(cx, "Meeting tint", &mut ink, &mut editing_tint);
                };
                field(cx, "Due") + |cx| {
                    let mut chosen = due.get();
                    let label = format!(
                        "{} {}",
                        cx.localizer().month_name(chosen),
                        chosen.day()
                    );
                    date_picker_button(cx, "Due date", &label, &mut chosen, &mut popup);
                    due.set(chosen);
                };
            });
            if let Some(day) = date.selected() {
                let label = cx.localizer().full_date(day);
                text!(cx, "{label} at {clock}").color(ink);
            }
        };
    };
    meeting.set(date);
    time.set(clock);
    tint.set(ink);
    tint_open.set(editing_tint);
    due_open.set(popup);
}
