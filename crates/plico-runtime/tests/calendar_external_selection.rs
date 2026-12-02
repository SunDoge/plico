use plico::{CalendarState, WeekStart, prelude::*};
use plico_runtime::{HostView, testing::Tester};

struct Booking(CalendarState);

impl HostView for Booking {
    fn show(&mut self, cx: &mut UiContext) {
        calendar_browse(cx, &mut self.0, WeekStart::Monday, None);
    }
}

#[test]
fn browsing_follows_external_selection_but_preserves_explicit_month_navigation() {
    let jan = CalendarDate::new(2026, 1, 31).unwrap();
    let mar = CalendarDate::new(2026, 3, 17).unwrap();
    let apr = CalendarDate::new(2026, 4, 1).unwrap();
    let mut ui = Tester::new(
        Booking(CalendarState::new(jan).with_selected(jan)),
        400,
        350,
    )
    .unwrap();
    ui.key("Tab").unwrap();
    ui.key("PageDown").unwrap();
    assert_eq!(ui.view().0.selected(), Some(jan));
    ui.update_view(|v| v.0.select(mar)).unwrap();
    assert_eq!(ui.view().0.month(), mar.first_of_month());
    ui.key("ArrowRight").unwrap();
    ui.key("Enter").unwrap();
    assert_eq!(ui.view().0.selected().unwrap().day(), 18);
    ui.update_view(|v| {
        v.0.select(jan);
        v.0.set_month(apr);
    })
    .unwrap();
    assert_eq!(ui.view().0.month(), apr);
    ui.key("Enter").unwrap();
    assert_eq!(ui.view().0.selected(), Some(apr));
}
