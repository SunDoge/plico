//! Choose the meeting date and time, change its tint, or browse for a separate due date.
//! @name Meeting
//! @tall

// MyGO examples/gallery/main.go, controls / Dates, times and colors (2b2ff53d, MIT).
use plico_tree::prelude::*;

use plico::{CalendarDate, CalendarState, TimeOfDay};

struct Meeting {
    date: CalendarState,
    time: TimeOfDay,
    tint: Color,
    due: CalendarDate,
}

fn meeting() -> Meeting {
    let date = CalendarDate::new(2026, 10, 15).expect("valid initial meeting");
    Meeting {
        date: CalendarState::new(date).with_selected(date),
        time: TimeOfDay::new(9, 30).expect("valid initial time"),
        tint: Color::Literal(0x2563eb),
        due: CalendarDate::new(2026, 10, 29).expect("valid initial due date"),
    }
}

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(meeting, |state, ui| {
        row().width_full().wrap(true).gap(20.).align(Align::Start).show(ui, |ui| {
            calendar(&mut state.date).show(ui);
            column().gap(12.).show(ui, |ui| {
                form().show(ui, |ui| {
                    field("Time").show(ui, |ui| {
                        time_input("Meeting", &mut state.time).show(ui);
                    });
                    field("Tint").show(ui, |ui| {
                        color_well("Meeting tint", &mut state.tint).show(ui);
                    });
                    field("Due").show(ui, |ui| {
                        let label = format!(
                            "{} {}",
                            plico::english().month_name(state.due),
                            state.due.day()
                        );
                        date_input("Due date", &mut state.due).caption(label).close_on_same_date(false).show(ui);
                    });
                });
                if let Some(day) = state.date.selected() {
                    fmt!("{} at {}", plico::english().full_date(day), state.time).color(state.tint).show(ui);
                }
            });
        });
    });
}
