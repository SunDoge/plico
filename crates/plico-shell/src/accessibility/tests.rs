use super::*;

#[test]
fn multiple_input_documents_publish_ranges_and_incremental_selection() {
    use plico_renderer::platform::accessibility::{SemanticText, SemanticTextRun};
    let render = |revision| SemanticText {
        revision: SemanticText::INPUT_REVISION | revision,
        selection: [0, 0],
        runs: vec![SemanticTextRun {
            value: "a😀b".into(),
            character_lengths: vec![1, 4, 1],
            ends_line: true,
            ..Default::default()
        }]
        .into(),
        origin: [0., 0.],
        scale: 1.,
        custom_links: false,
        visible: Vec::new(),
    };
    let editor = |id| SemanticNode {
        value: Some("a😀b".into()),
        ..SemanticNode::new(
            id,
            SemanticRole::TextInput,
            Some(format!("Editor {id}")),
            [0., 0., 120., 40.],
        )
    };
    let before = SemanticSnapshot {
        nodes: vec![editor(2), editor(3)],
        root_children: vec![2, 3],
        focus: Some(2),
        input_text: [(2, render(1)), (3, render(2))].into(),
        ..Default::default()
    };
    let update = root_update("Text".into(), 200., 100., 1., true, Some(&before));
    let mut tree = accesskit_consumer::Tree::new(update, true);
    let mut after = before.clone();
    after.input_text.get_mut(&2).unwrap().selection = [2, 1];
    let update = update_stable_tree(&before, &after, 1., [0., 0.]).unwrap();
    assert_eq!(update.nodes.len(), 1);
    let range = *update.nodes[0].1.text_selection().unwrap();
    assert_eq!(
        text::selection_action(&after, 2, range),
        Some(SemanticAction::SetTextSelection {
            target: 2,
            revision: SemanticText::INPUT_REVISION | 1,
            selection: [2, 1],
        })
    );
    assert!(text::selection_action(&after, 3, range).is_none());
    tree.update_and_process_changes(update, &mut IgnoreChanges);
    let focused = tree.state().focus().unwrap();
    assert_eq!(focused.document_range().text(), "a😀b");
    assert_eq!(focused.text_selection().unwrap().text(), "😀");

    use plico_renderer::platform::accessibility::{SemanticTextGeometry, SemanticTextLayout};
    let mut positioned = after.clone();
    let geometry = |line, widths: Vec<f32>| SemanticTextGeometry {
        bounds: [0., line, widths.iter().sum(), line + 10.],
        positions: (0..widths.len()).map(|index| index as f32 * 10.).collect(),
        widths,
        right_to_left: false,
    };
    positioned
        .input_text
        .get_mut(&2)
        .unwrap()
        .visible
        .push(SemanticTextLayout {
            replaces: 0..1,
            runs: vec![
                SemanticTextRun {
                    value: "a😀".into(),
                    character_lengths: vec![1, 4],
                    ends_line: true,
                    geometry: Some(geometry(0., vec![10., 10.])),
                    ..Default::default()
                },
                SemanticTextRun {
                    start: 2,
                    value: "b".into(),
                    character_lengths: vec![1],
                    ends_line: true,
                    geometry: Some(geometry(16., vec![10.])),
                    ..Default::default()
                },
            ]
            .into(),
            offset_y: 0.,
        });
    let update = update_stable_tree(&after, &positioned, 1., [0., 0.]).unwrap();
    assert_eq!(update.nodes.len(), 3);
    tree.update_and_process_changes(update, &mut IgnoreChanges);
    let focused = tree.state().focus().unwrap();
    let second_line = focused.line_range_from_index(1).unwrap();
    assert_eq!(second_line.text(), "b");
    assert_eq!(
        focused.text_position_at_point(accesskit::Point::new(2., 18.)),
        second_line.start()
    );
}

#[test]
fn text_replacement_preserves_unicode_and_empty_values() {
    for (range, text) in [
        (TextReplacement::All, "你😀"),
        (TextReplacement::Selection, ""),
    ] {
        assert_eq!(
            text_replacement(2, range, Some(&ActionData::Value(text.into()))),
            Some(SemanticAction::ReplaceText {
                target: 2,
                range,
                text: text.into(),
            }),
        );
    }
    assert_eq!(
        text_replacement(2, TextReplacement::All, Some(&ActionData::NumericValue(1.))),
        None
    );
}

