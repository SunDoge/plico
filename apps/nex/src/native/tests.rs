use super::*;
use plico_tree::{Size, TreeTester};

fn demo() -> TreeTester<Workspace> {
    TreeTester::with_viewport(Workspace::new(true, false), Size::new(1200., 800.))
}

#[test]
fn resizing_and_zooming_preserve_all_three_terminal_instances() {
    let mut ui = demo();
    let initial = ui.view().tabs[0].active;
    let terminal = ui.view().panes[&initial].terminal.clone();
    let original = ui.view().panes.len();
    ui.click_button("Zoom pane");
    assert!(ui.view().tabs[0].zoom);
    ui.resize(920, 620);
    ui.click_button("Zoom pane");
    assert!(!ui.view().tabs[0].zoom);
    ui.click_button("Split down");
    assert_eq!(ui.view().panes.len(), original + 1);
    ui.click_button("Close pane");
    assert_eq!(ui.view().panes.len(), original);
    assert!(Rc::ptr_eq(&terminal, &ui.view().panes[&initial].terminal));
}

#[test]
fn focus_follows_the_clicked_pane_and_survives_tab_switches() {
    let mut ui = demo();
    ui.click_point(940., 600.);
    let active = ui.view().tabs[0].active;
    assert_eq!(ui.view().panes[&active].title, "cargo run");
    ui.click_button("New tab");
    assert_eq!(ui.view().current, 1);
    ui.click_button("agent");
    assert_eq!(ui.view().current, 0);
    assert_eq!(ui.view().tabs[0].active, active);
    ui.click_button("Toggle sidebar");
    assert!(!ui.view().sidebar);
    ui.click_button("Toggle sidebar");
    assert!(ui.view().sidebar);
}

#[test]
fn palette_filters_then_runs_the_selected_split() {
    let mut ui = demo();
    ui.click_button("Command palette");
    ui.type_text("split");
    ui.press_key("ArrowDown");
    ui.press_key("Enter");
    assert!(ui.view().dialog.is_none());
    let Layout::Split { a, .. } = &ui.view().tabs[0].layout else {
        panic!()
    };
    assert!(matches!(**a, Layout::Split { down: true, .. }));
}

#[test]
fn closing_a_group_releases_only_its_terminals() {
    let mut app = Workspace::new(true, false);
    let n = app.panes.len();
    app.apply(Action::CloseTab(app.tabs[0].id));
    assert_eq!(app.panes.len(), n - 3);
    assert_eq!(app.tabs[0].name.as_deref(), Some("ios"));
    while app.tabs.len() > 1 {
        app.apply(Action::CloseTab(app.tabs[0].id));
    }
    app.apply(Action::CloseTab(app.tabs[0].id));
    assert_eq!(app.tabs.len(), 1);
    assert_eq!(app.panes.len(), 1);
}

#[test]
fn switching_glass_keeps_the_current_terminal_and_settings_open() {
    let mut ui = demo();
    let id = ui.view().tabs[0].active;
    let terminal = ui.view().panes[&id].terminal.clone();
    ui.click_button("Settings");
    ui.click_toggle("Glass background");
    assert!(!ui.view().glass);
    ui.click_toggle("Glass background");
    assert!(ui.view().glass);
    assert!(Rc::ptr_eq(&terminal, &ui.view().panes[&id].terminal));
}

#[test]
fn hover_reveals_inactive_pane_tools_without_stealing_focus() {
    let mut ui = demo();
    let active = ui.view().tabs[0].active;
    ui.move_pointer(940., 600.);
    let tools = |ui: &TreeTester<Workspace>| {
        ui.semantics()
            .nodes
            .iter()
            .filter(|node| {
                node.label.as_deref() == Some("Split right") && node.bounds[2] > node.bounds[0]
            })
            .count()
    };
    assert_eq!(tools(&ui), 2);
    ui.move_pointer(1170., 424.);
    assert_eq!(tools(&ui), 2);
    assert_eq!(ui.view().tabs[0].active, active);
    ui.move_pointer(90., 200.);
    assert_eq!(tools(&ui), 1);
    assert!(ui.find("Close tab").is_some());
}

#[test]
fn sidebar_slides_on_virtual_time_and_can_reverse() {
    use std::time::Duration;
    let mut ui = demo();
    let left = |ui: &TreeTester<Workspace>| ui.text_bounds("agent").unwrap().x0;
    let start = left(&ui);
    ui.click_button("Toggle sidebar");
    ui.advance(Duration::from_millis(45));
    let mid = left(&ui);
    assert!(mid < start && mid > start - 260., "{start} -> {mid}");
    ui.view_mut().apply(Action::Sidebar);
    ui.frame();
    ui.advance(Duration::from_millis(240));
    assert!((left(&ui) - start).abs() < 0.1);
}

#[test]
fn collapsed_sidebar_returns_keyboard_shortcuts_to_the_terminal() {
    let mut ui = demo();
    ui.click_button("Toggle sidebar");
    ui.advance(std::time::Duration::from_millis(260));
    assert!(ui.source.tree.focused().is_some());
}
