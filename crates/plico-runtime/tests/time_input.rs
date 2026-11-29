use plico::{CalendarDate, DayPeriods, Localizer, TimeInputFormat, TimeOfDay, prelude::*};
use plico_renderer::SemanticRole;
use plico_runtime::{
    HostView,
    testing::{Command, Tester},
};
use std::{borrow::Cow, time::Duration};

struct Clock {
    value: TimeOfDay,
    changes: usize,
    twelve: bool,
}

struct ChineseClock;

impl Localizer for ChineseClock {
    fn locale(&self) -> &str {
        "zh-CN-u-hc-h12"
    }
    fn text(&self, id: &str, fallback: &'static str) -> Cow<'_, str> {
        match id {
            "time-hours" => "小时",
            "time-minutes" => "分钟",
            "time-day-period" => "上午/下午",
            _ => fallback,
        }
        .into()
    }
    fn month_year(&self, date: CalendarDate) -> String {
        date.to_string()
    }
    fn weekday(&self, _: usize) -> Cow<'_, str> {
        "".into()
    }
    fn time_input_format(&self) -> TimeInputFormat<'_> {
        TimeInputFormat {
            separator: ":".into(),
            day_periods: Some(DayPeriods {
                am: "上午".into(),
                pm: "下午".into(),
                first: true,
            }),
        }
    }
}

impl HostView for Clock {
    fn show(&mut self, cx: &mut UiContext<'_>) {
        column(cx).children(|cx| {
            button(cx).text("Before");
            let mut show_time = |cx: &mut UiContext<'_>| {
                if time_input(cx, "Alarm", &mut self.value) {
                    self.changes += 1;
                }
            };
            if self.twelve {
                cx.localized(&ChineseClock, show_time);
            } else {
                show_time(cx);
            }
            button(cx).text("After");
        });
    }
}

fn time(hour: u8, minute: u8) -> TimeOfDay {
    TimeOfDay::new(hour, minute).unwrap()
}

fn spin(ui: &Tester<Clock>, name: &str) -> plico_renderer::SemanticNode {
    ui.get_by_role(SemanticRole::SpinButton, name).unwrap()
}

#[test]
fn pointer_tab_arrows_digits_and_accessibility_operate_on_independent_segments() {
    let mut ui = Tester::new(
        Clock {
            value: time(7, 30),
            changes: 0,
            twelve: false,
        },
        320,
        160,
    )
    .unwrap();
    let hour = spin(&ui, "Alarm hours");
    let minute = spin(&ui, "Alarm minutes");
    assert_eq!(
        (hour.min_numeric_value, hour.max_numeric_value),
        (Some(0.), Some(23.))
    );
    assert_eq!(minute.max_numeric_value, Some(59.));
    assert!(hour.bounds[3] - hour.bounds[1] < 36.);
    ui.click("Alarm hours").unwrap();
    assert_eq!(ui.snapshot().focus, Some(hour.id));
    ui.key("ArrowUp").unwrap();
    assert_eq!(ui.view().value, time(8, 30));
    for _ in 0..9 {
        ui.key("ArrowDown").unwrap();
    }
    assert_eq!(ui.view().value, time(23, 30));
    ui.key("1").unwrap();
    ui.key("5").unwrap();
    assert_eq!(ui.view().value, time(15, 30));
    assert_eq!(ui.snapshot().focus, Some(minute.id));
    ui.key("4").unwrap();
    ui.key("5").unwrap();
    assert_eq!(ui.view().value, time(15, 45));
    ui.key("ArrowLeft").unwrap();
    ui.key("9").unwrap();
    assert_eq!(ui.view().value, time(9, 45));
    assert_eq!(ui.snapshot().focus, Some(minute.id));
    ui.key("Tab").unwrap();
    assert_eq!(
        ui.snapshot().focus,
        Some(ui.get_by_role(SemanticRole::Button, "After").unwrap().id)
    );
    ui.execute(Command::SetValue {
        label: "Alarm hours".into(),
        value: 11.,
    })
    .unwrap();
    assert_eq!(ui.view().value, time(11, 45));

    let changes = ui.view().changes;
    ui.update_view(|clock| clock.value = time(12, 8)).unwrap();
    assert_eq!(spin(&ui, "Alarm hours").numeric_value, Some(12.));
    assert_eq!(ui.view().changes, changes);
    ui.click("Alarm minutes").unwrap();
    ui.key("1").unwrap();
    ui.advance(Duration::from_secs(1)).unwrap();
    ui.key("2").unwrap();
    assert_eq!(ui.view().value, time(12, 2));
}