#[test]
fn initial_tree_identifies_the_plico_window() {
    let update = root_update("Gallery".into(), 800.0, 600.0, 1.0, true, None);
    assert_eq!(update.focus, ROOT_ID);
    assert_eq!(update.tree.as_ref().unwrap().root, ROOT_ID);
    assert_eq!(
        update.tree.as_ref().unwrap().toolkit_name.as_deref(),
        Some("Plico")
    );
    assert_eq!(update.nodes[0].1.role(), Role::Window);
    assert_eq!(update.nodes[0].1.label(), Some("Gallery"));
    assert_eq!(
        update.nodes[0].1.bounds(),
        Some(Rect::new(0.0, 0.0, 800.0, 600.0))
    );
}

#[test]
fn repeated_announcements_are_new_live_nodes_and_do_not_take_focus() {
    let mut next_id = u64::MAX;
    let mut first = root_update("Gallery".into(), 200., 100., 1., true, None);
    append_announcements(
        &mut first,
        LiveAnnouncements {
            polite: vec!["Settings".into(), "Saved".into()],
            ..Default::default()
        },
        &mut next_id,
    );
    let first_id = first.nodes[1].0;
    assert_eq!(first.nodes[0].1.children().len(), 2);
    for ((_, node), label) in first.nodes.iter().skip(1).zip(["Settings", "Saved"]) {
        assert_eq!(node.live(), Some(accesskit::Live::Polite));
        assert_eq!(node.label(), Some(label));
        assert_eq!(node.value(), Some(label));
        assert!(!node.supports_action(Action::Focus));
    }
    let mut tree = accesskit_consumer::Tree::new(first, true);
    let first_live_node = tree.state().root().children().next().unwrap().id();

    let mut second = root_update("Gallery".into(), 200., 100., 1., false, None);
    append_announcements(
        &mut second,
        LiveAnnouncements {
            assertive: vec!["Settings".into()],
            ..Default::default()
        },
        &mut next_id,
    );
    assert_eq!(second.nodes[1].1.live(), Some(accesskit::Live::Assertive));
    let second_id = second.nodes[1].0;
    assert_ne!(second_id, first_id);
    assert_eq!(second.focus, ROOT_ID);
    tree.update_and_process_changes(second, &mut IgnoreChanges);
    assert!(tree.state().node_by_id(first_live_node).is_none());
    let root = tree.state().root();
    let live_node = root.children().next().unwrap();
    assert_eq!(live_node.value().as_deref(), Some("Settings"));
    let live_id = live_node.id();
    assert_eq!(tree.state().focus().unwrap().id(), root.id());

    tree.update_and_process_changes(
        root_update("Gallery".into(), 200., 100., 1., false, None),
        &mut IgnoreChanges,
    );
    assert!(tree.state().node_by_id(live_id).is_none());
}

#[test]
fn live_region_roles_reach_accesskit() {
    let snapshot = SemanticSnapshot {
        revision: 1,
        nodes: vec![
            SemanticNode {
                value: Some("complete".into()),
                ..SemanticNode::new(
                    2,
                    SemanticRole::Status,
                    Some("Saved".into()),
                    [0.0, 0.0, 100.0, 20.0],
                )
            },
            SemanticNode::new(
                3,
                SemanticRole::Alert,
                Some("Connection lost".into()),
                [0.0, 20.0, 100.0, 40.0],
            ),
        ],
        root_children: vec![2, 3],
        ..SemanticSnapshot::default()
    };
    let update = root_update("Gallery".into(), 200.0, 100.0, 1.0, true, Some(&snapshot));
    assert_eq!(update.nodes[1].1.role(), Role::Status);
    assert_eq!(update.nodes[1].1.live(), None);
    assert_eq!(update.nodes[1].1.label(), Some("Saved"));
    assert_eq!(update.nodes[1].1.value(), Some("complete"));
    let mut name_only_status = snapshot.nodes[0].clone();
    name_only_status.value = None;
    assert_eq!(
        accesskit_node_with_offset(&name_only_status, 1., [0.; 2], None).value(),
        Some("Saved")
    );
    assert_eq!(update.nodes[2].1.role(), Role::Alert);
    assert_eq!(update.nodes[2].1.label(), Some("Connection lost"));
    assert_eq!(update.nodes[2].1.live(), None);
    assert_eq!(update.nodes[2].1.value(), Some("Connection lost"));
}

