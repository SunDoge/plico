use plico::{CalendarDate, CalendarState, Direction, PopoverState, WeekStart, prelude::*};
use plico_renderer::{SemanticPopup, SemanticRole};
use plico_runtime::{HostView, testing::Tester};

fn date(month: u8, day: u8) -> CalendarDate {
    CalendarDate::new(2026, month, day).unwrap()
}

struct Calendar {
    state: CalendarState,
    direction: Direction,
}
impl HostView for Calendar {
    fn show(&mut self, cx: &mut UiContext<'_>) {
        column(cx).direction(self.direction).children(|cx| {
            calendar(cx, &mut self.state, WeekStart::Monday);
            button(cx).text("After calendar");
        });
    }
}

#[test]
fn calendar_keyboard_moves_selection_and_uses_one_tab_stop() {
    let mut ui = Tester::new(
        Calendar {
            state: CalendarState::new(date(1, 31)).with_selected(date(1, 31)),
            direction: Direction::Ltr,
        },
        400,
        330,
    )
    .unwrap();
    ui.key("Tab").unwrap();
    let january = ui.get_by_role(SemanticRole::Table, "January 2026").unwrap();
    assert_eq!(ui.snapshot().focus, Some(january.id));
    let last_day = ui.get_by_role(SemanticRole::Button, "2026-01-31").unwrap();
    assert_eq!(january.active_descendant, Some(last_day.id));
    ui.key("PageDown").unwrap();
    assert_eq!(ui.view().state.selected(), Some(date(2, 28)));
    let february = ui
        .get_by_role(SemanticRole::Table, "February 2026")
        .unwrap();
    let last_day = ui.get_by_role(SemanticRole::Button, "2026-02-28").unwrap();
    assert_eq!(february.id, january.id);
    assert_eq!(february.active_descendant, Some(last_day.id));
    assert_eq!(last_day.states.selected, Some(true));
    ui.key("Home").unwrap();
    assert_eq!(ui.view().state.selected(), Some(date(2, 1)));
    ui.key("ArrowUp").unwrap();
    assert_eq!(ui.view().state.selected(), Some(date(1, 25)));
    ui.key("End").unwrap();
    assert_eq!(ui.view().state.selected(), Some(date(1, 31)));
    ui.key("Tab").unwrap();
    assert_eq!(
        ui.snapshot().focus,
        Some(ui.find("After calendar").unwrap().id)
    );
}

#[test]
fn horizontal_keys_follow_the_visual_direction_of_the_dates() {
    let mut ui = Tester::new(
        Calendar {
            state: CalendarState::new(date(1, 5)).with_selected(date(1, 5)),
            direction: Direction::Rtl,
        },
        400,
        330,
    )
    .unwrap();
    let fifth = ui.get_by_role(SemanticRole::Button, "2026-01-05").unwrap();
    let sixth = ui.get_by_role(SemanticRole::Button, "2026-01-06").unwrap();
    assert!(sixth.bounds[0] < fifth.bounds[0]);
    ui.key("Tab").unwrap();
    ui.key("ArrowLeft").unwrap();
    assert_eq!(ui.view().state.selected(), Some(date(1, 6)));
    ui.key("ArrowRight").unwrap();
    assert_eq!(ui.view().state.selected(), Some(date(1, 5)));
}

struct DateInput {
    day: CalendarDate,
    overlay: PopoverState,
}
impl HostView for DateInput {
    fn show(&mut self, cx: &mut UiContext<'_>) {
        date_input(cx, "Birthday", &mut self.day, &mut self.overlay);
    }
}

#[test]
fn date_input_browses_without_mutation_and_restores_focus_after_commit_or_escape() {
    let mut ui = Tester::new(
        DateInput {
            day: date(1, 31),
            overlay: PopoverState::default(),
        },
        480,
        420,
    )
    .unwrap();
    let trigger = ui.get_by_role(SemanticRole::Button, "Birthday").unwrap();
    assert_eq!(trigger.states.popup, Some(SemanticPopup::Dialog));
    assert_eq!(trigger.value.as_deref(), Some("2026-01-31"));
    ui.key("Tab").unwrap();
    ui.key("Enter").unwrap();
    assert!(ui.view().overlay.is_open());
    let calendar = ui.get_by_role(SemanticRole::Table, "January 2026").unwrap();
    assert_eq!(ui.snapshot().focus, Some(calendar.id));
    ui.key("PageDown").unwrap();
    assert_eq!(ui.view().day, date(1, 31));
    let day = ui.get_by_role(SemanticRole::Button, "2026-02-28").unwrap();
    assert_eq!(
        ui.get_by_role(SemanticRole::Table, "February 2026")
            .unwrap()
            .active_descendant,
        Some(day.id)
    );
    ui.key("Enter").unwrap();
    assert_eq!(ui.view().day, date(2, 28));
    assert!(!ui.view().overlay.is_open());
    assert_eq!(ui.snapshot().focus, Some(trigger.id));
    assert_eq!(
        ui.get_by_role(SemanticRole::Button, "Birthday")
            .unwrap()
            .value
            .as_deref(),
        Some("2026-02-28")
    );
    ui.key(" ").unwrap();
    ui.key("PageUp").unwrap();
    ui.key("Escape").unwrap();
    assert_eq!(ui.view().day, date(2, 28));
    assert!(!ui.view().overlay.is_open());
    assert_eq!(ui.snapshot().focus, Some(trigger.id));
}

#[test]
fn reopening_a_date_field_discards_an_unconfirmed_day_in_the_same_month() {
    let mut ui = Tester::new(
        DateInput {
            day: date(1, 10),
            overlay: PopoverState::default(),
        },
        800,
        420,
    )
    .unwrap();
    ui.click("Birthday").unwrap();
    let field = ui.find("Birthday").unwrap();
    let next = ui.find("Next month").unwrap();
    assert!(next.bounds[2] < (field.bounds[0] + field.bounds[2]) * 0.5);
    ui.key("ArrowRight").unwrap();
    ui.key("Escape").unwrap();
    ui.key("Enter").unwrap();
    let table = ui.get_by_role(SemanticRole::Table, "January 2026").unwrap();
    let selected = ui.get_by_role(SemanticRole::Button, "2026-01-10").unwrap();
    assert_eq!(table.active_descendant, Some(selected.id));
    ui.key("Enter").unwrap();
    assert_eq!(ui.view().day, date(1, 10));
}

#[test]
fn confirming_the_current_day_reports_a_choice_without_a_value_change() {
    struct Booking {
        state: CalendarState,
        choices: usize,
        changes: usize,
    }
    impl HostView for Booking {
        fn show(&mut self, cx: &mut UiContext) {
            let response = calendar_browse(cx, &mut self.state, WeekStart::Monday, None);
            self.choices += usize::from(response.day_selected());
            self.changes += usize::from(response.changed());
        }
    }
    let mut ui = Tester::new(
        Booking {
            state: CalendarState::new(date(1, 10)).with_selected(date(1, 10)),
            choices: 0,
            changes: 0,
        },
        340,
        350,
    )
    .unwrap();
    ui.key("Tab").unwrap();
    ui.key("Enter").unwrap();
    assert_eq!((ui.view().choices, ui.view().changes), (1, 0));
    ui.key("ArrowRight").unwrap();
    assert_eq!((ui.view().choices, ui.view().changes), (1, 0));
    ui.key("Enter").unwrap();
    assert_eq!((ui.view().choices, ui.view().changes), (2, 1));
}
