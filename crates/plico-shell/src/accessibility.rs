//! Window-level AccessKit adapter and retained accessibility tree publication.

#[cfg(target_os = "linux")]
mod bounds;
mod text;

use std::{
    collections::HashSet,
    sync::{Arc, Mutex},
};

use accesskit::{
    Action, ActionData, AriaCurrent, HasPopup, Node, NodeId, Rect, Role, Toggled, Tree, TreeId,
    TreeUpdate,
};
use accesskit_xplat::{Adapter, EventHandler, WindowEvent as AccessKitEvent};
use plico_renderer::platform::accessibility::{LiveAnnouncements, LiveRegions, TextReplacement};
#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
use raw_window_handle::HasWindowHandle;
#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
use winit::event::WindowEvent;
#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
use winit::window::Window;

use crate::{
    SemanticAction, SemanticCurrent, SemanticNode, SemanticPopup, SemanticRole, SemanticSnapshot,
    SemanticToggleState,
};

const ROOT_ID: NodeId = NodeId(0);

#[cfg(any(test, not(target_os = "macos")))]
pub(crate) fn semantic_node(
    id: u64,
    role: SemanticRole,
    label: Option<String>,
    bounds: [f32; 4],
) -> SemanticNode {
    SemanticNode {
        id,
        role,
        label,
        bounds,
        disabled: false,
        value: None,
        numeric_value: None,
        min_numeric_value: None,
        max_numeric_value: None,
        numeric_value_step: None,
        children: Vec::new(),
        controls: Vec::new(),
        described_by: Vec::new(),
        relations: None,
        active_descendant: None,
        states: Default::default(),
    }
}