#[test]
fn search_editor_exposes_its_native_role_and_keeps_focusable_text() {
    let mut input = SemanticNode {
        value: Some("invoice".into()),
        ..SemanticNode::new(
            2,
            SemanticRole::TextInput,
            Some("Search mail".into()),
            [0.; 4],
        )
    };
    assert_eq!(accesskit_node(&input, 1., None).role(), Role::TextInput);
    input.states.search = true;
    let node = accesskit_node(&input, 1., None);
    assert_eq!(node.role(), Role::SearchInput);
    assert_eq!(node.label(), Some("Search mail"));
    assert_eq!(node.value(), Some("invoice"));
    assert!(node.supports_action(Action::Focus));

    input.states.search = false;
    input.states.steppable_text = true;
    input.states.invalid = true;
    input.value = Some("9007199254740992.01".into());
    input.described_by = vec![3];
    let node = accesskit_node(&input, 1., None);
    assert_eq!(node.role(), Role::TextInput);
    assert_eq!(node.value(), Some("9007199254740992.01"));
    assert_eq!(node.invalid(), Some(accesskit::Invalid::True));
    assert_eq!(node.described_by(), &[NodeId(3)]);
    assert!(node.supports_action(Action::Increment));
    assert!(node.supports_action(Action::Decrement));
    input.disabled = true;
    assert!(!accesskit_node(&input, 1., None).supports_action(Action::Increment));
}

#[test]
fn static_label_text_reaches_the_accesskit_value() {
    let mut label = SemanticNode::new(2, SemanticRole::Label, Some("最后一行".into()), [0.; 4]);
    assert_eq!(accesskit_node(&label, 1., None).value(), Some("最后一行"));
    label.value = Some("explicit value".into());
    assert_eq!(
        accesskit_node(&label, 1., None).value(),
        Some("explicit value")
    );
    label.role = SemanticRole::Button;
    label.value = None;
    assert_eq!(accesskit_node(&label, 1., None).value(), None);
}

#[test]
fn linux_csd_offsets_semantic_bounds_but_not_the_window_root() {
    let snapshot = SemanticSnapshot {
        revision: 1,
        nodes: vec![SemanticNode::new(
            2,
            SemanticRole::Button,
            Some("Save".into()),
            [2., 3., 42., 23.],
        )],
        root_children: vec![2],
        ..SemanticSnapshot::default()
    };
    let update = root_update_with_offset(
        "Gallery".into(),
        200.,
        100.,
        2.,
        [14., 14.],
        true,
        Some(&snapshot),
    );
    assert_eq!(
        update.nodes[0].1.bounds(),
        Some(Rect::new(0., 0., 200., 100.))
    );
    assert_eq!(
        update.nodes[1].1.bounds(),
        Some(Rect::new(32., 34., 112., 74.))
    );
}

