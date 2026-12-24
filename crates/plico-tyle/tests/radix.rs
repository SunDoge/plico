#![cfg(feature = "packages")]
#[path = "../examples/radix/demo.rs"]
mod demo;
use plico_tree::{Size, TreeTester};
#[test]
fn save_and_close_dialog() {
    let mut tester = page();
    tester.click("Save");
    assert!(tester.view().state().saved);
    tester.click("Close");
    assert!(!tester.view().state().saved);
}

fn page() -> TreeTester<plico_tyle::ScriptView<demo::Settings>> {
    TreeTester::with_viewport(demo::view().unwrap(), Size::new(680., 720.))
}

#[test]
fn inputs_and_conditional_content() {
    let mut ui = page();
    ui.click_toggle("Automatic backups");
    assert!(ui.view().state().sync);
    assert!(ui.find("Backup interval").is_some());
    ui.click_toggle("Send a weekly activity summary");
    assert!(ui.view().state().alerts);
    ui.focus_input("Display name");
    ui.type_text("Alex");
    ui.dispatch_event(plico_renderer::UiEvent::ime_commit("林"));
    assert_eq!(ui.view().state().name, "Alex林");
    ui.click("Reset");
    assert!(ui.view().state().confirm);
    ui.click("Reset all");
    assert!(!ui.view().state().sync);
    assert!(ui.view().state().name.is_empty());
    assert!(ui.view().error().is_none());
}

#[test]
fn selection_slider_and_disclosure() {
    let mut ui = page();
    ui.click("Privacy");
    assert_eq!(ui.view().state().page, 1);
    ui.click("My team");
    assert_eq!(ui.view().state().audience, 1);
    ui.click("7 days");
    assert_eq!(ui.view().state().retention, 1);
    ui.click("What is recorded?");
    assert!(ui.view().state().expanded);
    ui.set_slider_value("Activity detail", 2.);
    assert_eq!(ui.view().state().level, 2.);
    assert!(ui.has_text("Include sign-ins and device changes"));
}

#[test]
fn dismiss_scopes_with_escape() {
    let mut ui = page();
    ui.click("Help");
    assert!(ui.view().state().info);
    assert!(ui.has_text("Workspace settings"));
    ui.press_key("Escape");
    assert!(!ui.view().state().info);
    ui.click("Save");
    ui.press_key("Escape");
    assert!(!ui.view().state().saved);
}

#[cfg(feature = "bytecode")]
#[test]
fn packaged_settings_run_without_source() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let built = plico_tyle::build_package::<demo::Settings>(
        &root,
        "tyle/examples/settings",
        &["view", "update"],
    )
    .unwrap();
    let (module, controls) = built.package().load().unwrap();
    let view =
        plico_tyle::ScriptView::from_module(module, demo::Settings::default(), controls).unwrap();
    let mut ui = TreeTester::with_viewport(view, Size::new(680., 720.));
    ui.click("Save");
    ui.click("Close");
    ui.click_toggle("Automatic backups");
    assert!(ui.view().state().sync);
    ui.click("Security");
    ui.click("Session details");
    assert!(ui.has_text("Verify session"));
}

#[test]
fn menu_and_select_use_native_popups_and_keyboard_navigation() {
    use plico_renderer::SemanticRole;
    let mut ui = page();
    ui.click_toggle("Automatic backups");
    let before = ui.find("Save").unwrap().bounds;
    let [x, y, right, bottom] = ui.node_bounds(SemanticRole::ComboBox, "Backup interval");
    ui.click_point((x + right) * 0.5, (y + bottom) * 0.5);
    assert!(ui.find("Weekly").is_some());
    assert_eq!(ui.find("Save").unwrap().bounds, before);
    ui.press_key("ArrowDown");
    ui.press_key("Enter");
    assert_eq!(ui.view().state().mode, 1);
    ui.click("Actions");
    ui.activate(SemanticRole::MenuItem, "Privacy");
    assert_eq!(ui.view().state().page, 1);
    assert!(ui.view().error().is_none());
}

