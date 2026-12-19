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
    assert!(!ui.view().glass.enabled);
    ui.click_toggle("Glass background");
    assert!(ui.view().glass.enabled);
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
    ui.click_button("Toggle sidebar");
    assert!(ui.view().sidebar);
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

#[test]
fn opacity_sliders_are_independent_and_disabled_when_glass_is_off() {
    let mut ui = demo();
    ui.click_button("Settings");
    ui.advance(std::time::Duration::from_millis(300));
    let adjust = |ui: &mut TreeTester<Workspace>, label: &str, fraction: f32| {
        let [x, y, right, bottom] = ui
            .semantics()
            .nodes
            .iter()
            .find(|node| node.label.as_deref() == Some(label) && node.numeric_value.is_some())
            .unwrap()
            .bounds;
        ui.click_point(x + fraction * (right - x), (y + bottom) * 0.5);
    };
    adjust(&mut ui, "Window opacity", 0.2);
    let window = ui.view().glass.window_opacity;
    assert!(window < 30.);
    assert_eq!(ui.view().glass.terminal_opacity, 45.);
    adjust(&mut ui, "Terminal opacity", 0.8);
    let settings = ui.view().glass;
    assert!(settings.terminal_opacity > 70.);
    assert_eq!(settings.window_opacity, window);
    ui.click_toggle("Glass background");
    adjust(&mut ui, "Window opacity", 0.9);
    ui.click_toggle("Glass background");
    assert_eq!(ui.view().glass, settings);
}

#[test]
fn find_searches_active_pane_and_returns_keyboard_to_shell() {
    let mut ui = demo();
    let id = ui.view().tabs[0].active;
    let terminal = ui.view().panes[&id].terminal.clone();
    terminal.borrow_mut().feed(b"\r\nabc42 abc42");
    ui.click_button("Command palette");
    ui.type_text("find in terminal");
    ui.press_key("Enter");
    ui.advance(std::time::Duration::from_millis(200));
    ui.frame();
    ui.type_text("ABC42");
    ui.frame();
    assert_eq!(ui.view().find.as_ref().unwrap().status.total, 2);
    ui.press_key("Enter");
    assert_eq!(ui.view().find.as_ref().unwrap().status.selected, Some(1));
    ui.press_key("Escape");
    ui.frame();
    assert!(ui.view().find.is_none());
    assert!(terminal.borrow_mut().take_input().is_empty());
    ui.press_key("Enter");
    assert_eq!(terminal.borrow_mut().take_input(), b"\r");
}

#[test]
fn find_shortcut_does_not_resize_or_send_keys_to_the_pty() {
    use plico::{KeyEvent, KeyPhase, Modifiers};
    use plico_desktop::testing::{Command, dispatch};
    let mut ui = demo();
    let id = ui.view().tabs[0].active;
    let terminal = ui.view().panes[&id].terminal.clone();
    let label = format!("Terminal {id}");
    let bounds = ui.find(&label).unwrap().bounds;
    let primary = if cfg!(target_os = "macos") {
        Modifiers::META
    } else {
        Modifiers::CONTROL
    };
    dispatch(
        &mut ui.source,
        &mut ui.text,
        &Command::KeyEvent {
            event: KeyEvent::logical(KeyPhase::Down, "f", primary | Modifiers::SHIFT),
        },
    )
    .unwrap();
    ui.frame();
    ui.type_text("hello");
    assert_eq!(terminal.borrow().search_query(), "hello");
    assert_eq!(ui.find(&label).unwrap().bounds, bounds);
    assert!(terminal.borrow_mut().take_input().is_empty());
    ui.click_button("Done");
    assert!(terminal.borrow().search_query().is_empty());
}

#[test]
fn tab_strip_and_sidebar_share_one_continuous_terminal_layout() {
    use std::time::Duration;
    let mut ui = demo();
    let label = format!("Terminal {}", ui.view().tabs[0].active);
    let start = ui.find(&label).unwrap();
    ui.click_button("Toggle sidebar");
    ui.advance(Duration::from_millis(90));
    let mid = ui.find(&label).unwrap();
    let width = |b: [f32; 4]| b[2] - b[0];
    assert!((width(mid.bounds) - width(start.bounds)).abs() < 0.1);
    assert!(ui.find("New session").is_some());
    ui.advance(Duration::from_millis(120));
    let near = ui.find(&label).unwrap();
    ui.advance(Duration::from_millis(40));
    let end = ui.find(&label).unwrap();
    for node in [&mid, &near, &end] {
        assert_eq!(node.id, start.id);
    }
    assert!(width(end.bounds) > width(start.bounds));
    assert!(start.bounds[0] > mid.bounds[0] && mid.bounds[0] > end.bounds[0]);
    assert!(start.bounds[1] < mid.bounds[1] && mid.bounds[1] < end.bounds[1]);
    assert!((end.bounds[1] - start.bounds[1] - 46.).abs() < 0.1);
    assert!((near.bounds[1] - end.bounds[1]).abs() < 1.);
    ui.click_button("Toggle sidebar");
    ui.advance(Duration::from_millis(90));
    let opening = ui.find(&label).unwrap();
    assert!(opening.bounds[1] < end.bounds[1] && opening.bounds[1] > start.bounds[1]);
    ui.advance(Duration::from_millis(180));
    assert_eq!(ui.find(&label).unwrap().bounds, start.bounds);
}