fn text_replacement(
    target: u64,
    range: TextReplacement,
    data: Option<&ActionData>,
) -> Option<SemanticAction> {
    let Some(ActionData::Value(text)) = data else {
        return None;
    };
    Some(SemanticAction::ReplaceText {
        target,
        range,
        text: text.to_string(),
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct PublicationGeometry {
    width: u32,
    height: u32,
    scale_bits: u64,
    offset_x_bits: u64,
    offset_y_bits: u64,
}

fn publication_geometry(
    width: u32,
    height: u32,
    scale: f64,
    offset: [f64; 2],
) -> PublicationGeometry {
    PublicationGeometry {
        width,
        height,
        scale_bits: scale.to_bits(),
        offset_x_bits: offset[0].to_bits(),
        offset_y_bits: offset[1].to_bits(),
    }
}

#[cfg(test)]
fn accesskit_node(
    semantic: &SemanticNode,
    scale: f64,
    exposed: Option<&std::collections::HashSet<u64>>,
) -> Node {
    accesskit_node_with_offset(semantic, scale, [0., 0.], exposed)
}

fn accesskit_node_with_offset(
    semantic: &SemanticNode,
    scale: f64,
    offset: [f64; 2],
    exposed: Option<&std::collections::HashSet<u64>>,
) -> Node {
    let role = match semantic.role {
        SemanticRole::Generic => Role::GenericContainer,
        SemanticRole::Group => Role::Group,
        SemanticRole::Label => Role::Label,
        SemanticRole::Heading => Role::Heading,
        SemanticRole::Button => Role::Button,
        SemanticRole::TextInput if semantic.states.search => Role::SearchInput,
        SemanticRole::TextInput if semantic.states.multiline => Role::MultilineTextInput,
        SemanticRole::TextInput => Role::TextInput,
        SemanticRole::Image => Role::Image,
        SemanticRole::RadioGroup => Role::RadioGroup,
        SemanticRole::Region => Role::Region,
        SemanticRole::Link => Role::Link,
        SemanticRole::List => Role::List,
        SemanticRole::ListItem => Role::ListItem,
        SemanticRole::Dialog => Role::Dialog,
        SemanticRole::AlertDialog => Role::AlertDialog,
        SemanticRole::Alert => Role::Alert,
        SemanticRole::Status => Role::Status,
        SemanticRole::Log => Role::Log,
        SemanticRole::Tooltip => Role::Tooltip,
        SemanticRole::CheckBox => Role::CheckBox,
        SemanticRole::RadioButton => Role::RadioButton,
        SemanticRole::Switch => Role::Switch,
        SemanticRole::ComboBox if semantic.states.text_editable => Role::EditableComboBox,
        SemanticRole::ComboBox => Role::ComboBox,
        SemanticRole::ListBox => Role::ListBox,
        SemanticRole::Option => Role::ListBoxOption,
        SemanticRole::Menu => Role::Menu,
        SemanticRole::MenuBar => Role::MenuBar,
        SemanticRole::MenuItem => Role::MenuItem,
        SemanticRole::MenuItemCheckBox => Role::MenuItemCheckBox,
        SemanticRole::MenuItemRadio => Role::MenuItemRadio,
        SemanticRole::Tree => Role::Tree,
        SemanticRole::TreeItem => Role::TreeItem,
        SemanticRole::Toolbar => Role::Toolbar,
        SemanticRole::Table => Role::Table,
        SemanticRole::Row => Role::Row,
        SemanticRole::Cell => Role::Cell,
        SemanticRole::ColumnHeader => Role::ColumnHeader,
        SemanticRole::RowHeader => Role::RowHeader,
        SemanticRole::Separator => Role::Splitter,
        SemanticRole::Slider => Role::Slider,
        SemanticRole::SpinButton => Role::SpinButton,
        SemanticRole::ProgressBar => Role::ProgressIndicator,
        SemanticRole::TabList => Role::TabList,
        SemanticRole::Tab => Role::Tab,
        SemanticRole::TabPanel => Role::TabPanel,
        SemanticRole::Grid => Role::Grid,
        SemanticRole::GridCell => Role::GridCell,
        SemanticRole::Navigation => Role::Navigation,
        SemanticRole::Meter => Role::Meter,
        SemanticRole::ColorWell => Role::ColorWell,
        SemanticRole::WebView => Role::WebView,
    };
    let mut node = Node::new(role);
    if role == Role::EditableComboBox {
        node.set_auto_complete(accesskit::AutoComplete::List);
    }
    // Only the synthetic message nodes below are live. AccessKit inherits
    // politeness into children, which would repeat their atomic region text.
    if semantic.states.invalid {
        node.set_invalid(accesskit::Invalid::True);
    }
    if semantic.states.steppable_text && !semantic.disabled {
        node.add_action(Action::Increment);
        node.add_action(Action::Decrement);
    }
    if let Some(label) = &semantic.label {
        node.set_label(label.clone());
    }
    // AccessKit exposes a static label through its value, and AppKit reads
    // a polite live status from its value when it changes.
    let value = match role {
        Role::Label | Role::Status | Role::Alert => {
            semantic.value.as_ref().or(semantic.label.as_ref())
        }
        _ => semantic.value.as_ref(),
    };
    if let Some(value) = value {
        node.set_value(value.clone());
    }
    if let Some(vertical) = semantic.states.slider_vertical {
        node.set_orientation(if vertical {
            accesskit::Orientation::Vertical
        } else {
            accesskit::Orientation::Horizontal
        });
    }
    macro_rules! copy_optional {
        ($($setter:ident($value:expr)),+ $(,)?) => {
            $(if let Some(value) = $value {
                node.$setter(value);
            })+
        };
    }
    let states = &semantic.states;
    copy_optional!(
        set_numeric_value(semantic.numeric_value),
        set_min_numeric_value(semantic.min_numeric_value),
        set_max_numeric_value(semantic.max_numeric_value),
        set_numeric_value_step(semantic.numeric_value_step),
        set_row_count(states.row_count),
        set_row_index(states.row_index),
        set_column_count(states.column_count),
        set_column_index(states.column_index),
        set_selected(states.selected),
        set_size_of_set(states.set_size),
        set_position_in_set(states.set_position),
        set_level(states.heading_level.or(states.tree_level)),
    );
    let [x0, y0, x1, y1] = semantic.bounds.map(f64::from);
    let [offset_x, offset_y] = offset;
    let [x0, y0, x1, y1] = [
        (x0 + offset_x) * scale,
        (y0 + offset_y) * scale,
        (x1 + offset_x) * scale,
        (y1 + offset_y) * scale,
    ];
    node.set_bounds(Rect::new(x0, y0, x1, y1));
    let relation_is_exposed = |id: &u64| exposed.is_none_or(|ids| ids.contains(id));
    if let Some(relations) = &semantic.relations {
        if let Some(label) = relations.labelled_by.filter(relation_is_exposed) {
            node.set_labelled_by(vec![NodeId(label)]);
        }
        if let Some(error) = relations
            .error_messages
            .iter()
            .copied()
            .find(relation_is_exposed)
        {
            node.set_error_message(NodeId(error));
        }
        if let Some(description) = &relations.description {
            node.set_description(description.clone());
        }
        if let Some(shortcut) = &relations.keyboard_shortcut {
            node.set_keyboard_shortcut(shortcut.clone());
        }
    }
    let project_ids = |ids: &[u64]| {
        ids.iter()
            .copied()
            .filter(relation_is_exposed)
            .map(NodeId)
            .collect::<Vec<_>>()
    };
    node.set_children(project_ids(&semantic.children));
    node.set_controls(project_ids(&semantic.controls));
    node.set_described_by(project_ids(&semantic.described_by));
    if let Some(active) = semantic.active_descendant.filter(relation_is_exposed) {
        node.set_active_descendant(NodeId(active));
    }
    if semantic.disabled {
        node.set_disabled();
    }
    if let Some(state) = semantic.states.checked.or(semantic.states.pressed) {
        node.set_toggled(match state {
            SemanticToggleState::Off => Toggled::False,
            SemanticToggleState::On => Toggled::True,
            SemanticToggleState::Mixed => Toggled::Mixed,
        });
    }
    if let Some(direction) = semantic.states.sort_direction {
        node.set_sort_direction(match direction {
            crate::SemanticSortDirection::Ascending => accesskit::SortDirection::Ascending,
            crate::SemanticSortDirection::Descending => accesskit::SortDirection::Descending,
            crate::SemanticSortDirection::Other => accesskit::SortDirection::Other,
        });
    }
    if semantic.states.multiselectable {
        node.set_multiselectable();
    }
    if !semantic.disabled {
        if semantic.states.focusable_collection || semantic.states.focus_target {
            node.add_action(Action::Focus);
        }
        if matches!(semantic.role, SemanticRole::ListItem | SemanticRole::Row)
            && semantic.states.selected.is_some()
        {
            node.add_action(Action::Click);
        }
        if semantic.states.sortable_column || semantic.states.selects_all_table_cells {
            node.add_action(Action::Click);
            node.add_action(Action::Focus);
        }
    }
    if let Some(expanded) = semantic.states.expanded {
        node.set_expanded(expanded);
        if semantic.role == SemanticRole::TreeItem
            && semantic.states.set_position.is_some()
            && !semantic.disabled
        {
            node.add_action(if expanded {
                Action::Collapse
            } else {
                Action::Expand
            });
        }
    }
    if let Some(current) = semantic.states.current {
        node.set_aria_current(match current {
            SemanticCurrent::True => AriaCurrent::True,
            SemanticCurrent::Page => AriaCurrent::Page,
            SemanticCurrent::Step => AriaCurrent::Step,
            SemanticCurrent::Location => AriaCurrent::Location,
            SemanticCurrent::Date => AriaCurrent::Date,
            SemanticCurrent::Time => AriaCurrent::Time,
        });
    }
    if let Some(popup) = semantic.states.popup {
        node.set_has_popup(match popup {
            SemanticPopup::Menu => HasPopup::Menu,
            SemanticPopup::ListBox => HasPopup::Listbox,
            SemanticPopup::Tree => HasPopup::Tree,
            SemanticPopup::Grid => HasPopup::Grid,
            SemanticPopup::Dialog => HasPopup::Dialog,
        });
    }
    if semantic.states.modal == Some(true) {
        node.set_modal();
    }
    if !semantic.disabled
        && (matches!(
            semantic.role,
            SemanticRole::Slider | SemanticRole::SpinButton
        ) || (semantic.role == SemanticRole::Separator && semantic.numeric_value.is_some()))
    {
        node.add_action(Action::Focus);
        node.add_action(Action::SetValue);
        node.add_action(Action::Increment);
        node.add_action(Action::Decrement);
    }
    node.add_action(Action::ScrollIntoView);
    if semantic.states.read_only {
        node.set_read_only();
        if !semantic.disabled && semantic.role == SemanticRole::TextInput {
            node.add_action(Action::Focus);
        }
        return node;
    }
    if semantic.states.text_editable && !semantic.disabled {
        node.add_action(Action::SetValue);
        node.add_action(Action::ReplaceSelectedText);
    }
    match semantic.role {
        SemanticRole::Button
        | SemanticRole::ColorWell
        | SemanticRole::Link
        | SemanticRole::CheckBox
        | SemanticRole::RadioButton
        | SemanticRole::Switch
        | SemanticRole::ComboBox
        | SemanticRole::Option
        | SemanticRole::MenuItem
        | SemanticRole::MenuItemCheckBox
        | SemanticRole::MenuItemRadio
        | SemanticRole::TreeItem
        | SemanticRole::Tab
        | SemanticRole::GridCell
            if !semantic.disabled =>
        {
            node.add_action(Action::Click);
            node.add_action(Action::Focus);
        }
        SemanticRole::WebView if !semantic.disabled && semantic.states.embedded_view.is_some() => {
            node.add_action(Action::Focus);
        }
        SemanticRole::TextInput
        | SemanticRole::ListBox
        | SemanticRole::Slider
        | SemanticRole::SpinButton
            if !semantic.disabled =>
        {
            node.add_action(Action::Focus);
        }
        _ => {}
    }
    node
}

#[cfg(test)]
fn root_update(
    title: String,
    width: f64,
    height: f64,
    scale: f64,
    initialize: bool,
    snapshot: Option<&SemanticSnapshot>,
) -> TreeUpdate {
    root_update_with_offset(title, width, height, scale, [0., 0.], initialize, snapshot)
}

fn root_update_with_offset(
    title: String,
    width: f64,
    height: f64,
    scale: f64,
    offset: [f64; 2],
    initialize: bool,
    snapshot: Option<&SemanticSnapshot>,
) -> TreeUpdate {
    let mut root = Node::new(Role::Window);
    root.set_label(title);
    root.set_bounds(Rect::new(0.0, 0.0, width, height));
    // AccessKit requires every child ID in an update to resolve either in the
    // current tree or in the same update. A semantic snapshot can transiently
    // retain a child which is no longer projected (for example after
    // virtualization or conditional unmounting), so close the tree at this
    // platform boundary instead of allowing the consumer to panic.
    let exposed = snapshot
        .map(SemanticSnapshot::exposed_nodes)
        .unwrap_or_default();
    let exposed_ids = exposed.iter().map(|node| node.id).collect::<HashSet<_>>();
    let children = snapshot
        .map(SemanticSnapshot::exposed_root_children)
        .unwrap_or_default()
        .into_iter()
        .filter(|id| exposed_ids.contains(id))
        .collect::<Vec<_>>();
    root.set_children(children.iter().copied().map(NodeId).collect::<Vec<_>>());
    let mut tree = Tree::new(ROOT_ID);
    tree.toolkit_name = Some("Plico".into());
    let focus = snapshot
        .and_then(|snapshot| snapshot.focus)
        .filter(|id| exposed_ids.contains(id))
        .map(NodeId)
        .unwrap_or(ROOT_ID);
    let mut nodes = vec![(ROOT_ID, root)];
    let hosted_text = snapshot
        .and_then(text::hosted)
        .filter(|(id, _)| exposed_ids.contains(id))
        .map(|(id, text)| (id, text, self::text::projected_runs(text)));
    let mut input_runs = Vec::new();
    nodes.extend(exposed.into_iter().map(|semantic| {
        let mut node = accesskit_node_with_offset(semantic, scale, offset, Some(&exposed_ids));
        if let Some((id, text, runs)) = &hosted_text
            && *id == semantic.id
        {
            self::text::attach(&mut node, text, runs);
        } else if let Some(text) = snapshot.and_then(|tree| text::input(tree, semantic.id)) {
            text::attach_input_runs(&mut node, &mut input_runs, text, None, scale, offset);
        }
        (NodeId(semantic.id), node)
    }));
    nodes.extend(input_runs);
    if let Some((id, text, runs)) = hosted_text {
        let disabled = nodes
            .iter()
            .any(|(node_id, node)| node_id.0 == id && node.is_disabled());
        self::text::append_runs(&mut nodes, text, &runs, scale, offset, disabled);
    }
    TreeUpdate {
        nodes,
        tree: initialize.then_some(tree),
        tree_id: TreeId::ROOT,
        focus,
    }
}

/// AccessKit's desktop adapters announce newly inserted live nodes.
/// Give each message a fresh ID so identical consecutive text is read twice.
fn append_announcements(update: &mut TreeUpdate, messages: LiveAnnouncements, next_id: &mut u64) {
    if messages.polite.is_empty() && messages.assertive.is_empty() {
        return;
    }
    let occupied: HashSet<_> = update.nodes.iter().map(|(id, _)| *id).collect();
    let mut ids = Vec::with_capacity(messages.polite.len() + messages.assertive.len());
    let polite = messages
        .polite
        .into_iter()
        .map(|text| (accesskit::Live::Polite, text));
    let assertive = messages
        .assertive
        .into_iter()
        .map(|text| (accesskit::Live::Assertive, text));
    for (priority, message) in polite.chain(assertive) {
        while occupied.contains(&NodeId(*next_id)) {
            *next_id = next_id.wrapping_sub(1);
        }
        let id = NodeId(*next_id);
        *next_id = next_id.wrapping_sub(1);
        let mut node = Node::new(if priority == accesskit::Live::Assertive {
            Role::Alert
        } else {
            Role::Status
        });
        node.set_live(priority);
        // AT-SPI and UIA detect a name change or insertion. AppKit uses value.
        node.set_label(message.clone());
        node.set_value(message);
        update.nodes.push((id, node));
        ids.push(id);
    }
    let root = &mut update.nodes[0].1;
    root.set_children(
        root.children()
            .iter()
            .copied()
            .chain(ids)
            .collect::<Vec<_>>(),
    );
}

/// Reuse the platform tree when the exposed topology and window geometry
/// are stable. A structural change goes through the full, closed-tree builder.
fn update_stable_tree(
    previous: &SemanticSnapshot,
    current: &SemanticSnapshot,
    scale: f64,
    offset: [f64; 2],
) -> Option<TreeUpdate> {
    if previous.root_children != current.root_children
        || previous.modal_root != current.modal_root
        || previous.nodes.len() != current.nodes.len()
        || previous.input_text.keys().ne(current.input_text.keys())
    {
        return None;
    }
    let mut changed = Vec::new();
    for (old, new) in previous.nodes.iter().zip(&current.nodes) {
        if old.id != new.id || old.children != new.children {
            return None;
        }
        if old != new {
            changed.push(new);
        }
    }
    let exposed: HashSet<_> = current
        .exposed_nodes()
        .into_iter()
        .map(|node| node.id)
        .collect();
    for &id in current.input_text.keys().filter(|id| exposed.contains(id)) {
        let old = text::input(previous, id);
        let new = text::input(current, id);
        if old.is_some() != new.is_some() {
            return None;
        }
        if old != new && !changed.iter().any(|node| node.id == id) {
            changed.push(current.nodes.iter().find(|node| node.id == id)?);
        }
    }
    let hosted = match (text::hosted(previous), text::hosted(current)) {
        (Some((old_id, old)), Some((id, text)))
            if old_id == id
                && old.revision == text.revision
                && Arc::ptr_eq(&old.runs, &text.runs) =>
        {
            let disabled = [previous, current].map(|snapshot| {
                snapshot
                    .nodes
                    .iter()
                    .any(|node| node.id == id && node.disabled)
            });
            let layout_changed = old.visible != text.visible
                || old.origin != text.origin
                || old.scale != text.scale
                || old.custom_links != text.custom_links
                || disabled[0] != disabled[1];
            if (layout_changed || old.selection != text.selection)
                && !changed.iter().any(|node| node.id == id)
            {
                changed.push(current.nodes.iter().find(|node| node.id == id)?);
            }
            (exposed.contains(&id) && changed.iter().any(|node| node.id == id)).then(|| {
                (
                    id,
                    old,
                    text,
                    layout_changed,
                    disabled,
                    self::text::projected_runs(text),
                )
            })
        }
        (None, None) => None,
        _ => return None,
    };
    let mut input_runs = Vec::new();
    let mut nodes: Vec<_> = changed
        .into_iter()
        .filter(|node| exposed.contains(&node.id))
        .map(|semantic| {
            let mut node = accesskit_node_with_offset(semantic, scale, offset, Some(&exposed));
            if let Some((id, _, text, _, _, runs)) = &hosted
                && *id == semantic.id
            {
                self::text::attach(&mut node, text, runs);
            } else if let Some(text) = text::input(current, semantic.id) {
                text::attach_input_runs(
                    &mut node,
                    &mut input_runs,
                    text,
                    Some(&previous.input_text[&semantic.id]),
                    scale,
                    offset,
                );
            }
            (NodeId(semantic.id), node)
        })
        .collect();
    nodes.extend(input_runs);
    if let Some((_, old, text, true, disabled, runs)) = &hosted {
        nodes.extend(self::text::changed_runs(
            old, text, runs, scale, offset, *disabled,
        ));
    }
    Some(TreeUpdate {
        nodes,
        tree: None,
        tree_id: TreeId::ROOT,
        focus: current
            .focus
            .filter(|id| exposed.contains(id))
            .map(NodeId)
            .unwrap_or(ROOT_ID),
    })
}

fn incremental_tree_update(
    previous: &SemanticSnapshot,
    current: &SemanticSnapshot,
    scale: f64,
    offset: [f64; 2],
) -> Option<TreeUpdate> {
    // Switching coordinate modes requires sending every node so inherited
    // transforms and local bounds change together.
    #[cfg(target_os = "linux")]
    match (
        bounds::supports_relative(previous),
        bounds::supports_relative(current),
    ) {
        (true, true) => return bounds::focus_only_update(previous, current),
        (false, false) => {}
        _ => return None,
    }
    update_stable_tree(previous, current, scale, offset)
}

struct Handler {
    wake: plico_renderer::WakeCallback,
    events: Arc<Mutex<Vec<AccessKitEvent>>>,
}

impl EventHandler for Handler {
    fn handle_accesskit_event(&self, event: AccessKitEvent) {
        if let Ok(mut events) = self.events.lock() {
            events.push(event);
        }
        (self.wake)();
    }
}

/// Owns the platform adapter for Plico's semantic tree.
pub struct AccessibilityState {
    adapter: Option<Adapter>,
    events: Arc<Mutex<Vec<AccessKitEvent>>>,
    title: String,
    title_changed: bool,
    snapshot: Option<Arc<SemanticSnapshot>>,
    content_offset: [f64; 2],
    active: bool,
    initialize_pending: bool,
    announcements: Vec<String>,
    live_regions: LiveRegions,
    next_announcement_id: u64,
    published_announcements: bool,
    last_published: Option<(PublicationGeometry, Option<Arc<SemanticSnapshot>>)>,
}

impl AccessibilityState {
    /// Attach an AccessKit adapter to `window` without publishing a tree yet.
    #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
    pub fn new(window: Arc<dyn Window>, title: String) -> Self {
        let raw = window
            .window_handle()
            .expect("winit window must expose a raw window handle")
            .as_raw();
        Self::attach(raw, title, Arc::new(move || window.request_redraw()))
    }

    pub(crate) fn attach(
        raw: raw_window_handle::RawWindowHandle,
        mut title: String,
        wake: plico_renderer::WakeCallback,
    ) -> Self {
        title.retain(|ch| ch != '\0');
        let events = Arc::new(Mutex::new(Vec::new()));
        // Respect the session's explicit AT-SPI opt-out before connecting to
        // D-Bus. Otherwise AccessKit can activate a bus even without a reader.
        let disabled = cfg!(target_os = "linux")
            && std::env::var_os("NO_AT_BRIDGE").as_deref() == Some(std::ffi::OsStr::new("1"));
        let adapter = (!disabled).then(|| {
            let handler = Arc::new(Handler {
                wake,
                events: events.clone(),
            });
            Adapter::with_combined_handler(raw, handler)
        });
        Self {
            adapter,
            events,
            title,
            title_changed: false,
            snapshot: None,
            content_offset: [0., 0.],
            active: false,
            initialize_pending: false,
            announcements: Vec::new(),
            live_regions: LiveRegions::default(),
            next_announcement_id: u64::MAX,
            published_announcements: false,
            last_published: None,
        }
    }

    /// Forward window focus, movement, and resize changes to AccessKit.
    #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
    pub fn process_window_event(&mut self, window: &dyn Window, event: &WindowEvent) {
        match event {
            WindowEvent::Focused(focused) => self.set_focus(*focused),
            WindowEvent::Moved(_) | WindowEvent::SurfaceResized(_) => {
                self.update_window_bounds(window)
            }
            _ => {}
        }
    }

    pub(crate) fn set_focus(&mut self, focused: bool) {
        if let Some(adapter) = &mut self.adapter {
            adapter.set_focus(focused);
        }
    }

    pub(crate) fn set_title(&mut self, title: &str) {
        let title = if title.contains('\0') {
            std::borrow::Cow::Owned(title.replace('\0', ""))
        } else {
            std::borrow::Cow::Borrowed(title)
        };
        if self.title != title {
            self.title = title.into_owned();
            self.title_changed = true;
        }
    }

    /// Replace the immutable semantic projection used by the next publication.
    pub fn set_snapshot(&mut self, snapshot: Option<Arc<SemanticSnapshot>>) {
        self.set_snapshot_with_offset(snapshot, [0., 0.]);
    }

    pub(crate) fn set_snapshot_with_offset(
        &mut self,
        snapshot: Option<Arc<SemanticSnapshot>>,
        content_offset: [f64; 2],
    ) {
        self.snapshot = snapshot;
        self.content_offset = content_offset;
    }

    pub(crate) fn queue_announcements(&mut self, announcements: Vec<String>) {
        if self.active {
            self.announcements.extend(announcements);
        }
    }

    /// Consume activation lifecycle events before a frame is built and report
    /// whether the frame source should produce semantic data.
    pub fn prepare_frame(&mut self) -> bool {
        if let Ok(mut events) = self.events.lock() {
            events.retain(|event| match event {
                AccessKitEvent::InitialTreeRequested => {
                    self.active = true;
                    self.initialize_pending = true;
                    false
                }
                AccessKitEvent::AccessibilityDeactivated => {
                    self.active = false;
                    self.initialize_pending = false;
                    self.snapshot = None;
                    self.last_published = None;
                    self.announcements.clear();
                    self.live_regions = LiveRegions::default();
                    self.published_announcements = false;
                    false
                }
                AccessKitEvent::ActionRequested(_) => true,
            });
        }
        self.active
    }

    /// Drain supported platform actions for routing back to the frame source.
    pub fn take_actions(&mut self) -> Vec<SemanticAction> {
        let published = self
            .last_published
            .as_ref()
            .and_then(|(_, snapshot)| snapshot.as_deref());
        self.events
            .lock()
            .map(|mut events| {
                let mut actions = Vec::new();
                events.retain(|event| {
                    let AccessKitEvent::ActionRequested(request) = event else {
                        return true;
                    };
                    let target = request.target_node.0;
                    let action = match request.action {
                        Action::SetTextSelection => match &request.data {
                            Some(ActionData::SetTextSelection(selection)) => {
                                published.and_then(|snapshot| {
                                    text::selection_action(snapshot, target, *selection)
                                })
                            }
                            _ => None,
                        },
                        Action::SetValue => match &request.data {
                            Some(ActionData::NumericValue(value)) if value.is_finite() => {
                                Some(SemanticAction::SetNumericValue {
                                    target,
                                    value: *value,
                                })
                            }
                            data => text_replacement(target, TextReplacement::All, data.as_ref()),
                        },
                        Action::ReplaceSelectedText => text_replacement(
                            target,
                            TextReplacement::Selection,
                            request.data.as_ref(),
                        ),
                        Action::Increment => Some(SemanticAction::Increment { target }),
                        Action::Decrement => Some(SemanticAction::Decrement { target }),
                        Action::Click => published
                            .and_then(|snapshot| text::link_action(snapshot, request.target_node))
                            .or(Some(SemanticAction::Click { target })),
                        Action::Focus => Some(SemanticAction::Focus { target }),
                        Action::Blur => Some(SemanticAction::Blur { target }),
                        Action::ScrollIntoView => Some(SemanticAction::ScrollIntoView { target }),
                        Action::Expand | Action::Collapse => Some(SemanticAction::SetExpanded {
                            target,
                            expanded: request.action == Action::Expand,
                        }),
                        _ => None,
                    };
                    actions.extend(action);
                    false
                });
                actions
            })
            .unwrap_or_default()
    }

    /// Publish changes to the last active snapshot, including focus-only updates.
    #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
    pub fn publish_root(&mut self, window: &dyn Window) {
        self.update_window_bounds(window);
        self.publish_geometry(window.surface_size().cast::<f64>(), window.scale_factor());
    }

    #[cfg(all(
        any(target_os = "linux", target_os = "windows", target_os = "macos"),
        feature = "wgpu"
    ))]
    pub(crate) fn publish_native(&mut self, metrics: plico_renderer::WindowMetrics) {
        let size = dpi::PhysicalSize::new(
            f64::from(metrics.physical_width),
            f64::from(metrics.physical_height),
        );
        if let Some(adapter) = &mut self.adapter {
            let bounds = Rect::from_origin_size((0., 0.), (size.width, size.height));
            adapter.set_window_bounds(bounds, bounds);
        }
        self.publish_geometry(size, metrics.scale_factor);
    }

    fn publish_geometry(&mut self, size: dpi::PhysicalSize<f64>, scale: f64) {
        let Some(adapter) = self.adapter.as_mut().filter(|_| self.active) else {
            return;
        };
        let requested = std::mem::take(&mut self.initialize_pending);
        let title = &self.title;
        let title_changed = &mut self.title_changed;
        let snapshot = self.snapshot.clone();
        let offset = self.content_offset;
        let key = publication_geometry(size.width as u32, size.height as u32, scale, offset);
        let published = &mut self.last_published;
        let announcements = &mut self.announcements;
        let published_announcements = &mut self.published_announcements;
        let next_announcement_id = &mut self.next_announcement_id;
        let live_regions = &mut self.live_regions;
        let announce_update = *published_announcements || !announcements.is_empty();
        if !requested
            && !announce_update
            && !*title_changed
            && let Some((last_key, previous)) = published.as_ref()
            && *last_key == key
            && match (previous, &snapshot) {
                (Some(old), Some(new)) => Arc::ptr_eq(old, new),
                (None, None) => true,
                _ => false,
            }
        {
            return;
        }
        adapter.update_if_active(move || {
            let mut messages = LiveAnnouncements {
                polite: std::mem::take(announcements),
                ..Default::default()
            };
            if let Some(tree) = &snapshot {
                let mut live = live_regions.update_shared(tree);
                messages.polite.append(&mut live.polite);
                messages.assertive = live.assertive;
            } else if published.as_ref().is_some_and(|(_, tree)| tree.is_some()) {
                live_regions.update(&SemanticSnapshot::default());
            }
            let has_messages = !messages.polite.is_empty() || !messages.assertive.is_empty();
            #[cfg(target_os = "linux")]
            let relative = snapshot.as_deref().is_some_and(bounds::supports_relative);
            let incremental = published.as_ref().and_then(|(last_key, previous)| {
                if requested
                    || announce_update
                    || has_messages
                    || *title_changed
                    || *last_key != key
                {
                    return None;
                }
                incremental_tree_update(previous.as_deref()?, snapshot.as_deref()?, scale, offset)
            });
            let mut update = incremental.unwrap_or_else(|| {
                root_update_with_offset(
                    title.clone(),
                    size.width,
                    size.height,
                    scale,
                    offset,
                    requested,
                    snapshot.as_deref(),
                )
            });
            #[cfg(target_os = "linux")]
            if relative {
                bounds::make_relative(&mut update);
            }
            *published_announcements = has_messages;
            *title_changed = false;
            append_announcements(&mut update, messages, next_announcement_id);
            *published = Some((key, snapshot));
            update
        });
    }

    #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
    fn update_window_bounds(&mut self, window: &dyn Window) {
        let Some(adapter) = &mut self.adapter else {
            return;
        };
        let outer_origin: (_, _) = window
            .outer_position()
            .unwrap_or_default()
            .cast::<f64>()
            .into();
        let outer_size: (_, _) = window.outer_size().cast::<f64>().into();
        let inner_origin: (_, _) = window.surface_position().cast::<f64>().into();
        let inner_size: (_, _) = window.surface_size().cast::<f64>().into();
        adapter.set_window_bounds(
            Rect::from_origin_size(outer_origin, outer_size),
            Rect::from_origin_size(inner_origin, inner_size),
        );
    }
}

#[cfg(test)]
mod tests;