#[test]
fn interactive_grid_cells_expose_actions_but_static_cells_do_not() {
    let mut semantic = SemanticNode::new(
        2,
        SemanticRole::GridCell,
        Some("B1 6".into()),
        [0.0, 0.0, 120.0, 44.0],
    );
    for (direction, expected) in [
        (
            crate::SemanticSortDirection::Ascending,
            accesskit::SortDirection::Ascending,
        ),
        (
            crate::SemanticSortDirection::Descending,
            accesskit::SortDirection::Descending,
        ),
        (
            crate::SemanticSortDirection::Other,
            accesskit::SortDirection::Other,
        ),
    ] {
        let mut header = semantic.clone();
        header.role = SemanticRole::ColumnHeader;
        header.states.sort_direction = Some(direction);
        assert_eq!(
            accesskit_node(&header, 1.0, None).sort_direction(),
            Some(expected)
        );
        header.states.sort_direction = None;
        assert_eq!(accesskit_node(&header, 1.0, None).sort_direction(), None);
        assert!(!accesskit_node(&header, 1.0, None).supports_action(Action::Click));
        header.states.sortable_column = true;
        let interactive = accesskit_node(&header, 1.0, None);
        assert!(interactive.supports_action(Action::Click));
        assert!(interactive.supports_action(Action::Focus));
    }
    let node = accesskit_node(&semantic, 1.0, None);
    assert!(node.supports_action(Action::Click));
    assert!(node.supports_action(Action::Focus));
    semantic.disabled = true;
    let disabled = accesskit_node(&semantic, 1.0, None);
    assert!(!disabled.supports_action(Action::Click));
    assert!(!disabled.supports_action(Action::Focus));
    semantic.disabled = false;
    semantic.role = SemanticRole::Cell;
    let static_cell = accesskit_node(&semantic, 1.0, None);
    assert!(!static_cell.supports_action(Action::Click));
    assert!(!static_cell.supports_action(Action::Focus));
    let mut select_all = semantic.clone();
    select_all.role = SemanticRole::ColumnHeader;
    select_all.states.selects_all_table_cells = true;
    let command = accesskit_node(&select_all, 1., None);
    assert!(command.supports_action(Action::Click));
    assert!(command.supports_action(Action::Focus));
    assert_eq!(command.sort_direction(), None);
    semantic.states.row_index = Some(23);
    semantic.states.column_index = Some(101);
    assert_eq!(accesskit_node(&semantic, 1., None).row_index(), Some(23));
    assert_eq!(
        accesskit_node(&semantic, 1., None).column_index(),
        Some(101)
    );
    semantic.role = SemanticRole::Table;
    semantic.states.column_index = None;
    semantic.states.column_count = Some(200);
    semantic.states.row_index = None;
    semantic.states.row_count = Some(48);
    assert_eq!(accesskit_node(&semantic, 1., None).row_count(), Some(48));
    assert_eq!(
        accesskit_node(&semantic, 1., None).column_count(),
        Some(200)
    );
}

#[test]
fn interaction_states_reach_accesskit() {
    let mut semantic = SemanticNode {
        states: crate::SemanticStates {
            checked: Some(SemanticToggleState::Mixed),
            selected: Some(true),
            expanded: Some(false),
            current: Some(SemanticCurrent::Date),
            popup: Some(SemanticPopup::ListBox),
            modal: Some(true),
            ..crate::SemanticStates::default()
        },
        ..SemanticNode::new(
            2,
            SemanticRole::CheckBox,
            Some("Partial selection".into()),
            [0.0, 0.0, 100.0, 20.0],
        )
    };

    let node = accesskit_node(&semantic, 1.0, None);
    assert_eq!(node.toggled(), Some(Toggled::Mixed));
    assert_eq!(node.is_selected(), Some(true));
    assert_eq!(node.is_expanded(), Some(false));
    assert_eq!(node.aria_current(), Some(AriaCurrent::Date));
    assert_eq!(node.has_popup(), Some(HasPopup::Listbox));
    assert!(node.is_modal());

    semantic.states.read_only = true;
    let read_only = accesskit_node(&semantic, 1.0, None);
    assert!(read_only.is_read_only());
    assert_eq!(read_only.toggled(), Some(Toggled::Mixed));
    assert!(!read_only.supports_action(Action::Click));
    assert!(!read_only.supports_action(Action::Focus));

    semantic.role = SemanticRole::TextInput;
    semantic.states = crate::SemanticStates {
        multiline: true,
        read_only: true,
        text_editable: true,
        ..Default::default()
    };
    let readonly_text = accesskit_node(&semantic, 1.0, None);
    assert_eq!(readonly_text.role(), Role::MultilineTextInput);
    assert!(readonly_text.is_read_only());
    assert!(readonly_text.supports_action(Action::Focus));
    assert!(!readonly_text.supports_action(Action::SetValue));
    assert!(!readonly_text.supports_action(Action::ReplaceSelectedText));
    semantic.states.read_only = false;
    let editable_text = accesskit_node(&semantic, 1.0, None);
    assert!(editable_text.supports_action(Action::SetValue));
    assert!(editable_text.supports_action(Action::ReplaceSelectedText));
    semantic.disabled = true;
    let disabled_text = accesskit_node(&semantic, 1.0, None);
    assert!(!disabled_text.supports_action(Action::SetValue));
    assert!(!disabled_text.supports_action(Action::ReplaceSelectedText));
    semantic.disabled = false;

    semantic.role = SemanticRole::ListItem;
    semantic.states = crate::SemanticStates {
        selected: Some(true),
        set_size: Some(1_000_001),
        set_position: Some(64),
        ..Default::default()
    };
    let item = accesskit_node(&semantic, 1., None);
    assert_eq!(item.size_of_set(), Some(1_000_001));
    assert_eq!(item.position_in_set(), Some(64));
    assert!(item.supports_action(Action::Click));
    assert!(!item.supports_action(Action::Focus));

    semantic.role = SemanticRole::TreeItem;
    semantic.states.expanded = Some(false);
    semantic.states.tree_level = Some(3);
    let branch = accesskit_node(&semantic, 1., None);
    assert_eq!(branch.level(), Some(3));
    assert!(branch.supports_action(Action::Expand));
    assert!(!branch.supports_action(Action::Collapse));
    semantic.states.expanded = Some(true);
    let branch = accesskit_node(&semantic, 1., None);
    assert!(branch.supports_action(Action::Collapse));

    semantic.role = SemanticRole::List;
    semantic.states = crate::SemanticStates {
        multiselectable: true,
        focusable_collection: true,
        ..Default::default()
    };
    let list = accesskit_node(&semantic, 1., None);
    assert!(list.is_multiselectable());
    assert!(list.supports_action(Action::Focus));

    semantic.role = SemanticRole::Group;
    semantic.states = crate::SemanticStates {
        focus_target: true,
        ..Default::default()
    };
    let group = accesskit_node(&semantic, 1., None);
    assert!(group.supports_action(Action::Focus));
    assert!(!group.supports_action(Action::Click));
    semantic.disabled = true;
    assert!(!accesskit_node(&semantic, 1., None).supports_action(Action::Focus));
}