#[test]
fn chinese_day_period_comes_first_and_hours_wrap_inside_the_same_half() {
    let mut ui = Tester::new(
        Clock {
            value: time(7, 30),
            changes: 0,
            twelve: true,
        },
        320,
        160,
    )
    .unwrap();
    let period = spin(&ui, "Alarm 上午/下午");
    let hour = spin(&ui, "Alarm 小时");
    let minute = spin(&ui, "Alarm 分钟");
    assert!(period.bounds[0] < hour.bounds[0] && hour.bounds[0] < minute.bounds[0]);
    assert_eq!(period.value.as_deref(), Some("上午"));
    ui.click("Alarm 上午/下午").unwrap();
    ui.key("ArrowUp").unwrap();
    assert_eq!(ui.view().value, time(19, 30));
    assert_eq!(spin(&ui, "Alarm 上午/下午").value.as_deref(), Some("下午"));
    ui.key("上").unwrap();
    assert_eq!(ui.view().value, time(7, 30));
    ui.key("p").unwrap();
    assert_eq!(ui.view().value, time(19, 30));
    ui.key("ArrowRight").unwrap();
    assert_eq!(ui.snapshot().focus, Some(hour.id));
    for _ in 0..7 {
        ui.key("ArrowDown").unwrap();
    }
    assert_eq!(ui.view().value, time(12, 30));
    assert_eq!(spin(&ui, "Alarm 小时").numeric_value, Some(12.));
    ui.key("ArrowDown").unwrap();
    assert_eq!(ui.view().value, time(23, 30));
}

#[test]
fn accessibility_steps_wrap_hours_minutes_and_day_periods_on_the_addressed_segment() {
    use plico_renderer::{FrameSource, SemanticAction, TextContext};
    use plico_runtime::Source;
    for (twelve, start, steps) in [
        (
            false,
            time(23, 59),
            [
                ("Alarm minutes", true, time(23, 0)),
                ("Alarm hours", true, time(0, 0)),
                ("Alarm minutes", false, time(0, 59)),
                ("Alarm hours", false, time(23, 59)),
            ],
        ),
        (
            true,
            time(12, 30),
            [
                ("Alarm 小时", true, time(13, 30)),
                ("Alarm 小时", false, time(12, 30)),
                ("Alarm 上午/下午", true, time(0, 30)),
                ("Alarm 上午/下午", false, time(12, 30)),
            ],
        ),
    ] {
        let mut source = Source::new(Clock {
            value: start,
            changes: 0,
            twelve,
        });
        let mut text = TextContext::new();
        source.build_frame(&mut text, 320, 160);
        for (index, (label, increment, expected)) in steps.into_iter().enumerate() {
            let target = source
                .semantics()
                .node_by_role(SemanticRole::SpinButton, label, None)
                .unwrap()
                .id;
            let action = if increment {
                SemanticAction::Increment { target }
            } else {
                SemanticAction::Decrement { target }
            };
            assert!(source.handle_semantic_action(action));
            source.build_frame(&mut text, 320, 160);
            assert_eq!(source.view().value, expected, "{label}");
            assert_eq!(source.semantics().focus, Some(target));
            assert_eq!(source.view().changes, index + 1);
        }
    }
}

#[test]
fn absolute_and_relative_edits_keep_their_order_before_the_next_frame() {
    use plico_renderer::{FrameSource, SemanticAction, TextContext};
    use plico_runtime::Source;
    let mut source = Source::new(Clock {
        value: time(1, 58),
        changes: 0,
        twelve: false,
    });
    let mut text = TextContext::new();
    source.build_frame(&mut text, 320, 160);
    let target = source
        .semantics()
        .node_by_role(SemanticRole::SpinButton, "Alarm minutes", None)
        .unwrap()
        .id;
    for action in [
        SemanticAction::Increment { target },
        SemanticAction::SetNumericValue { target, value: 0. },
        SemanticAction::Decrement { target },
    ] {
        assert!(source.handle_semantic_action(action));
    }
    source.build_frame(&mut text, 320, 160);
    assert_eq!(source.view().value, time(1, 59));
    assert_eq!(source.view().changes, 1);
}
