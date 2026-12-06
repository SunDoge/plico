use accesskit::{NodeId, Point, TreeId};
use accesskit_consumer::{FilterResult, Tree};
use plico_renderer::platform::accessibility::{SemanticRole, SemanticText};

use super::*;
use crate::accessibility::tests::IgnoreChanges;
use crate::accessibility::{incremental_tree_update, root_update_with_offset, semantic_node};

#[test]
fn entering_and_leaving_text_editing_republishes_bounds_in_the_new_coordinate_mode() {
    let mut panel = semantic_node(1, SemanticRole::Group, None, [10., 12., 200., 90.]);
    panel.children.push(2);
    let editor = semantic_node(2, SemanticRole::TextInput, None, [16., 18., 180., 80.]);
    let initial = SemanticSnapshot {
        nodes: vec![panel, editor],
        root_children: vec![1],
        focus: Some(2),
        ..Default::default()
    };
    let mut editing = initial.clone();
    editing.input_text.insert(
        2,
        SemanticText {
            revision: SemanticText::INPUT_REVISION,
            selection: [0, 0],
            runs: Vec::new().into(),
            origin: [16., 18.],
            scale: 1.,
            custom_links: false,
            visible: Vec::new(),
        },
    );
    let complete = |snapshot: &SemanticSnapshot, initialize| {
        let mut update = root_update_with_offset(
            "Library".into(),
            300.,
            200.,
            1.5,
            [3., 5.],
            initialize,
            Some(snapshot),
        );
        if supports_relative(snapshot) {
            make_relative(&mut update);
        }
        update
    };
    let focused_bounds = |tree: &Tree| tree.state().focus().unwrap().bounding_box();
    let mut tree = Tree::new(complete(&initial, true), true);
    let expected = focused_bounds(&tree);
    assert!(incremental_tree_update(&initial, &editing, 1.5, [3., 5.]).is_none());
    tree.update_and_process_changes(complete(&editing, false), &mut IgnoreChanges);
    assert_eq!(focused_bounds(&tree), expected);
    assert!(incremental_tree_update(&editing, &initial, 1.5, [3., 5.]).is_none());
    tree.update_and_process_changes(complete(&initial, false), &mut IgnoreChanges);
    assert_eq!(focused_bounds(&tree), expected);
}

#[test]
fn focus_update_keeps_local_geometry_and_filters_unexposed_nodes() {
    let first = semantic_node(
        1,
        SemanticRole::Button,
        Some("Back".into()),
        [8., 20., 40., 44.],
    );
    let second = semantic_node(
        2,
        SemanticRole::Button,
        Some("Play".into()),
        [45., 20., 80., 44.],
    );
    let mut snapshot = SemanticSnapshot {
        nodes: vec![first, second],
        root_children: vec![1],
        focus: Some(1),
        ..Default::default()
    };
    let mut initial = root_update_with_offset(
        "Library".into(),
        200.,
        100.,
        1.,
        [0., 0.],
        true,
        Some(&snapshot),
    );
    make_relative(&mut initial);
    let mut tree = Tree::new(initial, true);
    let mut next = snapshot.clone();
    next.focus = None;
    let update = focus_only_update(&snapshot, &next).unwrap();
    assert!(update.nodes.is_empty());
    tree.update_and_process_changes(update, &mut IgnoreChanges);
    assert_eq!(
        tree.state().focus().unwrap().locate(),
        (ROOT_ID, TreeId::ROOT)
    );

    snapshot.focus = None;
    next.focus = Some(2);
    let update = focus_only_update(&snapshot, &next).unwrap();
    assert_eq!(update.focus, ROOT_ID);
    next.root_children.push(2);
    assert!(focus_only_update(&snapshot, &next).is_none());
    snapshot.root_children.push(2);
    next.nodes[1].bounds[2] += 1.;
    assert!(focus_only_update(&snapshot, &next).is_none());
}

#[test]
#[ignore = "manual comparison of Linux accessibility update construction"]
fn profile_relative_focus_update() {
    use std::{hint::black_box, time::Instant};

    const ROUNDS: usize = 1024;
    let previous = SemanticSnapshot {
        nodes: (1..=1024)
            .map(|id| {
                semantic_node(
                    id,
                    SemanticRole::Button,
                    Some(format!("Row {id}")),
                    [10., id as f32 * 20., 100., id as f32 * 20. + 20.],
                )
            })
            .collect(),
        root_children: (1..=1024).collect(),
        focus: Some(1),
        ..Default::default()
    };
    let mut current = previous.clone();
    current.focus = Some(800);
    let full = || {
        let mut update = root_update_with_offset(
            "Library".into(),
            200.,
            600.,
            1.5,
            [0., 0.],
            false,
            Some(&current),
        );
        make_relative(&mut update);
        update
    };
    let incremental = || focus_only_update(&previous, &current).unwrap();
    assert_eq!(full().focus, incremental().focus);
    let mut durations = [Vec::with_capacity(ROUNDS), Vec::with_capacity(ROUNDS)];
    for round in 0..ROUNDS {
        for variant in [round % 2, 1 - round % 2] {
            let start = Instant::now();
            let update = if variant == 0 { full() } else { incremental() };
            durations[variant].push(start.elapsed());
            black_box(update);
        }
    }
    durations
        .iter_mut()
        .for_each(|samples| samples.sort_unstable());
    eprintln!(
        "1,024 nodes, update construction p50 full={:.3?} focus={:.3?}",
        durations[0][ROUNDS / 2],
        durations[1][ROUNDS / 2]
    );
}

#[test]
fn moving_group_changes_its_transform_and_preserves_descendant_hit_testing() {
    let mut group = semantic_node(1, SemanticRole::Group, None, [6., 20., 110., 80.]);
    group.children.push(2);
    let button = semantic_node(
        2,
        SemanticRole::Button,
        Some("Play".into()),
        [14., 28., 52., 49.],
    );
    let mut snapshot = SemanticSnapshot {
        nodes: vec![group, button],
        root_children: vec![1],
        focus: Some(2),
        ..Default::default()
    };
    let full_update = |snapshot: &SemanticSnapshot| {
        root_update_with_offset(
            "Library".into(),
            300.,
            200.,
            1.5,
            [3., 5.],
            true,
            Some(snapshot),
        )
    };
    let mut first = full_update(&snapshot);
    make_relative(&mut first);
    for node in &mut snapshot.nodes {
        node.bounds[1] += 12.;
        node.bounds[3] += 12.;
    }
    let absolute = full_update(&snapshot);
    let mut relative = full_update(&snapshot);
    make_relative(&mut relative);

    assert_ne!(
        first.nodes[1].1.transform(),
        relative.nodes[1].1.transform()
    );
    assert!(first.nodes[2].1 == relative.nodes[2].1);
    let absolute = Tree::new(absolute, true);
    let relative = Tree::new(relative, true);
    let collect_bounds = |tree: &Tree| {
        let root = tree.state().root();
        let group = root.children().next().unwrap();
        let button = group.children().next().unwrap();
        [root, group, button].map(|node| node.bounding_box())
    };
    assert_eq!(collect_bounds(&relative), collect_bounds(&absolute));
    assert_eq!(
        relative.state().focus().unwrap().locate(),
        (NodeId(2), TreeId::ROOT)
    );
    let point = Point::new(40., 75.);
    let hit = relative
        .state()
        .root()
        .node_at_point(point, &|_| FilterResult::Include);
    assert_eq!(
        hit.map(|node| node.locate()),
        Some((NodeId(2), TreeId::ROOT))
    );
}
