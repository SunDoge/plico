use std::time::Duration;

use gallery::{Page, i18n::Language, retained_gallery::RetainedGallery};
use plico_renderer::{FrameSource, SemanticAction, SemanticRole, SemanticToggleState};
use plico_tree::{Size, TreeTester};

type Driver = TreeTester<RetainedGallery>;

fn driver(page: Page, language: Language, size: Size) -> Driver {
    let mut gallery = RetainedGallery::default();
    gallery.shell.navigation.language = language;
    gallery.shell.navigation.go(page);
    TreeTester::with_viewport(gallery, size)
}

fn english(page: Page) -> Driver {
    driver(page, Language::English, Size::new(1120., 820.))
}

fn target(driver: &Driver, role: &str, label: &str) -> u64 {
    driver
        .semantics()
        .node_by_role(SemanticRole::from_name(role).unwrap(), label, None)
        .unwrap_or_else(|| panic!("missing {role} {label:?}"))
        .id
}

fn click(driver: &mut Driver, role: &str, label: &str) {
    let target = target(driver, role, label);
    assert!(
        driver
            .source
            .handle_semantic_action(SemanticAction::Click { target })
    );
    driver.frame();
}

fn focus(driver: &mut Driver, role: &str, label: &str) {
    let target = target(driver, role, label);
    assert!(
        driver
            .source
            .handle_semantic_action(SemanticAction::Focus { target })
    );
    driver.frame();
}

#[test]
fn charts_are_interactive_on_the_gallery_page() {
    let mut d = english(Page::Charts);
    let jan = d
        .semantics()
        .node_by_role(SemanticRole::Button, "Jan", None)
        .unwrap()
        .clone();
    assert!(jan.bounds[2] - jan.bounds[0] > 8.);
    assert!(jan.bounds[3] - jan.bounds[1] > 16.);
    assert_eq!(jan.described_by.len(), 1);
    let [left, top, right, bottom] = jan.bounds;
    d.click_point((left + right) / 2., (top + bottom) / 2.);
    assert!(d.semantics().exposed_nodes().iter().any(|node| {
        node.role == SemanticRole::Label
            && node
                .label
                .as_deref()
                .is_some_and(|label| label.starts_with("Jan: $"))
    }));

    focus(&mut d, "group", "Live samples");
    d.press_key("End");
    let snapshot = d.semantics();
    let chart = snapshot
        .node_by_role(SemanticRole::Group, "Live samples", None)
        .unwrap();
    assert!(chart.value.as_deref().unwrap().starts_with("0 s ago"));
    d.press_key("Escape");
    assert!(
        d.semantics()
            .node_by_role(SemanticRole::Group, "Live samples", None)
            .unwrap()
            .value
            .is_none()
    );

    click(&mut d, "radio", "Shares");
    assert!(
        d.semantics()
            .node_by_role(SemanticRole::Label, "100%", Some(1))
            .is_some()
    );
}
#[test]
fn table_selection_survives_sort_filter_navigation_and_empty_results() {
    let mut d = english(Page::DataTable);
    let snapshot = d.semantics();
    let header = snapshot
        .node_by_role(SemanticRole::Button, "Owner", None)
        .unwrap();
    let cell = snapshot
        .node_by_role(SemanticRole::Label, "Mina", Some(0))
        .unwrap();
    assert!(
        (header.bounds[0] - cell.bounds[0]).abs() < 0.5,
        "headers and rows share tracks"
    );
    let id = d
        .semantics()
        .node_by_role(SemanticRole::CheckBox, "Router", None)
        .unwrap()
        .id;
    click(&mut d, "checkbox", "Router");
    click(&mut d, "button", "Project");
    let snapshot = d.semantics();
    let item = snapshot
        .node_by_role(SemanticRole::CheckBox, "Router", None)
        .unwrap();
    assert_eq!(item.id, id, "sorting must retain the same row");
    assert_eq!(item.states.checked, Some(SemanticToggleState::On));
    focus(&mut d, "textbox", "Filter projects");
    d.type_text("Arun");
    assert!(
        d.semantics()
            .node_by_role(SemanticRole::CheckBox, "Router", None)
            .is_none()
    );
    click(&mut d, "checkbox", "Select visible");
    click(&mut d, "button", "Clear filter");
    assert_eq!(
        d.semantics()
            .node_by_role(SemanticRole::CheckBox, "Router", None)
            .unwrap()
            .states
            .checked,
        Some(SemanticToggleState::On)
    );
    assert!(
        d.semantics()
            .node_by_role(SemanticRole::Label, "3 selected", None)
            .is_some()
    );
    click(&mut d, "treeitem", "Layout");
    d.press_key("BrowserBack");
    assert!(
        d.semantics()
            .node_by_role(SemanticRole::Label, "3 selected", None)
            .is_some()
    );
    focus(&mut d, "textbox", "Filter projects");
    d.type_text("does not exist");
    assert!(
        d.semantics()
            .node_by_role(SemanticRole::Label, "No matching projects", None)
            .is_some()
    );
    click(&mut d, "button", "Clear filter");
    click(&mut d, "button", "Clear selection");
    assert_eq!(
        d.semantics()
            .node_by_role(SemanticRole::CheckBox, "Router", None)
            .unwrap()
            .states
            .checked,
        Some(SemanticToggleState::Off)
    );
}
#[test]
fn tree_scopes_keep_independent_selection_and_restore_after_navigation() {
    let mut d = english(Page::TreeView);
    click(&mut d, "button", "Collapse crates");
    assert!(
        d.semantics()
            .node_by_role(SemanticRole::Button, "plico", None)
            .is_none()
    );
    click(&mut d, "button", "Expand crates");
    assert!(
        d.semantics()
            .node_by_role(SemanticRole::Button, "plico", None)
            .unwrap()
            .states
            .selected
            == Some(true)
    );
    focus(&mut d, "button", "Expand apps");
    d.press_key("Enter");
    click(&mut d, "button", "gallery");
    click(&mut d, "button", "Background worker");
    assert!(
        d.semantics()
            .node_by_role(SemanticRole::Button, "gallery", None)
            .unwrap()
            .states
            .selected
            == Some(true)
    );
    assert!(
        d.semantics()
            .node_by_role(SemanticRole::Button, "Background worker", None)
            .unwrap()
            .states
            .selected
            == Some(true)
    );
    assert!(
        d.semantics()
            .node_by_role(SemanticRole::Button, "target (ignored)", None)
            .unwrap()
            .disabled
    );
    click(&mut d, "treeitem", "Layout");
    d.press_key("BrowserBack");
    assert!(
        d.semantics()
            .node_by_role(SemanticRole::Button, "gallery", None)
            .unwrap()
            .states
            .selected
            == Some(true)
    );
    assert!(
        d.semantics()
            .node_by_role(SemanticRole::Button, "Background worker", None)
            .unwrap()
            .states
            .selected
            == Some(true)
    );
}