#[test]
fn numeric_range_reaches_accesskit() {
    let semantic = SemanticNode {
        value: Some("64 percent".into()),
        numeric_value: Some(64.0),
        min_numeric_value: Some(0.0),
        max_numeric_value: Some(100.0),
        ..SemanticNode::new(
            2,
            SemanticRole::ProgressBar,
            Some("Build progress".into()),
            [0.0, 0.0, 100.0, 8.0],
        )
    };

    let node = accesskit_node(&semantic, 1.0, None);
    assert_eq!(node.role(), Role::ProgressIndicator);
    assert_eq!(node.value(), Some("64 percent"));
    assert_eq!(node.numeric_value(), Some(64.0));
    assert_eq!(node.min_numeric_value(), Some(0.0));
    assert_eq!(node.max_numeric_value(), Some(100.0));
    let mut slider = semantic.clone();
    slider.role = SemanticRole::Slider;
    slider.states.slider_vertical = Some(true);
    slider.numeric_value_step = Some(0.25);
    let node = accesskit_node(&slider, 1., None);
    assert_eq!(node.orientation(), Some(accesskit::Orientation::Vertical));
    assert_eq!(node.numeric_value_step(), Some(0.25));
    assert!(node.supports_action(Action::SetValue));
    assert!(node.supports_action(Action::Increment));
    assert!(node.supports_action(Action::Decrement));
    assert!(!node.supports_action(Action::Click));
    slider.disabled = true;
    let node = accesskit_node(&slider, 1., None);
    assert!(!node.supports_action(Action::SetValue));
    assert!(!node.supports_action(Action::Increment));
}

