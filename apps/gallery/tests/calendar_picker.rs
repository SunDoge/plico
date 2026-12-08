use std::time::Duration;

use gallery::{Page, retained_gallery::RetainedGallery};
use plico::{CalendarDate, Localizer};
use plico_renderer::{FrameSource, SemanticAction, SemanticRole};
use plico_tree::{Size, TreeTester};

#[test]
fn picker_closes_on_selection_and_on_reselecting_the_same_date() {
    let mut gallery = RetainedGallery::default();
    gallery.shell.navigation.go(Page::Calendar);
    let mut tester = TreeTester::with_viewport(gallery, Size::new(1120., 820.));
    let mut label = "Pick a date".to_owned();
    let catalog = gallery::i18n::catalog(gallery::i18n::Language::English);
    let selected = CalendarDate::new(2026, 10, 15).unwrap();
    let day_label = catalog.full_date(selected);
    for _ in 0..2 {
        let trigger = tester
            .semantics()
            .node_by_role(SemanticRole::Button, &label, None)
            .unwrap()
            .id;
        assert!(
            tester
                .source
                .handle_semantic_action(SemanticAction::Click { target: trigger })
        );
        tester.frame();
        let tree = tester.semantics();
        let panel = tree
            .node_by_role(SemanticRole::Dialog, &label, None)
            .unwrap();
        let mut pending = panel.children.clone();
        let mut target = None;
        while let Some(id) = pending.pop() {
            let node = tree.nodes.iter().find(|n| n.id == id).unwrap();
            if node.role == SemanticRole::Button
                && node.label.as_deref() == Some(day_label.as_str())
            {
                target = Some(id);
                break;
            }
            pending.extend_from_slice(&node.children);
        }
        let target = target.expect("day button inside popup, not the inline calendars");
        assert!(
            tester
                .source
                .handle_semantic_action(SemanticAction::Click { target })
        );
        tester.frame();
        tester.advance(Duration::from_secs(1));
        label = catalog.date(selected);
        let tree = tester.semantics();
        assert!(
            tree.node_by_role(SemanticRole::Button, &label, None)
                .is_some()
        );
        assert!(tree.nodes.iter().all(|n| n.role != SemanticRole::Dialog));
    }
}
