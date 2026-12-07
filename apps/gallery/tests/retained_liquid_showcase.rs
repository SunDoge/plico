use std::time::Duration;

use gallery::{Page, retained_gallery::RetainedGallery};
use plico_renderer::{FrameSource, SemanticAction, SemanticRole};
use plico_tree::{Size, TreeTester};

fn gallery(page: Page) -> TreeTester<RetainedGallery> {
    let mut view = RetainedGallery::default();
    view.shell.navigation.go(page);
    TreeTester::with_viewport(view, Size::new(1920., 1750.))
}

fn activate(ui: &mut TreeTester<RetainedGallery>, role: SemanticRole, label: &str) {
    let node = ui.semantics().node_by_role(role, label, None).unwrap().id;
    assert!(
        ui.source
            .handle_semantic_action(SemanticAction::Click { target: node })
    );
    ui.frame();
}

#[test]
fn large_exhibition_mounts_original_specimens() {
    let mut ui = gallery(Page::LiquidGlass);
    assert!(ui.has_text("Glass that bends the page."));
    assert!(ui.has_text("Istanbul"));
    activate(&mut ui, SemanticRole::Button, "Play");
    assert!(ui.find("Pause").is_some());
    activate(&mut ui, SemanticRole::Button, "Deploy to production");
    assert!(ui.find("Deploying").is_some());
    ui.advance(Duration::from_millis(1400));
    assert!(ui.find("Deployed").is_some());
}

#[test]
fn compact_exhibition_replays_overlays_without_moving_keyboard_focus() {
    let mut ui = gallery(Page::LiquidGlassShowcase);
    assert!(ui.has_text("Liquid Glass Showcase"));
    assert!(ui.has_text("Cloth Photo"));
    ui.click_toggle("Autoplay animations");
    let focused = ui.source.focused();
    ui.advance(Duration::from_millis(320));
    assert!(ui.find("Deploying").is_some());
    assert_eq!(ui.source.focused(), focused);
    let semantics = ui.semantics();
    assert!(
        semantics
            .node_by_role(SemanticRole::ListBox, "Delivery", None)
            .is_some()
    );
    assert!(
        semantics
            .node_by_role(SemanticRole::Menu, "Options", None)
            .is_some()
    );
    assert!(
        semantics
            .node_by_role(SemanticRole::Menu, "More", None)
            .is_some()
    );
    assert!(
        semantics
            .node_by_role(SemanticRole::Dialog, "Remind me", None)
            .is_some()
    );
    ui.advance(Duration::from_millis(1500));
    assert!(ui.find("Deployed").is_some());
    ui.advance(Duration::from_millis(1500));
    assert!(
        ui.semantics()
            .node_by_role(SemanticRole::ListBox, "Delivery", None)
            .is_none()
    );
}

#[test]
fn delivery_selection_commits_and_reminder_selection_closes_its_portal() {
    let mut ui = gallery(Page::LiquidGlassShowcase);
    activate(&mut ui, SemanticRole::ComboBox, "Delivery");
    activate(&mut ui, SemanticRole::Option, "Express");
    let semantics = ui.semantics();
    let delivery = semantics
        .node_by_role(SemanticRole::ComboBox, "Delivery", None)
        .unwrap();
    assert_eq!(delivery.value.as_deref(), Some("Express"));
    activate(&mut ui, SemanticRole::Button, "Remind me");
    activate(&mut ui, SemanticRole::Button, "Tonight at 8");
    assert!(ui.find("Tonight at 8").is_some());
    assert!(
        ui.semantics()
            .node_by_role(SemanticRole::Dialog, "Remind me", None)
            .is_none()
    );
}
