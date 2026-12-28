use std::borrow::Cow;

use plico::{CalendarDate, DayPeriods, Localizer, TimeInputFormat, TimeOfDay};
use plico_tree::testing::prelude::*;

struct LocalTime;

impl Localizer for LocalTime {
    fn locale(&self) -> &str {
        "en"
    }

    fn text(&self, _: &str, fallback: &'static str) -> Cow<'_, str> {
        fallback.into()
    }

    fn month_year(&self, date: CalendarDate) -> String {
        plico::english().month_year(date)
    }

    fn weekday(&self, sunday_index: usize) -> Cow<'_, str> {
        plico::english().weekday(sunday_index)
    }

    fn time_input_format(&self) -> TimeInputFormat<'_> {
        TimeInputFormat {
            separator: ".".into(),
            day_periods: Some(DayPeriods {
                am: "Morning".into(),
                pm: "Evening".into(),
                first: true,
            }),
        }
    }
}

#[rustfmt::skip]
fn alarm(time: &mut TimeOfDay, ui: &mut Ui<'_>) {
    time_input("Alarm", time).locale(&LocalTime).show(ui);
}

#[test]
fn twelve_hour_field_respects_local_segment_order_and_digit_timeout() {
    let mut tester = TreeTester::new(TestState::new(TimeOfDay::new(23, 30).unwrap(), alarm));
    let snapshot = tester.semantics();
    let period = snapshot.expect_node(SemanticRole::SpinButton, "Alarm AM/PM");
    let hour = snapshot.expect_node(SemanticRole::SpinButton, "Alarm hours");
    let minute = snapshot.expect_node(SemanticRole::SpinButton, "Alarm minutes");
    assert!(period.bounds[0] < hour.bounds[0] && hour.bounds[0] < minute.bounds[0]);
    assert_eq!(period.value.as_deref(), Some("Evening"));
    tester.press_key("Tab");
    tester.assert_focused(period.id);
    tester.press_key("m");
    assert_eq!(tester.view().model.hour(), 11);
    tester.press_key("ArrowRight");
    tester.assert_focused(hour.id);
    tester.press_key("ArrowUp");
    assert_eq!(tester.view().model.hour(), 0);
    tester.press_key("1");
    tester.advance(Duration::from_secs(2));
    tester.press_key("2");
    assert_eq!(tester.view().model.hour(), 2);
    tester.assert_focused(minute.id);
}
