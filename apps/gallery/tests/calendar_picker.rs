#![cfg(feature = "desktop")]
use gallery::{Gallery, Page};
use plico::{CalendarDate, Localizer, Router, VirtualClock};
use plico_desktop::Source;
use plico_renderer::{FrameSource, SemanticAction, SemanticRole, TextContext};
use std::time::Duration;

#[test]
fn picker_closes_on_selection_and_on_reselecting_the_same_date() {
    let clock = VirtualClock::default();
    let mut source = Source::with_clock(
        Gallery {
            router: Router::new(Page::Calendar),
            ..Default::default()
        },
        clock.clone(),
    );
    let mut text = TextContext::new();
    source.build_frame(&mut text, 1120, 820);
    let mut label = "Pick a date".to_owned();
    let catalog = gallery::i18n::catalog(gallery::i18n::Language::English);
    let selected = CalendarDate::new(2026, 10, 15).unwrap();
    let day_label = catalog.full_date(selected);
    for _ in 0..2 {
        let trigger = source
            .semantics()
            .node_by_role(SemanticRole::Button, &label, None)
            .unwrap()
            .id;
        assert!(source.handle_semantic_action(SemanticAction::Click { target: trigger }));
        source.build_frame(&mut text, 1120, 820);
        let tree = source.semantics();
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
        assert!(source.handle_semantic_action(SemanticAction::Click { target }));
        source.build_frame(&mut text, 1120, 820);
        clock.advance(Duration::from_secs(1)).unwrap();
        source.build_frame(&mut text, 1120, 820);
        label = catalog.date(selected);
        let tree = source.semantics();
        assert!(
            tree.node_by_role(SemanticRole::Button, &label, None)
                .is_some()
        );
        assert!(tree.nodes.iter().all(|n| n.role != SemanticRole::Dialog));
    }
}
