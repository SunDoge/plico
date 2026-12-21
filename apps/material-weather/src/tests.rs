use super::*;
use plico_tree::TreeTester;

#[test]
fn destinations_share_forecast_preferences() {
    let mut ui = TreeTester::new(Weather::default());
    ui.resize(360, 740);
    ui.click("Places");
    assert_eq!(ui.view().page, 1);
    ui.click("Tokyo");
    assert_eq!((ui.view().page, ui.view().city), (0, 1));
    ui.click("Settings");
    ui.click("Dark theme");
    ui.click("Fahrenheit (°F)");
    ui.click("Today");
    assert!(ui.view().dark);
    assert_eq!(ui.view().temp(CITIES[ui.view().city].2), "66°");
}
use std::time::Duration;

fn settle(ui: &mut TreeTester<Weather>) {
    assert!(ui.settle_for(180, Duration::from_millis(16)));
}

#[test]
fn panels_stay_hidden_on_resize_and_release_focus_on_dismiss() {
    let mut ui = TreeTester::new(Weather::default());
    for (width, height) in [(320, 640), (432, 920), (920, 432)] {
        ui.resize(width, height);
        assert!(ui.find("Plico Weather").is_none());
        assert!(ui.find("Trip note").is_none());
        ui.click("Open navigation");
        settle(&mut ui);
        assert!(ui.find("Plico Weather").is_some());
        ui.press_key("Escape");
        settle(&mut ui);
        assert!(ui.find("Plico Weather").is_none());
        ui.click("Weather details");
        settle(&mut ui);
        assert!(ui.find("Trip note").is_some());
        ui.click("Done");
        settle(&mut ui);
        assert!(ui.find("Trip note").is_none());
    }
}

#[test]
fn drawer_navigates_and_dismisses() {
    let mut ui = TreeTester::new(Weather::default());
    ui.click("Open navigation");
    settle(&mut ui);
    ui.click_button("Places");
    settle(&mut ui);
    assert_eq!(ui.view().page, 1);
    assert!(ui.find("Plico Weather").is_none());
    assert!(ui.find("Search cities").is_some());
}

#[test]
fn city_search_filters_and_clears() {
    let mut ui = TreeTester::new(Weather::default());
    ui.click("Places");
    ui.focus_input("Search cities");
    ui.type_text("tok");
    assert!(ui.find("Kyoto").is_none());
    assert!(ui.find("Tokyo").is_some());
    ui.click("Clear search");
    assert!(ui.find("Kyoto").is_some());
}

#[test]
fn calendar_edits_commit_only_on_ok_and_snackbar_expires() {
    let mut ui = TreeTester::new(Weather::default());
    ui.resize(390, 840);
    ui.click("Places");
    let day = plico::CalendarDate::new(2026, 12, 25).unwrap();
    let label = plico::english().full_date(day);
    for confirm in [false, true] {
        ui.click("Trip date");
        settle(&mut ui);
        ui.click(&label);
        ui.click(if confirm { "OK" } else { "Cancel" });
        settle(&mut ui);
        assert_eq!(ui.find("Dismiss").is_some(), confirm);
        assert_eq!(ui.find("Trip date").is_none(), confirm);
    }
    ui.advance(Duration::from_secs(6));
    assert!(ui.find("Dismiss").is_none());
    assert!(ui.find("Trip date").is_some());
}

#[test]
fn tabs_menu_and_reset_dialog() {
    let mut ui = TreeTester::new(Weather::default());
    ui.click("5 days");
    assert_eq!(ui.view().tab, 1);
    ui.click("More options");
    settle(&mut ui);
    ui.click("Change theme");
    settle(&mut ui);
    assert!(ui.view().dark);
    ui.click("Settings");
    ui.click("Reset preferences");
    settle(&mut ui);
    ui.click("Reset");
    settle(&mut ui);
    assert!(!ui.view().dark);
    ui.click("Dismiss");
    assert!(ui.find("Dismiss").is_none());
}
