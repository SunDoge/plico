//! Accessibility projection and semantic actions.
use super::text_semantics::{InputDocumentVersion, utf16_to_scalar};
use super::*;

fn action_step(
    node: &plico::NodeRef<'_>,
    range: plico::NumericRange,
    metrics: plico::Metrics,
) -> f64 {
    if let Some(axis) = node.style.split_axis {
        axis.step(metrics)
    } else if node.style.role == Some(plico::WidgetRole::SpinButton) {
        range.step
    } else {
        range.increment()
    }
}

impl Adapter {
    pub(crate) fn invalidate_semantics(&mut self) {
        let semantic = self.semantic.get_mut();
        semantic.epoch = semantic.epoch.wrapping_add(1);
    }

    /// Report each mounted invalid SVG variant once. Its parse result can
    /// remain cached after unmount so remounting it does not repeat the work.
    pub fn svg_diagnostics(&self) -> impl Iterator<Item = &str> {
        let mut seen = HashSet::new();
        self.nodes.values().filter_map(move |node| {
            let key = &node.paint_key;
            if key.kind != Kind::Svg {
                return None;
            }
            let source = node.text.as_ref();
            let color = svg_color(source, key.style, key.theme);
            let entry = self.svg_cache.get(source)?.get(&color)?;
            let error = entry.value.as_ref().err()?;
            seen.insert((source, color)).then_some(error.as_ref())
        })
    }
    /// Share an immutable semantic projection until the next backend commit or input event.
    pub fn semantics_shared(
        &self,
        engine: &Engine,
        revision: u64,
    ) -> Arc<plico_renderer::SemanticSnapshot> {
        let epoch = self.semantic.borrow().epoch;
        let cached = self.semantic.borrow().snapshot.clone();
        if let Some((cached_epoch, cached_revision, snapshot)) = cached
            && cached_epoch == epoch
            && cached_revision == revision
        {
            self.semantic.borrow_mut().snapshot_reuses += 1;
            return snapshot;
        }
        self.semantic.borrow_mut().builds = 0;
        self.semantic.borrow_mut().reuses = 0;
        let snapshot = Arc::new(self.build_semantics(engine, revision));
        self.semantic.borrow_mut().snapshot = Some((epoch, revision, snapshot.clone()));
        snapshot
    }
    pub(super) fn build_semantics(
        &self,
        engine: &Engine,
        revision: u64,
    ) -> plico_renderer::SemanticSnapshot {
        use plico_renderer::{
            SemanticNode, SemanticRole as Role, SemanticStates, SemanticToggleState,
        };
        // The native slot shares the geometry and duplicate resolution used
        // for browser openings. The shell only registers interactive pages
        // after accepting their placement.
        let embedded = if self.embedded_tab_stops.is_empty() {
            HashMap::new()
        } else {
            self.embedded_view_placements(engine, engine.embedded_views(), 1.)
                .into_iter()
                .filter(|(_, view)| view.interactive && self.embedded_tab_stops.contains(&view.key))
                .collect::<HashMap<_, _>>()
        };
        let mut shared_grids = Vec::new();
        let mut tree_items = Vec::new();
        let mut input_text = std::collections::BTreeMap::new();
        let select_options: Vec<_> = self
            .select_panel
            .and_then(|panel| engine.node(panel))
            .into_iter()
            .flat_map(|panel| panel.children.iter().copied())
            .filter(|&item| {
                engine
                    .node(item)
                    .is_some_and(|node| node.style.role == Some(plico::WidgetRole::Option))
            })
            .collect();
        let mut nodes: Vec<SemanticNode> = self
            .placed
            .iter()
            .filter_map(|p| {
                let e = *self.reverse.get(&p.node_id)?;
                let n = engine.node(e)?;
                if n.style.table_grid_row {
                    return None;
                }
                let mut cursor = Some(p.node_id);
                while let Some(id) = cursor {
                    if self
                        .reverse
                        .get(&id)
                        .and_then(|entity| engine.node(*entity))
                        .is_some_and(|node| node.style.semantic_hidden)
                    {
                        return None;
                    }
                    cursor = self.tree.parent(id);
                }
                if n.kind == Kind::ButtonBase
                    && n.style.role == Some(plico::WidgetRole::TreeItem)
                    && n.style.tree_depth.is_some()
                {
                    tree_items.push(e);
                }
                if n.style.role == Some(plico::WidgetRole::Table)
                    && n.style.layout.display == plico::Display::Grid
                    && n.children.iter().any(|&child| {
                        engine
                            .node(child)
                            .is_some_and(|node| node.style.table_grid_row)
                    })
                {
                    shared_grids.push(e);
                }
                let cacheable =
                    n.kind != Kind::ButtonBase && n.style.role != Some(plico::WidgetRole::ComboBox);
                let cached = cacheable
                    .then(|| self.semantic.borrow().nodes.get(&e).cloned())
                    .flatten();
                let semantic_numeric = (n.style.role != Some(plico::WidgetRole::Group))
                    .then_some(n.numeric)
                    .flatten();
                let mut semantic = if let Some(cached) = cached {
                    self.semantic.borrow_mut().reuses += 1;
                    cached
                } else {
                    self.semantic.borrow_mut().builds += 1;
                    let node = SemanticNode {
                        id: semantic_id(e),
                        role: match n.style.role {
                            Some(plico::WidgetRole::Group) => Role::Group,
                            Some(plico::WidgetRole::Image) => Role::Image,
                            Some(plico::WidgetRole::Heading) => Role::Heading,
                            Some(plico::WidgetRole::Label) => Role::Label,
                            Some(plico::WidgetRole::List) => Role::List,
                            Some(plico::WidgetRole::ListItem) => Role::ListItem,
                            Some(plico::WidgetRole::Table) => Role::Table,
                            Some(plico::WidgetRole::TableRow) => Role::Row,
                            Some(plico::WidgetRole::TableCell) => Role::Cell,
                            Some(plico::WidgetRole::TableRowHeader) => Role::RowHeader,
                            Some(plico::WidgetRole::ColumnHeader) => Role::ColumnHeader,
                            Some(plico::WidgetRole::ToggleButton) => Role::Button,
                            Some(plico::WidgetRole::CheckBox) => Role::CheckBox,
                            Some(plico::WidgetRole::Switch) => Role::Switch,
                            Some(plico::WidgetRole::ComboBox) => Role::ComboBox,
                            Some(plico::WidgetRole::ListBox) => Role::ListBox,
                            Some(plico::WidgetRole::Option) => Role::Option,
                            Some(plico::WidgetRole::Menu) => Role::Menu,
                            Some(plico::WidgetRole::MenuButton) => Role::Button,
                            Some(plico::WidgetRole::MenuItem) => Role::MenuItem,
                            Some(plico::WidgetRole::MenuItemCheckBox) => Role::MenuItemCheckBox,
                            Some(plico::WidgetRole::MenuItemRadio) => Role::MenuItemRadio,
                            Some(plico::WidgetRole::TabList) => Role::TabList,
                            Some(plico::WidgetRole::Tab) => Role::Tab,
                            Some(plico::WidgetRole::Navigation) => Role::Navigation,
                            Some(plico::WidgetRole::Link) => Role::Link,
                            Some(plico::WidgetRole::Meter) => Role::Meter,
                            Some(plico::WidgetRole::ProgressBar) => Role::ProgressBar,
                            Some(plico::WidgetRole::Status) => Role::Status,
                            Some(plico::WidgetRole::Slider) => Role::Slider,
                            Some(plico::WidgetRole::SpinButton) => Role::SpinButton,
                            Some(plico::WidgetRole::Separator) => Role::Separator,
                            Some(plico::WidgetRole::Tree) => Role::Tree,
                            Some(plico::WidgetRole::TreeItem) => Role::TreeItem,
                            Some(plico::WidgetRole::RadioGroup) => Role::RadioGroup,
                            Some(plico::WidgetRole::RadioButton) => Role::RadioButton,
                            Some(plico::WidgetRole::Toolbar) => Role::Toolbar,
                            Some(plico::WidgetRole::ColorWell) => Role::ColorWell,
                            Some(plico::WidgetRole::AlertDialog) => Role::AlertDialog,
                            None => match n.kind {
                                Kind::Button | Kind::ButtonBase => Role::Button,
                                Kind::Slider | Kind::ValueControl => Role::Slider,
                                Kind::Dialog => Role::Dialog,
                                Kind::TextInput => Role::TextInput,
                                Kind::Switch => Role::Switch,
                                Kind::Checkbox => Role::CheckBox,
                                Kind::Text => Role::Label,
                                _ => Role::Group,
                            },
                        },
                        label: engine.accessible_name(e).map(|name| name.into_owned()),
                        value: if n.kind == Kind::TextInput
                            && (n.style.role == Some(plico::WidgetRole::ComboBox)
                                || n.style.input_search)
                        {
                            engine.input(e).and_then(|(buffer, _)| buffer.text())
                        } else if n.style.role == Some(plico::WidgetRole::ComboBox) {
                            if n.kind == Kind::ButtonBase && n.semantic_label.is_some() {
                                (!n.content.is_empty()).then(|| n.content.to_owned())
                            } else {
                                n.children
                                    .iter()
                                    .filter_map(|e| engine.node(*e))
                                    .find(|n| n.kind == Kind::Text)
                                    .map(|n| n.text.to_owned())
                            }
                        } else {
                            semantic_numeric.map(|range| range.value.to_string())
                        },
                        numeric_value: semantic_numeric
                            .map(|range| range.value)
                            .or_else(|| n.style.input_numeric_range.and_then(|range| range.value)),
                        min_numeric_value: semantic_numeric
                            .map(|range| range.min)
                            .or_else(|| n.style.input_numeric_range.and_then(|range| range.min)),
                        max_numeric_value: semantic_numeric
                            .map(|range| range.max)
                            .or_else(|| n.style.input_numeric_range.and_then(|range| range.max)),
                        numeric_value_step: semantic_numeric
                            .filter(|_| matches!(n.kind, Kind::Slider | Kind::ValueControl))
                            .map(|range| action_step(&n, range, engine.theme().metrics))
                            .or_else(|| n.style.input_numeric_range.and_then(|range| range.step)),
                        bounds: p.rect,
                        children: Vec::new(),
                        controls: Vec::new(),
                        described_by: Vec::new(),
                        relations: None,
                        active_descendant: None,
                        disabled: n.style.disabled,
                        states: SemanticStates {
                            search: n.kind == Kind::TextInput && n.style.input_search,
                            steppable_text: n.kind == Kind::TextInput
                                && n.style.input_numeric_range.is_some()
                                && !n.style.input_read_only,
                            slider_vertical: semantic_numeric
                                .filter(|_| {
                                    n.kind == Kind::Slider
                                        || n.style.role == Some(plico::WidgetRole::Slider)
                                })
                                .map(|range| range.vertical),
                            invalid: n.style.input_invalid,
                            sortable_column: matches!(
                                n.style.table_column_control,
                                Some((_, plico::TableColumnControl::Header { sortable: true, .. }))
                            ),
                            selects_all_table_cells: matches!(
                                n.style.table_column_control,
                                Some((
                                    _,
                                    plico::TableColumnControl::Header {
                                        select_all: true,
                                        ..
                                    }
                                ))
                            ),
                            column_count: n.style.table_column_count,
                            row_count: n.style.table_row_count,
                            row_index: n.style.table_row_index,
                            column_index: n.style.table_column_index,
                            sort_direction: n.style.table_sort_descending.map(|descending| {
                                if descending {
                                    plico_renderer::SemanticSortDirection::Descending
                                } else {
                                    plico_renderer::SemanticSortDirection::Ascending
                                }
                            }),
                            set_size: n.style.collection_item.map(|(_, size, _)| size),
                            set_position: n.style.collection_item.map(|(position, _, _)| position),
                            multiselectable: n.style.collection_multi,
                            focusable_collection: n.kind == Kind::Collection && n.style.tab_stop,
                            focus_target: n.style.layout.focus_target,
                            read_only: n.style.checkbox_read_only || n.style.input_read_only,
                            heading_level: n.style.heading_level.map(usize::from),
                            tree_level: n.style.tree_depth.map(|depth| usize::from(depth) + 1),
                            pressed: (n.style.role == Some(plico::WidgetRole::ToggleButton))
                                .then_some(if n.style.checked {
                                    SemanticToggleState::On
                                } else {
                                    SemanticToggleState::Off
                                }),
                            selected: n.style.selected,
                            expanded: n.style.expanded,
                            popup: match n.style.role {
                                Some(plico::WidgetRole::MenuButton) => {
                                    Some(plico_renderer::SemanticPopup::Menu)
                                }
                                Some(role) if role.is_menu_item() && n.style.expanded.is_some() => {
                                    Some(plico_renderer::SemanticPopup::Menu)
                                }
                                Some(plico::WidgetRole::ComboBox) => {
                                    Some(plico_renderer::SemanticPopup::ListBox)
                                }
                                _ if n.style.anchor_id.is_some() && n.style.expanded.is_some() => {
                                    Some(plico_renderer::SemanticPopup::Dialog)
                                }
                                _ => None,
                            },
                            checked: (matches!(n.kind, Kind::Switch | Kind::Checkbox)
                                || matches!(
                                    n.style.role,
                                    Some(
                                        plico::WidgetRole::CheckBox
                                            | plico::WidgetRole::Switch
                                            | plico::WidgetRole::MenuItemCheckBox
                                            | plico::WidgetRole::MenuItemRadio
                                    )
                                ))
                            .then_some(if n.style.check_mixed {
                                SemanticToggleState::Mixed
                            } else if n.style.checked {
                                SemanticToggleState::On
                            } else {
                                SemanticToggleState::Off
                            }),
                            ..Default::default()
                        },
                    };
                    if cacheable {
                        self.semantic.borrow_mut().nodes.insert(e, node.clone());
                    }
                    node
                };
                semantic.children.clear();
                self.append_semantic_children(engine, n.children, &mut semantic.children);
                // Bound input values live outside declaration text. Read only the
                // ordinary projection; TextBuffer::text deliberately excludes secrets.
                if n.kind == Kind::TextInput {
                    if let Some((buffer, _)) = engine.input(e) {
                        semantic.states.multiline = buffer.is_multiline();
                        semantic.states.text_editable = !n.style.input_read_only;
                        if let Some((value, revision, selection)) =
                            buffer.accessible_text_snapshot()
                        {
                            let version = InputDocumentVersion::Buffer(revision);
                            let text =
                                self.input_text_document(e, version, &value, selection, p, None);
                            semantic.value = Some(value);
                            input_text.insert(semantic_id(e), text);
                        } else {
                            semantic.value = None;
                            self.semantic.borrow_mut().input_text.remove(&e);
                        }
                    }
                }
                if let Some(binding) = engine.text_input_client(e) {
                    semantic.role = Role::TextInput;
                    let snapshot = binding.client.snapshot();
                    semantic.states.multiline = snapshot.multiline;
                    semantic.value = binding.client.accessible_text_value();
                    semantic.states.text_editable =
                        binding.client.supports_accessible_text_replacement();
                    if let (Some(value), Some(revision)) = (
                        semantic.value.as_deref(),
                        binding.client.accessible_text_selection_revision(),
                    ) {
                        let mut selection = [snapshot.selection.start, snapshot.selection.end]
                            .map(|offset| utf16_to_scalar(value, offset));
                        if snapshot.selection_reversed {
                            selection.swap(0, 1);
                        }
                        let version = InputDocumentVersion::Client {
                            binding: binding.id,
                            revision,
                        };
                        let geometry = binding.client.accessible_character_rects(revision);
                        let text =
                            self.input_text_document(e, version, value, selection, p, geometry);
                        input_text.insert(semantic_id(e), text);
                    } else {
                        self.semantic.borrow_mut().input_text.remove(&e);
                    }
                }
                if let Some(value) = engine.accessible_value(e) {
                    semantic.value = Some(value.to_owned());
                }
                semantic.active_descendant = engine.active_descendant(e).map(semantic_id);
                semantic.bounds = self.visual_bounds(p.node_id).unwrap_or(p.rect);
                Self::project_relations(engine, &n, &mut semantic);
                if let Some(view) = embedded.get(&p.node_id) {
                    semantic.role = Role::WebView;
                    semantic.states.embedded_view = Some(view.key);
                    semantic.bounds = view.clip.map(|value| value as f32);
                    semantic
                        .label
                        .get_or_insert_with(|| "Web content".to_owned());
                }
                if engine
                    .accessibility_metadata(e)
                    .and_then(|meta| meta.description.as_ref())
                    .is_none()
                {
                    semantic
                        .described_by
                        .extend(self.tooltip_description(engine, e));
                }
                semantic.disabled |=
                    interactive(n.kind) && n.kind != Kind::Overlay && !self.modal_allows(engine, e);
                semantic.states.current = n
                    .style
                    .current_page()
                    .then_some(plico_renderer::SemanticCurrent::Page);
                semantic.states.modal = (n.kind == Kind::Dialog && n.style.role.is_none())
                    .then_some(!self.is_popup_panel(engine, e));
                Some(semantic)
            })
            .collect();
        // Portals remain independent in layout. In the accessibility tree, an
        // anchored popup belongs to the dialog containing its trigger, otherwise
        // modal projection would hide the newly opened panel from assistive tech.
        let mut suggestion_positions = HashMap::new();
        let anchored = self
            .modal_stack
            .iter()
            .map(|&(root, _)| root)
            .chain(self.passive_popups.iter().copied())
            .chain(self.suggestion_panels(engine).map(|(root, _)| root));
        for root in anchored {
            let Some(token) = engine.node(root).and_then(|n| n.style.popup_anchor) else {
                continue;
            };
            let Some(anchor) = modal::find_anchor(engine, engine.root(), token)
                .map(|entity| engine.toolbar_overflow_proxy(entity).unwrap_or(entity))
            else {
                continue;
            };
            let panel = engine
                .node(root)
                .unwrap()
                .children
                .iter()
                .copied()
                .find(|e| engine.node(*e).is_some_and(|n| n.kind == Kind::Dialog));
            let editor = self
                .placed
                .iter()
                .find_map(|p| {
                    let entity = *self.reverse.get(&p.node_id)?;
                    let node = engine.node(entity)?;
                    (node.kind == Kind::TextInput
                        && node.style.input_suggestion_anchor == Some(token))
                    .then_some(entity)
                })
                .unwrap_or(anchor);
            if engine.node(root).is_some_and(|n| n.style.popup_keeps_focus)
                && let Some(panel) = panel.and_then(|id| engine.node(id))
            {
                let options = panel.children.iter().filter(|&&id| {
                    engine
                        .node(id)
                        .is_some_and(|n| n.style.role == Some(plico::WidgetRole::Option))
                });
                let size = options.clone().count();
                for (index, &id) in options.enumerate() {
                    suggestion_positions.insert(semantic_id(id), (index + 1, size));
                }
            }
            if let Some(trigger) = nodes.iter_mut().find(|n| n.id == semantic_id(editor)) {
                trigger.controls = panel.map(semantic_id).into_iter().collect();
                if panel.is_some() && panel == self.select_panel {
                    trigger.active_descendant = self.select_highlight.map(semantic_id);
                } else if engine.node(root).is_some_and(|n| n.style.popup_keeps_focus) {
                    trigger.active_descendant = panel
                        .and_then(|panel| modal::highlighted_suggestion(engine, panel))
                        .map(semantic_id);
                }
            }
            let enclosing = self
                .placed
                .iter()
                .rev()
                .filter_map(|p| self.reverse.get(&p.node_id).copied())
                .find(|e| {
                    engine.node(*e).is_some_and(|n| n.kind == Kind::Dialog)
                        && modal::contains(engine, *e, anchor)
                });
            if let Some(enclosing) = enclosing {
                let root_id = semantic_id(root);
                if let Some(parent) = nodes
                    .iter_mut()
                    .find(|n| n.id == semantic_id(engine.root()))
                {
                    parent.children.retain(|id| *id != root_id);
                }
                if let Some(parent) = nodes.iter_mut().find(|n| n.id == semantic_id(enclosing)) {
                    parent.children.push(root_id);
                }
            }
        }
        if !suggestion_positions.is_empty() {
            for node in &mut nodes {
                if let Some(&(position, size)) = suggestion_positions.get(&node.id) {
                    node.states.set_position = Some(position);
                    node.states.set_size = Some(size);
                }
            }
        }
        if !select_options.is_empty() {
            let positions: std::collections::HashMap<_, _> = select_options
                .iter()
                .enumerate()
                .map(|(i, &entity)| (semantic_id(entity), i + 1))
                .collect();
            let active = self.select_highlight.map(semantic_id);
            for node in &mut nodes {
                if let Some(&position) = positions.get(&node.id) {
                    node.states.selected = Some(active == Some(node.id));
                    node.states.set_position = Some(position);
                    node.states.set_size = Some(select_options.len());
                }
            }
        }
        self.project_drawn_menus(engine, &mut nodes);
        self.project_tree_rows(engine, &tree_items, &mut nodes);
        self.tooltip_semantics(engine, &mut nodes);
        // Layout/presentation may omit an engine child while its parent remains
        // projected (virtualization, clipping, or a conditional unmount in the
        // same frame). Semantic trees must be closed: platform consumers such
        // as AccessKit reject structural and relation IDs without a matching
        // node in the snapshot.
        for (owner, selected) in self.placed.iter().filter_map(|p| {
            let item = *self.reverse.get(&p.node_id)?;
            let style = &engine.node(item)?.style;
            let owner = if style.collection_item.is_some_and(|(_, _, cursor)| cursor) {
                Self::collection_owner(engine, item)
            } else if style.selected == Some(true) {
                Self::sidebar_owner(engine, item)
            } else {
                None
            }?;
            Some((semantic_id(owner), semantic_id(item)))
        }) {
            if let Some(node) = nodes.iter_mut().find(|node| node.id == owner) {
                node.active_descendant = Some(selected);
            }
        }
        self.append_inline_link_semantics(engine, &mut nodes);
        project_shared_grid_rows(engine, &shared_grids, &mut nodes);
        let projected = nodes.iter().map(|node| node.id).collect::<HashSet<_>>();
        for node in &mut nodes {
            node.children.retain(|id| projected.contains(id));
            node.controls.retain(|id| projected.contains(id));
            node.described_by.retain(|id| projected.contains(id));
            if let Some(relations) = &mut node.relations {
                relations.labelled_by = relations.labelled_by.filter(|id| projected.contains(id));
                relations.error_messages.retain(|id| projected.contains(id));
            }
            node.active_descendant = node.active_descendant.filter(|id| projected.contains(id));
        }
        let root = semantic_id(engine.root());
        plico_renderer::SemanticSnapshot {
            revision,
            nodes,
            root_children: projected
                .contains(&root)
                .then_some(root)
                .into_iter()
                .collect(),
            focus: self
                .inline_link_focus_id(engine)
                .or_else(|| {
                    self.drawn_menu_focused_panel(engine)
                        .or(self.focused)
                        .map(semantic_id)
                })
                .filter(|id| projected.contains(id)),
            modal_root: self
                .accessible_modal(engine)
                .map(semantic_id)
                .filter(|id| projected.contains(id)),
            hosted_text: None,
            input_text,
        }
    }

