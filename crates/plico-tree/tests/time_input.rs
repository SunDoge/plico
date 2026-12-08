use std::borrow::Cow;
use std::time::Duration;

use plico::{CalendarDate, DayPeriods, Localizer, TimeInputFormat, TimeOfDay};
use plico_renderer::SemanticRole;
use plico_tree::{TreeTester, prelude::*};

struct RegionalClock {
    time: TimeOfDay,
}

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

impl TreeView for RegionalClock {
    fn show(&mut self, ui: &mut Ui<'_>) {
        time_input("Alarm", &mut self.time)
            .locale(&LocalTime)
            .show(ui);
    }
}

#[test]
fn twelve_hour_field_respects_local_segment_order_and_digit_timeout() {
    let mut tester = TreeTester::new(RegionalClock {
        time: TimeOfDay::new(23, 30).unwrap(),
    });
    let snapshot = tester.semantics();
    let period = snapshot
        .node_by_role(SemanticRole::SpinButton, "Alarm AM/PM", None)
        .unwrap();
    let hour = snapshot
        .node_by_role(SemanticRole::SpinButton, "Alarm hours", None)
        .unwrap();
    let minute = snapshot
        .node_by_role(SemanticRole::SpinButton, "Alarm minutes", None)
        .unwrap();
    assert!(period.bounds[0] < hour.bounds[0] && hour.bounds[0] < minute.bounds[0]);
    assert_eq!(period.value.as_deref(), Some("Evening"));
    tester.press_key("Tab");
    assert_eq!(tester.semantics().focus, Some(period.id));
    tester.press_key("m");
    assert_eq!(tester.view().time.hour(), 11);
    tester.press_key("ArrowRight");
    assert_eq!(tester.semantics().focus, Some(hour.id));
    tester.press_key("ArrowUp");
    assert_eq!(tester.view().time.hour(), 0);
    tester.press_key("1");
    tester.advance(Duration::from_secs(2));
    tester.press_key("2");
    assert_eq!(tester.view().time.hour(), 2);
    assert_eq!(tester.semantics().focus, Some(minute.id));
}