#[test]
fn composite_widget_relations_reach_accesskit_and_filter_hidden_targets() {
    let semantic = SemanticNode {
        controls: vec![3, 9],
        described_by: vec![3, 9],
        relations: Some(Box::new(plico_renderer::SemanticRelations {
            labelled_by: Some(3),
            error_messages: vec![9, 3],
            description: Some("Check the workspace.\nUse the team name.".into()),
            keyboard_shortcut: Some("Ctrl+R".into()),
        })),
        active_descendant: Some(4),
        states: crate::SemanticStates {
            invalid: true,
            ..Default::default()
        },
        ..SemanticNode::new(
            2,
            SemanticRole::ComboBox,
            Some("Workspace".into()),
            [0.0, 0.0, 100.0, 20.0],
        )
    };

    let mut editable = semantic.clone();
    editable.states.text_editable = true;
    let editor = accesskit_node(&editable, 1., None);
    assert_eq!(editor.role(), Role::EditableComboBox);
    assert_eq!(editor.auto_complete(), Some(accesskit::AutoComplete::List));
    let node = accesskit_node(&semantic, 1.0, None);
    assert_eq!(node.controls(), &[NodeId(3), NodeId(9)]);
    assert_eq!(node.described_by(), &[NodeId(3), NodeId(9)]);
    assert_eq!(node.active_descendant(), Some(NodeId(4)));
    assert_eq!(node.labelled_by(), &[NodeId(3)]);
    assert_eq!(node.error_message(), Some(NodeId(9)));
    assert_eq!(node.keyboard_shortcut(), Some("Ctrl+R"));
    assert_eq!(
        node.description(),
        Some("Check the workspace.\nUse the team name.")
    );

    let exposed = [2, 3].into_iter().collect();
    let filtered = accesskit_node(&semantic, 1.0, Some(&exposed));
    assert_eq!(filtered.controls(), &[NodeId(3)]);
    assert_eq!(filtered.described_by(), &[NodeId(3)]);
    assert_eq!(filtered.active_descendant(), None);
    assert_eq!(filtered.error_message(), Some(NodeId(3)));
    assert_eq!(filtered.description(), node.description());
}

#[test]
fn tooltip_description_tree_updates_keep_names_and_remove_closed_links() {
    let semantic = |id, role, label: &str| {
        SemanticNode::new(id, role, Some(label.into()), [0.0, 0.0, 100.0, 20.0])
    };
    let mut snapshot = SemanticSnapshot {
        revision: 1,
        nodes: vec![
            semantic(2, SemanticRole::Button, "Invite"),
            semantic(3, SemanticRole::Tooltip, "Invite a teammate"),
        ],
        root_children: vec![2, 3],
        focus: Some(2),
        modal_root: None,
        hosted_text: None,
        input_text: Default::default(),
    };
    snapshot.nodes[0].described_by = vec![3];
    let opened = root_update("Gallery".into(), 600.0, 400.0, 2.0, true, Some(&snapshot));
    let control = &opened
        .nodes
        .iter()
        .find(|(id, _)| *id == NodeId(2))
        .unwrap()
        .1;
    assert_eq!(control.label(), Some("Invite"));
    assert_eq!(control.described_by(), &[NodeId(3)]);
    assert_eq!(opened.focus, NodeId(2));
    let hint = &opened
        .nodes
        .iter()
        .find(|(id, _)| *id == NodeId(3))
        .unwrap()
        .1;
    assert_eq!(hint.role(), Role::Tooltip);
    assert_eq!(hint.label(), Some("Invite a teammate"));
    assert!(!hint.supports_action(Action::Focus));
    snapshot.revision += 1;
    snapshot.nodes[1].label = Some("邀请团队成员 🦀".into());
    let updated = root_update("Gallery".into(), 600.0, 400.0, 2.0, false, Some(&snapshot));
    assert_eq!(
        updated
            .nodes
            .iter()
            .find(|(id, _)| *id == NodeId(3))
            .unwrap()
            .1
            .label(),
        Some("邀请团队成员 🦀")
    );
    // Even an author retaining a stale link cannot publish a missing target.
    snapshot.nodes.pop();
    snapshot.root_children.pop();
    snapshot.revision += 1;
    let closed = root_update("Gallery".into(), 600.0, 400.0, 2.0, false, Some(&snapshot));
    let control = &closed
        .nodes
        .iter()
        .find(|(id, _)| *id == NodeId(2))
        .unwrap()
        .1;
    assert_eq!(control.label(), Some("Invite"));
    assert!(control.described_by().is_empty());
    assert!(!closed.nodes.iter().any(|(id, _)| *id == NodeId(3)));
    assert_eq!(closed.focus, NodeId(2));
}