    fn project_tree_rows(
        &self,
        engine: &Engine,
        items: &[Entity],
        nodes: &mut Vec<plico_renderer::SemanticNode>,
    ) {
        if items.is_empty() {
            return;
        }
        let mut counts = HashMap::new();
        let rows: Vec<_> = items
            .iter()
            .filter_map(|&row| {
                let (tree, _) = self
                    .role_container_of(engine, row)
                    .filter(|&(_, role)| role == plico::WidgetRole::Tree)?;
                if engine.node(*self.reverse.get(&tree)?)?.style.sidebar_owner {
                    return None;
                }
                let wrapper = engine.parent(row).and_then(|parent| {
                    let node = engine.node(parent)?;
                    node.style.layout.tree_item_wrapper.then_some(node)
                });
                let group = wrapper.as_ref().and_then(|node| {
                    node.children.iter().copied().find(|&child| {
                        engine
                            .node(child)
                            .is_some_and(|child| child.style.layout.tree_child_group)
                    })
                });
                let ordinal = counts.entry(tree).or_insert(0);
                *ordinal += 1;
                Some((
                    wrapper.map(|node| semantic_id(node.entity)),
                    semantic_id(row),
                    group.map(semantic_id),
                    tree,
                    *ordinal,
                ))
            })
            .collect();
        let indices: HashMap<_, _> = nodes.iter().enumerate().map(|(i, n)| (n.id, i)).collect();
        let mut flattened = HashMap::new();
        for (wrapper, row, group, tree, ordinal) in rows {
            let Some(&i) = indices.get(&row) else {
                continue;
            };
            nodes[i].states.set_position = Some(ordinal);
            nodes[i].states.set_size = Some(counts[&tree]);
            if let Some(group) = group.filter(|group| indices.contains_key(group)) {
                nodes[i].children.push(group);
            }
            if let Some(wrapper) = wrapper {
                flattened.insert(wrapper, row);
            }
        }
        nodes.retain(|node| !flattened.contains_key(&node.id));
        for node in nodes {
            for child in &mut node.children {
                if let Some(row) = flattened.get(child) {
                    *child = *row;
                }
            }
        }
    }