#[test]
fn chinese_status_filter_and_select_visible_use_the_same_rows() {
    let mut d = driver(Page::DataTable, Language::Chinese, Size::new(640., 740.));
    focus(&mut d, "textbox", "筛选项目");
    d.type_text("审核中");
    assert!(
        d.semantics()
            .node_by_role(SemanticRole::CheckBox, "Resource cache", None)
            .is_some()
    );
    assert!(
        d.semantics()
            .node_by_role(SemanticRole::CheckBox, "Router", None)
            .is_none()
    );
    click(&mut d, "checkbox", "选择当前结果");
    click(&mut d, "button", "清除筛选");
    assert!(
        d.semantics()
            .node_by_role(SemanticRole::Label, "2 项已选", None)
            .is_some()
    );
}

#[test]
fn virtual_list_demo_animates_the_rows_after_a_pointer_click() {
    let mut d = english(Page::Lists);
    let row_y = |d: &Driver, label: &str| d.find(label).unwrap().bounds[1];
    let second = row_y(&d, "Record 00002");
    let third = row_y(&d, "Record 00003");

    let action = d.find("Swap rows 2 and 3").unwrap();
    let [left, top, right, bottom] = action.bounds;
    d.click_point((left + right) / 2., (top + bottom) / 2.);
    assert!((row_y(&d, "Record 00002") - second).abs() < 0.6);
    d.advance(Duration::from_millis(80));
    let moving = row_y(&d, "Record 00002");
    assert!(second < moving && moving < third);
    assert!(d.settle_for(120, Duration::from_millis(16)));
    assert!((row_y(&d, "Record 00002") - third).abs() < 0.6);
    assert!((row_y(&d, "Record 00003") - second).abs() < 0.6);
}

#[test]
fn gallery_routes_fit_minimum_and_regular_windows_with_large_text() {
    fn check(
        tree: &plico_tree::Tree,
        id: plico_tree::NodeId,
        clip: Option<plico::drawing::Rect>,
        size: Size,
        page: Page,
    ) {
        let widget = tree.mounted_widget(id).unwrap();
        let clip = if widget.is_overlay() { None } else { clip };
        let Some(rect) = tree.rect_of(id) else { return };
        assert!(rect.is_finite(), "{id:?}: invalid layout {rect:?}");
        let visible = clip.map_or(rect, |clip| clip.intersect(rect));
        if visible.width() > 0. && visible.height() > 0. {
            assert!(
                visible.x0 >= -0.5
                    && visible.y0 >= -0.5
                    && visible.x1 <= f64::from(size.width) + 0.5
                    && visible.y1 <= f64::from(size.height) + 0.5,
                "{page:?} {id:?}: {visible:?} escaped {size:?}"
            );
        }
        let child_clip = if widget.clips_children() {
            Some(visible)
        } else {
            clip
        };
        for child in tree.mounted_children(id) {
            check(tree, child, child_clip, size, page);
        }
    }

    for width in [640., 920., 1120.] {
        for (page, control) in [
            (Page::Workspace, "Save changes"),
            (Page::Layout, "Animate layout"),
            (Page::Controls, "Increment"),
            (Page::Motion, "Motion studies"),
            (Page::Lists, "Swap rows 2 and 3"),
            (Page::DataTable, "Filter projects"),
            (Page::TreeView, "Expand all"),
        ] {
            let size = Size::new(width, 740.);
            let mut gallery = RetainedGallery::default();
            gallery.shell.large = true;
            gallery.shell.navigation.go(page);
            let tester = TreeTester::with_viewport(gallery, size);
            assert!(
                tester.find(control).is_some(),
                "{page:?}: missing {control}"
            );
            let tree = &tester.source.tree;
            check(tree, tree.root(), None, size, page);
        }
    }
}
