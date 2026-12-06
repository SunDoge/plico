use super::*;
use crate::platform::accessibility::SemanticNode;
use SemanticRole::{Alert, Dialog, Group, Label, Link, Log, Status};

fn node(id: u64, role: SemanticRole, label: &str, children: &[u64]) -> SemanticNode {
    SemanticNode {
        id,
        role,
        label: Some(label.into()),
        value: None,
        numeric_value: None,
        min_numeric_value: None,
        max_numeric_value: None,
        numeric_value_step: None,
        bounds: [0.; 4],
        children: children.to_vec(),
        controls: vec![],
        described_by: vec![],
        relations: None,
        active_descendant: None,
        disabled: false,
        states: Default::default(),
    }
}

fn tree(roots: &[u64], nodes: Vec<SemanticNode>) -> SemanticSnapshot {
    SemanticSnapshot {
        root_children: roots.into(),
        nodes,
        ..Default::default()
    }
}

#[test]
fn logs_announce_new_branches_in_reading_order_and_skip_text_runs_and_edits() {
    let mut tracker = LiveRegions::default();
    let mut snapshot = tree(
        &[1],
        vec![node(1, Log, "Chat", &[2]), node(2, Label, "First", &[])],
    );
    assert_eq!(tracker.update(&snapshot), LiveAnnouncements::default());
    snapshot.nodes[0].children.extend([4, 6]);
    snapshot.nodes[1].label = Some("edited".into());
    // Storage order differs from the accessibility tree order.
    snapshot.nodes.extend([
        node(8, Link, "details", &[]),
        node(5, Label, "Read details", &[8]),
        node(7, Label, "Pat:", &[]),
        node(6, Label, "Bye", &[]),
        node(4, Group, "Message", &[7, 5]),
    ]);
    assert_eq!(tracker.update(&snapshot).polite, ["Pat: Read details Bye"]);
    assert_eq!(tracker.update(&snapshot), LiveAnnouncements::default());
    snapshot.nodes[0].children.clear();
    assert_eq!(tracker.update(&snapshot), LiveAnnouncements::default());
    snapshot.nodes[0].children.push(6);
    assert_eq!(tracker.update(&snapshot).polite, ["Bye"]);
    tracker.update(&SemanticSnapshot::default());
    assert_eq!(tracker.update(&snapshot), LiveAnnouncements::default());
}

#[test]
fn alerts_follow_text_and_statuses_follow_stable_ids() {
    let mut tracker = LiveRegions::default();
    tracker.update(&SemanticSnapshot::default());
    let mut snapshot = tree(
        &[1, 2, 3],
        vec![
            node(1, Alert, "Failed", &[]),
            node(2, Alert, "Failed", &[]),
            node(3, Status, "Selection", &[4, 5]),
            node(4, Label, "3", &[]),
            node(5, Label, "rows selected", &[]),
        ],
    );
    let first = tracker.update(&snapshot);
    assert_eq!(first.assertive, ["Failed"]);
    assert!(first.polite.is_empty());
    snapshot.nodes[0].id = 9;
    snapshot.root_children[0] = 9;
    snapshot.nodes[3].label = Some("4".into());
    let changed = tracker.update(&snapshot);
    assert_eq!(changed.polite, ["4 rows selected"]);
    assert!(changed.assertive.is_empty());
    snapshot.nodes[0].label = Some("Offline".into());
    assert_eq!(tracker.update(&snapshot).assertive, ["Offline"]);
    snapshot.root_children.clear();
    tracker.update(&snapshot);
    snapshot.root_children.extend([9, 3]);
    let remounted = tracker.update(&snapshot);
    assert!(remounted.polite.is_empty());
    assert_eq!(remounted.assertive, ["Offline"]);
    snapshot.nodes[2].children.clear();
    snapshot.nodes[2].label = None;
    assert_eq!(tracker.update(&snapshot), LiveAnnouncements::default());
    snapshot.nodes[2].label = Some("Ready".into());
    assert_eq!(tracker.update(&snapshot).polite, ["Ready"]);
}

#[test]
fn nested_logs_group_separately_and_nested_statuses_belong_to_their_region() {
    let mut tracker = LiveRegions::default();
    let mut snapshot = tree(
        &[1, 9],
        vec![
            node(1, Log, "", &[2, 3, 4]),
            node(2, Status, "Waiting", &[]),
            node(3, Alert, "", &[5]),
            node(4, Log, "Inner", &[]),
            node(5, Status, "Disconnected", &[]),
            node(9, Status, "", &[10]),
            node(10, Status, "Idle", &[]),
        ],
    );
    assert_eq!(tracker.update(&snapshot), LiveAnnouncements::default());
    snapshot.nodes[0].children.push(6);
    snapshot.nodes[1].label = Some("Updated existing log row".into());
    snapshot.nodes[3].children.push(7);
    snapshot.nodes[4].label = Some("Reconnecting".into());
    snapshot.nodes[6].label = Some("Online".into());
    snapshot.nodes.extend([
        node(6, Status, "Top log row", &[]),
        node(7, Label, "Inner log row", &[]),
    ]);
    let changes = tracker.update(&snapshot);
    assert_eq!(changes.polite, ["Inner log row", "Top log row", "Online"]);
    assert_eq!(changes.assertive, ["Reconnecting"]);
}