pub(super) struct IgnoreChanges;
impl accesskit_consumer::TreeChangeHandler for IgnoreChanges {
    fn node_added(&mut self, _: &accesskit_consumer::Node<'_>) {}
    fn node_updated(&mut self, _: &accesskit_consumer::Node<'_>, _: &accesskit_consumer::Node<'_>) {
    }
    fn focus_moved(
        &mut self,
        _: Option<&accesskit_consumer::Node<'_>>,
        _: Option<&accesskit_consumer::Node<'_>>,
    ) {
    }
    fn node_removed(&mut self, _: &accesskit_consumer::Node<'_>) {}
}

#[test]
fn focus_and_caption_updates_only_send_changed_nodes() {
    let nodes = (1..=1024)
        .map(|id| {
            SemanticNode::new(
                id,
                SemanticRole::Button,
                Some(format!("Row {id}")),
                [0., id as f32, 100., id as f32 + 1.],
            )
        })
        .collect();
    let before = SemanticSnapshot {
        nodes,
        root_children: (1..=1024).collect(),
        ..Default::default()
    };
    let initial = root_update("Rows".into(), 100., 600., 1., true, Some(&before));
    assert_eq!(initial.nodes.len(), 1025);
    let mut consumer = accesskit_consumer::Tree::new(initial, true);
    let mut focused = before.clone();
    focused.focus = Some(800);
    let update = update_stable_tree(&before, &focused, 1., [0.; 2]).unwrap();
    assert!(update.nodes.is_empty());
    consumer.update_and_process_changes(update, &mut IgnoreChanges);
    assert_eq!(
        consumer.state().focus().unwrap().label().as_deref(),
        Some("Row 800")
    );

    let mut edited = focused.clone();
    edited.nodes[799].label = Some("Changed".into());
    let update = update_stable_tree(&focused, &edited, 1., [0.; 2]).unwrap();
    assert_eq!(update.nodes.len(), 1);
    assert_eq!(update.nodes[0].0, NodeId(800));
    consumer.update_and_process_changes(update, &mut IgnoreChanges);
    assert_eq!(
        consumer.state().focus().unwrap().label().as_deref(),
        Some("Changed")
    );
    edited.modal_root = Some(1);
    assert!(update_stable_tree(&focused, &edited, 1., [0.; 2]).is_none());
}

#[test]
fn publication_filters_dangling_structural_ids_before_accesskit() {
    let semantic = |id, children| SemanticNode {
        children,
        ..SemanticNode::new(
            id,
            SemanticRole::Group,
            Some(format!("node {id}")),
            [0.0, 0.0, 100.0, 20.0],
        )
    };
    let stale = 4_294_967_682;
    let initial = SemanticSnapshot {
        revision: 1,
        nodes: vec![semantic(2, vec![3]), semantic(3, Vec::new())],
        root_children: vec![2],
        focus: Some(3),
        modal_root: None,
        hosted_text: None,
        input_text: Default::default(),
    };
    let mut consumer = accesskit_consumer::Tree::new(
        root_update("Plico".into(), 600.0, 400.0, 1.0, true, Some(&initial)),
        true,
    );

    let snapshot = SemanticSnapshot {
        revision: 2,
        nodes: vec![semantic(2, vec![stale])],
        root_children: vec![2, stale],
        focus: Some(stale),
        modal_root: None,
        hosted_text: None,
        input_text: Default::default(),
    };

    let update = root_update("Plico".into(), 600.0, 400.0, 1.0, false, Some(&snapshot));
    assert_eq!(update.focus, ROOT_ID);
    assert_eq!(update.nodes[0].1.children(), &[NodeId(2)]);
    assert!(update.nodes[1].1.children().is_empty());
    assert!(update.nodes.iter().all(|(id, _)| *id != NodeId(stale)));

    consumer.update_and_process_changes(update, &mut IgnoreChanges);
}

#[test]
fn structural_roles_reach_accesskit_without_becoming_generic_containers() {
    let roles = [
        (SemanticRole::Group, Role::Group),
        (SemanticRole::Dialog, Role::Dialog),
        (SemanticRole::AlertDialog, Role::AlertDialog),
        (SemanticRole::Image, Role::Image),
        (SemanticRole::RadioGroup, Role::RadioGroup),
        (SemanticRole::Region, Role::Region),
        (SemanticRole::List, Role::List),
        (SemanticRole::ListItem, Role::ListItem),
        (SemanticRole::Menu, Role::Menu),
        (SemanticRole::MenuBar, Role::MenuBar),
        (SemanticRole::MenuItem, Role::MenuItem),
        (SemanticRole::MenuItemCheckBox, Role::MenuItemCheckBox),
        (SemanticRole::MenuItemRadio, Role::MenuItemRadio),
        (SemanticRole::Tree, Role::Tree),
        (SemanticRole::TreeItem, Role::TreeItem),
        (SemanticRole::Toolbar, Role::Toolbar),
        (SemanticRole::Table, Role::Table),
        (SemanticRole::Row, Role::Row),
        (SemanticRole::Cell, Role::Cell),
        (SemanticRole::ColumnHeader, Role::ColumnHeader),
        (SemanticRole::RowHeader, Role::RowHeader),
        (SemanticRole::Separator, Role::Splitter),
        (SemanticRole::Slider, Role::Slider),
        (SemanticRole::SpinButton, Role::SpinButton),
        (SemanticRole::ProgressBar, Role::ProgressIndicator),
        (SemanticRole::Heading, Role::Heading),
        (SemanticRole::TabList, Role::TabList),
        (SemanticRole::Tab, Role::Tab),
        (SemanticRole::TabPanel, Role::TabPanel),
        (SemanticRole::Grid, Role::Grid),
        (SemanticRole::GridCell, Role::GridCell),
    ];
    for (index, (semantic, _)) in roles.iter().enumerate() {
        let node = SemanticNode::new(
            index as u64 + 2,
            *semantic,
            Some(format!("table node {index}")),
            [0.0, index as f32 * 20.0, 100.0, index as f32 * 20.0 + 20.0],
        );
        assert_eq!(accesskit_node(&node, 1.0, None).role(), roles[index].1);
    }
}

#[test]
fn modal_snapshot_exposes_only_the_modal_at_the_window_root() {
    let snapshot = SemanticSnapshot {
        revision: 1,
        nodes: vec![
            SemanticNode::new(
                2,
                SemanticRole::Button,
                Some("Background".into()),
                [0.0, 0.0, 50.0, 20.0],
            ),
            SemanticNode {
                children: vec![4],
                ..SemanticNode::new(
                    3,
                    SemanticRole::Dialog,
                    Some("Settings".into()),
                    [10.0, 10.0, 90.0, 90.0],
                )
            },
            SemanticNode::new(
                4,
                SemanticRole::Button,
                Some("Save".into()),
                [60.0, 60.0, 80.0, 75.0],
            ),
        ],
        root_children: vec![2, 3],
        focus: Some(3),
        modal_root: Some(3),
        hosted_text: None,
        input_text: Default::default(),
    };
    let update = root_update("Gallery".into(), 200.0, 200.0, 2.0, true, Some(&snapshot));
    assert_eq!(update.focus, NodeId(3));
    assert_eq!(update.nodes[0].1.children(), &[NodeId(3)]);
    assert_eq!(update.nodes.len(), 3, "background subtree must be absent");
    assert_eq!(update.nodes[1].1.role(), Role::Dialog);
    assert_eq!(update.nodes[1].1.label(), Some("Settings"));
    assert_eq!(
        update.nodes[1].1.bounds(),
        Some(Rect::new(20.0, 20.0, 180.0, 180.0))
    );
    assert!(update.nodes[2].1.supports_action(Action::Click));
    assert!(update.nodes[2].1.supports_action(Action::Focus));
    assert!(update.nodes[2].1.supports_action(Action::ScrollIntoView));
}

#[test]
fn publication_tracks_window_geometry() {
    let base = publication_geometry(800, 600, 2., [0., 0.]);
    assert_ne!(base, publication_geometry(801, 600, 2., [0., 0.]));
    assert_ne!(base, publication_geometry(800, 600, 1., [0., 0.]));
    assert_ne!(base, publication_geometry(800, 600, 2., [0., 32.]));
}