    fn append_semantic_children(&self, engine: &Engine, children: &[Entity], ids: &mut Vec<u64>) {
        for &entity in children {
            let Some(child) = engine.node(entity) else {
                continue;
            };
            if child.style.semantic_hidden || child.style.table_grid_row {
                continue;
            }
            if self
                .nodes
                .get(&entity)
                .is_some_and(|node| self.placed_indices.contains_key(&node.id))
            {
                ids.push(semantic_id(entity));
            } else {
                // Zero-sized layout wrappers can be omitted while their
                // overflowing content stays visible, such as chart axis labels.
                self.append_semantic_children(engine, child.children, ids);
            }
        }
    }

    fn project_relations(
        engine: &Engine,
        node: &plico::NodeRef<'_>,
        semantic: &mut plico_renderer::SemanticNode,
    ) {
        let explicit = engine.accessibility_relations(node.entity);
        let caption = engine.accessible_label_source(node.entity);
        if caption.is_some() {
            semantic.label = engine
                .accessible_name(node.entity)
                .map(|name| name.into_owned());
        }
        let errors = explicit
            .into_iter()
            .filter(|_| node.style.input_invalid)
            .flat_map(|relations| relations.error_messages.iter().copied())
            .chain(node.field_error)
            .chain(
                node.semantic_description
                    .filter(|_| node.style.input_invalid),
            );
        let hints = explicit
            .into_iter()
            .flat_map(|relations| relations.described_by.iter().copied())
            .chain(node.field_hint)
            .chain(
                node.semantic_description
                    .filter(|_| !node.style.input_invalid),
            );
        let mut description = engine
            .standalone_validation_error(node.entity)
            .map_or_else(String::new, str::to_owned);
        let mut error_messages = Vec::new();
        for (source, error) in errors
            .map(|source| (source, true))
            .chain(hints.map(|source| (source, false)))
        {
            let id = semantic_id(source);
            if semantic.described_by.contains(&id) {
                continue;
            }
            semantic.described_by.push(id);
            if error {
                error_messages.push(id);
            }
            if let Some(text) = engine.accessibility_reference_text(source) {
                if !description.is_empty() {
                    description.push('\n');
                }
                description.push_str(&text);
            }
        }
        let metadata = engine.accessibility_metadata(node.entity);
        if let Some(extra) = metadata.and_then(|meta| meta.description.as_deref()) {
            if !description.is_empty() {
                description.push('\n');
            }
            description.push_str(extra);
        }
        let shortcut = metadata.and_then(|meta| meta.keyboard_shortcut.clone());
        if caption.is_some()
            || !error_messages.is_empty()
            || !description.is_empty()
            || shortcut.is_some()
        {
            semantic.relations = Some(Box::new(plico_renderer::SemanticRelations {
                labelled_by: caption.map(semantic_id),
                error_messages,
                description: (!description.is_empty()).then_some(description),
                keyboard_shortcut: shortcut,
            }));
        }
    }
    pub fn semantic_action(
        &mut self,
        engine: &mut Engine,
        action: plico_renderer::SemanticAction,
        revision: u64,
    ) -> bool {
        use plico_renderer::SemanticAction;
        let target = match action {
            SemanticAction::ActivateTextLink { .. } => {
                return false;
            }
            SemanticAction::Click { target }
            | SemanticAction::Focus { target }
            | SemanticAction::Blur { target }
            | SemanticAction::ReplaceText { target, .. }
            | SemanticAction::SetTextSelection { target, .. }
            | SemanticAction::SetNumericValue { target, .. }
            | SemanticAction::Increment { target }
            | SemanticAction::Decrement { target }
            | SemanticAction::ScrollIntoView { target } => target,
            SemanticAction::SetExpanded { target, .. } => target,
        };
        // Semantic actions address the exposed accessibility tree, not the
        // keyboard Tab sequence. Roving containers intentionally keep only
        // the selected tab/radio/tree item in `tab_order`, but assistive
        // technology must still be able to activate any exposed peer.
        let snapshot = self.semantics_shared(engine, revision);
        let exposed = snapshot.exposed_nodes();
        let Some(semantic) = exposed.into_iter().find(|node| node.id == target) else {
            return false;
        };
        if target as u32 == 0 {
            return self.inline_link_semantic_action(engine, target, action);
        }
        let placed_entity = |id| {
            self.placed
                .iter()
                .filter_map(|placed| self.reverse.get(&placed.node_id).copied())
                .find(|entity| semantic_id(*entity) == id)
        };
        let e = placed_entity(target).or_else(|| {
            if semantic.role == plico_renderer::SemanticRole::Row
                && matches!(action, SemanticAction::ScrollIntoView { .. })
            {
                semantic
                    .children
                    .iter()
                    .find_map(|&child| placed_entity(child))
            } else {
                None
            }
        });
        let Some(e) = e else {
            return false;
        };
        if !self.modal_allows(engine, e) || !engine.node(e).is_some_and(|n| !n.style.disabled) {
            return false;
        }
        if matches!(action, SemanticAction::ScrollIntoView { .. }) {
            self.reveal_target = Some(e);
            return true;
        }
        if engine.node(e).is_some_and(|n| n.style.checkbox_read_only) {
            return false;
        }
        if let SemanticAction::SetTextSelection {
            revision,
            selection,
            ..
        } = action
        {
            let Some(text) = snapshot
                .input_text
                .get(&target)
                .filter(|text| text.revision == revision)
            else {
                return false;
            };
            let version = self
                .semantic
                .borrow()
                .input_text
                .get(&e)
                .map(|doc| doc.version);
            return match version {
                Some(InputDocumentVersion::Buffer(revision)) => engine
                    .input(e)
                    .is_some_and(|(buffer, _)| buffer.select_accessible(revision, selection)),
                Some(InputDocumentVersion::Client { binding, revision }) => {
                    let Some(client) = engine
                        .text_input_client(e)
                        .filter(|client| client.id == binding)
                    else {
                        return false;
                    };
                    let utf16 = selection.map(|offset| {
                        text.runs
                            .iter()
                            .flat_map(|run| run.value.chars())
                            .take(offset)
                            .map(char::len_utf16)
                            .sum()
                    });
                    client.client.set_accessible_text_selection(revision, utf16)
                }
                None => false,
            };
        }
        let action = if let SemanticAction::ReplaceText { range, text, .. } = action {
            if !semantic.states.text_editable || semantic.states.read_only || semantic.disabled {
                return false;
            }
            if let Some(binding) = engine.text_input_client(e) {
                binding.client.replace_accessible_text(range, &text);
            } else if let Some((buffer, _)) = engine.input(e) {
                let max_length = engine.node(e).unwrap().style.layout.input_max_length;
                let text = zeroize::Zeroizing::new(text);
                let edit = match range {
                    plico::TextReplacement::All => plico::InputEdit::ReplaceAll(text),
                    plico::TextReplacement::Selection => plico::InputEdit::Insert(text),
                };
                buffer.edit_user(edit, engine.time().now, max_length);
            } else {
                return false;
            }
            SemanticAction::Focus { target }
        } else {
            action
        };
        if let SemanticAction::SetExpanded { expanded, .. } = action {
            if engine
                .node(e)
                .is_some_and(|node| node.style.expanded == Some(expanded))
            {
                return true;
            }
            if Self::sidebar_owner(engine, e).is_some()
                && engine.node(e).is_some_and(|node| {
                    node.style.expanded.is_some()
                        && node.kind.capabilities().contains(Capabilities::ACTIVATE)
                })
            {
                engine.queue_click(e);
                return true;
            }
            if engine.node(e).is_some_and(|node| {
                node.style.layout.tree_managed_disclosure && node.style.expanded.is_some()
            }) {
                engine.queue_collection_event(e, plico::CollectionEvent::TreeExpansion(expanded));
                return true;
            }
            return Self::disclose_collection_item(engine, e, Some(expanded), false);
        }
        let target_node = engine.node(e).unwrap();
        if target_node.kind == Kind::TextInput
            && target_node.style.input_numeric_range.is_some()
            && !target_node.style.input_read_only
        {
            let direction = match action {
                SemanticAction::Increment { .. } => Some(plico::InputNavigation::Previous),
                SemanticAction::Decrement { .. } => Some(plico::InputNavigation::Next),
                _ => None,
            };
            if let Some(direction) = direction {
                let Some((buffer, _)) = engine.input(e) else {
                    return false;
                };
                if buffer.is_composing() {
                    return false;
                }
                buffer.edit(plico::InputEdit::Navigate(direction));
                return true;
            }
        }
        let caps = target_node.kind.capabilities();
        let semantic_group = target_node.style.role == Some(plico::WidgetRole::Group);
        let allowed = match action {
            SemanticAction::Focus { .. } | SemanticAction::Blur { .. } => {
                self.hosted_focus_target == Some(e)
                    || semantic.states.embedded_view.is_some()
                    || target_node.style.layout.focus_target
                    || !semantic_group && caps.contains(Capabilities::FOCUS)
            }
            SemanticAction::Click { .. } => {
                caps.intersects(Capabilities::ACTIVATE | Capabilities::FOCUS)
            }
            SemanticAction::SetNumericValue { .. }
            | SemanticAction::Increment { .. }
            | SemanticAction::Decrement { .. } => {
                !semantic_group
                    && !semantic.states.read_only
                    && caps.contains(Capabilities::VALUE_EDIT)
            }
            _ => false,
        };
        if !allowed {
            return false;
        }
        let action = if matches!(action, SemanticAction::Click { .. })
            && engine.node(e).is_some_and(|n| {
                n.kind.capabilities().contains(Capabilities::FOCUS)
                    && !n.kind.capabilities().contains(Capabilities::ACTIVATE)
            }) {
            SemanticAction::Focus { target }
        } else {
            action
        };
        let old_focus = self.focused;
        if let Some((owner, thumb)) = engine.range_owner(e)
            && let Some(range) = engine.node(owner).and_then(|node| node.numeric)
        {
            let low = engine.pending_value(owner).unwrap_or(range.value);
            let high = engine
                .pending_high_value(owner)
                .or(range.high)
                .unwrap_or(low);
            let current = if thumb == plico::SliderThumb::Minimum {
                low
            } else {
                high
            };
            let value = match action {
                SemanticAction::SetNumericValue { value, .. } => Some(value),
                SemanticAction::Increment { .. } => Some(current + range.increment()),
                SemanticAction::Decrement { .. } => Some(current - range.increment()),
                _ => None,
            };
            if let Some(value) = value {
                if !value.is_finite() {
                    return false;
                }
                if thumb == plico::SliderThumb::Minimum {
                    engine.queue_value(owner, range.snap_to_grid(value).min(high));
                } else {
                    engine.queue_high_value(owner, range.snap_to_grid(value).max(low));
                }
                return true;
            }
        }
        if let Some(range) = engine.node(e).and_then(|n| n.numeric) {
            let current = engine.pending_value(e).unwrap_or(range.value);
            let stepper = target_node.style.role == Some(plico::WidgetRole::SpinButton);
            let step = action_step(&target_node, range, engine.theme().metrics);
            let value = match action {
                SemanticAction::SetNumericValue { value, .. } => Some(value),
                SemanticAction::Increment { .. } => Some(current + step),
                SemanticAction::Decrement { .. } => Some(current - step),
                _ => None,
            };
            if let Some(value) = value {
                if !value.is_finite() {
                    return false;
                }
                let normalized = if stepper || target_node.kind == Kind::Slider {
                    range.snap_to_grid(value)
                } else {
                    range.normalize(value)
                };
                engine.queue_value(e, normalized);
                return true;
            }
        } else if matches!(
            action,
            SemanticAction::SetNumericValue { .. }
                | SemanticAction::Increment { .. }
                | SemanticAction::Decrement { .. }
        ) {
            return false;
        }
        match action {
            SemanticAction::Click { .. }
                if engine
                    .node(e)
                    .is_some_and(|n| n.kind == Kind::CollectionItem) =>
            {
                if !self.activate_collection_item(engine, e, plico::Modifiers::empty(), false) {
                    return false;
                }
                self.focus_visible = true;
            }
            SemanticAction::Click { .. } => {
                if !engine
                    .node(e)
                    .is_some_and(|n| n.kind.capabilities().contains(Capabilities::ACTIVATE))
                {
                    return false;
                }
                if let Some(owner) = Self::sidebar_owner(engine, e)
                    && engine
                        .node(e)
                        .is_some_and(|node| node.style.selected.is_some())
                {
                    self.focused = Some(owner);
                    self.focus_visible = true;
                    self.reveal_target = Some(e);
                }
                engine.queue_click(e);
            }
            SemanticAction::Focus { .. } => {
                if self.is_select_option(engine, e) {
                    self.highlight_select(Some(e));
                    return true;
                }
                let sidebar = Self::sidebar_owner(engine, e);
                self.reveal_target = sidebar.map(|_| e);
                self.focused = sidebar.or(Some(e));
                self.focus_visible = true;
                self.reveal_focus = true;
            }
            SemanticAction::Blur { .. }
                if self.focused == Some(Self::sidebar_owner(engine, e).unwrap_or(e))
                    || self.drawn_menu_focused_panel(engine) == Some(e) =>
            {
                self.focused = None;
            }
            _ => {}
        }
        if old_focus != self.focused
            && let Some((buffer, _)) = old_focus.and_then(|e| engine.input(e))
        {
            buffer.edit(plico::InputEdit::ClearPreedit);
        }
        true
    }
    pub fn cursor(&self, engine: &Engine) -> CursorStyle {
        if let Some(cursor) = self.split_cursor(engine) {
            return cursor;
        }
        if self.inline_link_cursor(engine) {
            return CursorStyle::Pointer;
        }
        if self.selection.hovered {
            return CursorStyle::Text;
        }
        if self.hovered.is_some_and(|e| {
            self.input_layouts.contains_key(&e)
                || engine.text_input_client(e).is_some()
                || Self::field_focus_editor(engine, e).is_some()
        }) {
            CursorStyle::Text
        } else if self.hovered.is_some() {
            CursorStyle::Pointer
        } else {
            CursorStyle::Default
        }
    }
}
// Keep the grid's shared intrinsic tracks. Its row markers contribute an
// accessibility grouping while the original cells retain their layout parents.
fn project_shared_grid_rows(
    engine: &Engine,
    grids: &[Entity],
    nodes: &mut Vec<plico_renderer::SemanticNode>,
) {
    use plico_renderer::{SemanticNode, SemanticRole, SemanticStates};
    if grids.is_empty() {
        return;
    }
    let by_id: HashMap<_, _> = nodes
        .iter()
        .enumerate()
        .map(|(i, node)| (node.id, i))
        .collect();
    for &grid in grids {
        let Some(&index) = by_id.get(&semantic_id(grid)) else {
            continue;
        };
        let Some(table) = engine.node(grid) else {
            continue;
        };
        let mut table_children = Vec::new();
        let mut row: Option<SemanticNode> = None;
        let flush = |row: &mut Option<SemanticNode>,
                     children: &mut Vec<u64>,
                     nodes: &mut Vec<SemanticNode>| {
            if let Some(row) = row.take().filter(|row| !row.children.is_empty()) {
                children.push(row.id);
                nodes.push(row);
            }
        };
        for &child in table.children {
            let id = semantic_id(child);
            if let Some(marker) = engine.node(child).filter(|node| node.style.table_grid_row) {
                flush(&mut row, &mut table_children, nodes);
                row = Some(SemanticNode {
                    id,
                    role: SemanticRole::Row,
                    label: None,
                    value: None,
                    numeric_value: None,
                    min_numeric_value: None,
                    max_numeric_value: None,
                    numeric_value_step: None,
                    bounds: [0.; 4],
                    children: Vec::new(),
                    controls: Vec::new(),
                    described_by: Vec::new(),
                    relations: None,
                    active_descendant: None,
                    disabled: false,
                    states: SemanticStates {
                        row_index: marker.style.table_row_index,
                        ..Default::default()
                    },
                });
                continue;
            }
            let Some(&child_index) = by_id.get(&id) else {
                continue;
            };
            let cell = &nodes[child_index];
            if let Some(row) = &mut row
                && matches!(
                    cell.role,
                    SemanticRole::Cell | SemanticRole::ColumnHeader | SemanticRole::RowHeader
                )
            {
                let [l, t, r, b] = cell.bounds;
                row.bounds = if row.children.is_empty() {
                    cell.bounds
                } else {
                    [
                        row.bounds[0].min(l),
                        row.bounds[1].min(t),
                        row.bounds[2].max(r),
                        row.bounds[3].max(b),
                    ]
                };
                row.children.push(id);
            } else {
                table_children.push(id);
            }
        }
        flush(&mut row, &mut table_children, nodes);
        nodes[index].children = table_children;
    }
}

pub(crate) fn semantic_id(e: Entity) -> u64 {
    e.raw()
}