#[test]
fn modal_uses_only_exposed_roots_and_restored_content_follows_mount_rules() {
    let mut tracker = LiveRegions::default();
    let mut snapshot = tree(
        &[1, 2, 3, 4],
        vec![
            node(1, Log, "", &[]),
            node(2, Status, "Ready", &[]),
            node(3, Alert, "Old warning", &[]),
            node(4, Dialog, "", &[5]),
            node(5, Status, "0 selected", &[]),
        ],
    );
    assert_eq!(tracker.update(&snapshot), LiveAnnouncements::default());
    snapshot.modal_root = Some(4);
    snapshot.nodes[0].children.push(6);
    snapshot.nodes[1].label = Some("Background change".into());
    snapshot.nodes[2].label = Some("New warning".into());
    snapshot.nodes[4].label = Some("1 selected".into());
    snapshot.nodes.push(node(6, Label, "New row", &[]));
    let modal = tracker.update(&snapshot);
    assert_eq!(modal.polite, ["1 selected"]);
    assert!(modal.assertive.is_empty());
    snapshot.modal_root = None;
    let restored = tracker.update(&snapshot);
    assert!(restored.polite.is_empty());
    assert_eq!(restored.assertive, ["New warning"]);
}

#[test]
fn shared_identity_skips_repeat_publications_and_direct_updates_invalidate_it() {
    let mut tracker = LiveRegions::default();
    let shared = Arc::new(tree(&[1], vec![node(1, Status, "One", &[])]));
    let mut other = (*shared).clone();
    other.nodes[0].label = Some("Two".into());
    assert_eq!(tracker.update_shared(&shared), LiveAnnouncements::default());
    assert_eq!(
        tracker.update_shared(&shared.clone()),
        LiveAnnouncements::default()
    );
    assert_eq!(tracker.update(&other).polite, ["Two"]);
    assert_eq!(tracker.update_shared(&shared).polite, ["One"]);
    assert_eq!(tracker.update_shared(&Arc::new(other)).polite, ["Two"]);
}

#[test]
fn repeated_log_children_are_read_once_even_with_a_back_link() {
    let mut tracker = LiveRegions::default();
    let mut snapshot = tree(&[1], vec![node(1, Log, "Queue", &[])]);
    assert_eq!(tracker.update(&snapshot), LiveAnnouncements::default());
    snapshot.nodes[0].children.extend([2, 2, 99]);
    snapshot.nodes.push(node(2, Group, "", &[1, 3]));
    snapshot.nodes.push(node(3, Label, "Ready", &[]));
    assert_eq!(tracker.update(&snapshot).polite, ["Ready"]);
    assert_eq!(tracker.update(&snapshot), LiveAnnouncements::default());
}

#[test]
#[ignore = "manual CPU benchmark of live-region updates on an active page"]
fn profile_live_regions_on_large_page() {
    use std::{hint::black_box, time::Instant};

    const FRAMES: usize = 2048;
    let children: Vec<_> = (2..642).collect();
    let mut nodes = vec![node(1, Group, "", &children)];
    nodes.extend(children.iter().map(|&id| node(id, Label, "Row", &[])));
    nodes.push(node(642, Status, "Ready", &[]));
    let mut snapshot = tree(&[1, 642], nodes);
    let mut tracker = LiveRegions::default();
    assert_eq!(tracker.update(&snapshot), LiveAnnouncements::default());
    let mut elapsed = Vec::with_capacity(FRAMES);
    for frame in 0..FRAMES {
        let status = if frame % 2 == 0 { "Playing" } else { "Paused" };
        snapshot.nodes.last_mut().unwrap().label = Some(status.into());
        let start = Instant::now();
        let messages = tracker.update(black_box(&snapshot));
        elapsed.push(start.elapsed());
        assert_eq!(messages.polite, [status]);
    }
    elapsed.sort_unstable();
    eprintln!(
        "{} nodes, {FRAMES} frames, live regions p50={:.3?}, p95={:.3?}",
        snapshot.nodes.len(),
        elapsed[FRAMES / 2],
        elapsed[FRAMES * 95 / 100],
    );
}