#[cfg(feature = "bytecode")]
#[test]
fn inspect_distinguishes_available_controls_from_radix_calls() {
    let controls = demo::primitives().unwrap();
    let bytes = demo::module(&controls).unwrap().to_bytecode().unwrap();
    let module = tyle::vm::VerifiedModule::from_bytecode(&bytes).unwrap();
    let report = tyle_compiler::inspect::analyze(&module, &["view", "update"]).unwrap();
    let imports = report.host_functions;
    assert!(imports.reachable.contains("__native_range_input"));
    assert!(imports.reachable.contains("__native_text_input"));
    assert!(imports.declared.is_superset(&imports.reachable));
    let security = tyle_compiler::inspect::analyze(&module, &["security"]).unwrap();
    assert!(
        security
            .host_functions
            .reachable
            .iter()
            .all(|name| !name.starts_with("__native_"))
    );
    let update = tyle_compiler::inspect::analyze(&module, &["update"]).unwrap();
    assert!(
        update
            .host_functions
            .declared
            .contains("__native_range_input")
    );
    assert!(
        !update
            .host_functions
            .reachable
            .contains("__native_range_input")
    );
}

#[test]
fn security_controls() {
    let mut ui = page();
    ui.click("Security");
    assert!(ui.has_text("desktop-7c42"));
    assert!(ui.has_text("Ctrl"));
    assert!(!ui.has_text("Verify session"));
    ui.click("Lock when idle");
    assert!(ui.view().state().idle_lock);
    assert_eq!(
        ui.find("Lock when idle").unwrap().states.pressed,
        Some(plico_renderer::SemanticToggleState::On)
    );
    assert!(ui.find("Lock on sleep").unwrap().disabled);
    assert_eq!(
        ui.find("Session details").unwrap().states.expanded,
        Some(false)
    );
    ui.click("Session details");
    assert!(ui.has_text("Verify session"));
    assert_eq!(
        ui.find("Session details").unwrap().states.expanded,
        Some(true)
    );
    ui.click("Verify session");
    assert!(ui.has_text("Session verified"));
    ui.click("Session details");
    assert!(!ui.has_text("Session verified"));
    assert!(ui.view().error().is_none());
}

#[cfg(feature = "desktop")]
#[test]
#[ignore = "requires a GPU adapter"]
fn capture_security() {
    use plico_desktop::{CaptureOptions, CaptureSession};
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../reports/radix");
    std::fs::create_dir_all(&dir).unwrap();
    let mut ui = page();
    ui.set_reduced_motion(true);
    ui.click("Security");
    ui.click("Lock when idle");
    ui.click("Session details");
    for width in [620, 380] {
        ui.resize(width, 760);
        CaptureSession::default()
            .render(&mut ui.source, CaptureOptions::new(width, 760))
            .unwrap()
            .write_png(dir.join(format!("security-{width}.png")))
            .unwrap();
    }
}

#[test]
fn security_keyboard_and_narrow_layout() {
    use plico_renderer::{KeyEvent, KeyPhase, UiEvent};
    let mut ui = page();
    ui.resize(380, 760);
    ui.click("Security");
    let device = ui.text_bounds("This computer").unwrap();
    let session = ui.text_bounds("desktop-7c42").unwrap();
    assert!(device.y1 <= session.y0 && session.x1 <= 380.);
    ui.press_key("Tab");
    ui.press_key("Space");
    assert!(!ui.view().state().idle_lock);
    ui.dispatch_event(UiEvent::Key(KeyEvent::logical(
        KeyPhase::Up,
        "Space",
        plico::Modifiers::empty(),
    )));
    assert!(ui.view().state().idle_lock);
    ui.press_key("Tab");
    ui.press_key("Enter");
    assert!(ui.view().state().details);
    ui.press_key("Tab");
    ui.press_key("Enter");
    assert!(ui.view().state().checked_session);
    assert!(ui.view().error().is_none());
}
