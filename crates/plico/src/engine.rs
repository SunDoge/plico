use crate::{Entity, Theme, arena::Arena, model::*, ui::UiContext};
use std::{
    borrow::Cow,
    cell::RefCell,
    collections::{HashMap, HashSet, VecDeque},
};

mod drag_contact;
#[cfg(test)]
mod focus_path_tests;
mod hover_regions;
mod popup_anchors;
mod view_observers;
pub use drag_contact::DragContact;
use drag_contact::DragHistory;

pub(crate) type PasteHandler = std::rc::Rc<dyn Fn(&str) -> bool>;

#[derive(PartialEq, Eq)]
pub(crate) struct ValidationError {
    pub field: Option<Entity>,
    pub message: String,
}

/// Host input routed to a collection independently of its mounted items.
#[doc(hidden)]
pub enum CollectionEvent {
    /// An absolute accessibility edit on a spin button with custom arrow handling.
    SetNumericValue(f64),
    Key(crate::KeyEvent),
    Rename,
    RenameClick {
        after: Option<std::time::Duration>,
    },
    Activate {
        index: usize,
        modifiers: crate::Modifiers,
        submitted: bool,
    },
    ReorderStarted(usize),
    DragRows(usize),
    ReorderMoved(Option<[f32; 2]>),
    ReorderFinished(Option<[f32; 2]>),
    ReorderRowsFinished(Option<usize>),
    Disclosure {
        index: usize,
        expanded: Option<bool>,
        recursive: bool,
    },
    TreeExpansion(bool),
    TableColumn {
        column: u64,
        input: TableColumnInput,
    },
    TableHeaderMenu {
        column: Option<u64>,
    },
    TableCellMenu {
        row: usize,
        column: u64,
    },
    TableCell {
        row: usize,
        column: u64,
        input: TableCellInput,
    },
}

#[doc(hidden)]
pub enum TableColumnInput {
    Sort(crate::Modifiers),
    SelectAll,
    Fit(f32),
    Drag {
        resize: bool,
        delta: f32,
        finished: bool,
    },
    Cancel,
}

#[doc(hidden)]
pub enum TableCellInput {
    Select {
        modifiers: crate::Modifiers,
    },
    Submit,
    Drag {
        from_row: usize,
        from_column: u64,
        modifiers: crate::Modifiers,
    },
    EndDrag,
}

/// Minimal application UI contract: a theme and immediate declarations.
///
/// Simple components remain ordinary Rust functions. Use `plico_dev::App` when
/// the root also needs checkpoint, service, or development-host integration.
pub trait View {
    fn theme(&self) -> crate::Theme;
    fn show(&mut self, ui: &mut crate::UiContext<'_>);
}
pub(crate) struct FocusRequest {
    pub(crate) target: Entity,
    from_pointer: bool,
}

/// Single-threaded, retained storage behind an immediate declaration API.
pub struct Engine {
    pub(crate) predictive_back: crate::router::PredictiveBack,
    pub(crate) inspector_performance: Option<Box<crate::widgets::inspector::performance::History>>,
    pub(crate) picker: crate::picking::ElementPicker,
    pub(crate) nodes: Arena<Node>,
    lookup: HashMap<Identity, Entity>,
    pub(crate) root: Entity,
    root_overlay_count: usize,
    root_popup_candidates: popup_anchors::RootPopupCandidates,
    popup_anchors: popup_anchors::PopupAnchors,
    pub(crate) epoch: u64,
    pub(crate) stats: FrameStats,
    pub(crate) error: Option<FrameError>,
    pub(crate) declaration_issues: VecDeque<FrameError>,
    declarations: Vec<(Entity, Entity)>,
    pub(crate) accessibility: crate::accessibility::Accessibility,
    pub(crate) locals: crate::local::LocalStore,
    pub(crate) notifications: crate::rebuild::Notifications,
    pub(crate) storage: crate::storage::StateStorage,
    removed: Vec<Entity>,
    /// Entities removed since the last drain, kept across declaration passes so
    /// a host syncing once after a settle loop still sees every removal.
    removed_since_sync: Vec<Entity>,
    unmatched_clicks: Vec<Vec<crate::PathKey>>,
    unmatched_values: Vec<(Vec<crate::PathKey>, f64)>,
    settle_dirty: Vec<Entity>,
    settle_node_changes: HashMap<Entity, StyleDiff>,
    settle_changes: Changes,
    dirty_nodes: Vec<Entity>,
    node_changes: Vec<NodeChange>,
    hovered: Option<Entity>,
    hovered_path: Option<Vec<crate::PathKey>>,
    /// Entity the primary pointer press started on; None when no button is down.
    pressed: Option<Entity>,
    pointer_press: Option<(Entity, crate::Modifiers)>,
    pointer_press_fraction: Option<[f32; 2]>,
    /// Original contact position and time retained when a parent takes over a drag.
    drag_contacts: HashMap<Entity, DragHistory>,
    /// Host pointer position in window logical pixels; None outside the window.
    pointer_position: Option<(f64, f64)>,
    pointer_observed: std::cell::Cell<bool>,
    hover_regions: RefCell<hover_regions::HoverRegions>,
    pointer_regions: std::cell::RefCell<HashMap<Entity, Option<[f32; 2]>>>,
    pub(crate) gesture_inputs: usize,
    pub(crate) gestures: HashMap<Entity, Vec<crate::GestureInput>>,
    pointer_releases: HashMap<Entity, [f32; 2]>,
    clicks: Vec<Entity>,
    deferred_clicks: Vec<Entity>,
    collection_events: HashMap<Entity, Vec<CollectionEvent>>,
    pub(crate) scoped_shortcuts: HashMap<Entity, &'static [crate::Shortcut]>,
    pub(crate) pending_shortcut: Option<(Entity, crate::Shortcut)>,
    pub(crate) collection_shortcuts: HashMap<Entity, CollectionShortcuts>,
    pub(crate) accessible_values: HashMap<Entity, String>,
    accessible_metadata: HashMap<Entity, crate::AccessibilityMetadata>,
    pub(crate) active_descendants: HashMap<Entity, Entity>,
    announcements_enabled: bool,
    accessibility_announcements: Vec<String>,
    pub(crate) haptics: VecDeque<crate::HapticFeedback>,
    external_urls: VecDeque<String>,
    pub(crate) clipboard_writes: VecDeque<String>,
    bitmaps: HashMap<Entity, crate::Bitmap>,
    pub(crate) view_handlers: HashMap<Entity, (u64, crate::ViewInputHandler)>,
    pub(crate) drawings: HashMap<Entity, crate::drawing::RetainedDrawing>,
    pub(crate) drawing_animations: HashMap<Entity, crate::drawing::DrawingAnimation>,
    pub(crate) retained_drawing_animation: bool,
    pub(crate) tooltips: HashMap<Entity, String>,
    pub(crate) embedded_views: HashMap<Entity, crate::EmbeddedViewKey>,
    inline_links: HashMap<Entity, (Vec<u32>, std::sync::Arc<[crate::InlineLink]>)>,
    next_inline_link: u32,
    inline_link_activations: HashMap<Entity, Vec<crate::InlineLinkActivation>>,
    pub(crate) inline_tooltip_request: Option<crate::TooltipPreviewRequest>,
    pub(crate) inline_tooltip_portal: Option<(u64, Entity)>,
    pub(crate) inline_link_menus: HashMap<Entity, crate::InlineLinkMenuBuilder>,
    pub(crate) inline_link_menu_selections: HashMap<Entity, Vec<crate::InlineLinkMenuSelection>>,
    pub(crate) selection_copy: HashMap<Entity, crate::selection::SelectionCopy>,
    pub(crate) selection_menu_labels: HashMap<Entity, crate::selection::SelectionMenuLabels>,
    pub(crate) text_edit_menu_slot: Option<Key>,
    pub(crate) text_edit_menu_labels: HashMap<Entity, crate::TextEditMenuLabels>,
    scroll_states: HashMap<Entity, (crate::ScrollState, std::cell::Cell<bool>)>,
    pub(crate) collection_rename: HashMap<Entity, usize>,
    pub(crate) collection_edits: HashMap<Entity, (Entity, Entity)>,
    collection_drag_count: Option<(Entity, usize)>,
    pub(crate) native_drag: crate::native_drag::NativeDrag,
    pub(crate) drag_drop: crate::drag_drop::DragDrop,
    toolbar_overflow: HashMap<Entity, Vec<Entity>>,
    secondary_clicks: Vec<Entity>,
    pub(crate) context_menu_request: Option<crate::ContextMenuInvocation>,
    pub(crate) anchored_menu_owner: Option<Entity>,
    pub(crate) menu_keyboard_focus: Option<(Entity, crate::MenuKeyboardFocus)>,
    pub(crate) context_menu_selections: Vec<(Entity, crate::ContextMenuSelection)>,
    click_paths: Vec<Vec<crate::PathKey>>,
    values: Vec<(Entity, f64)>,
    high_values: Vec<(Entity, f64)>,
    pub(crate) range_thumbs: HashMap<Entity, [Entity; 2]>,
    value_paths: Vec<(Vec<crate::PathKey>, f64)>,
    pub(crate) inputs: HashMap<Entity, (crate::TextBuffer, String, (u64, u64))>,
    pub(crate) input_paste_handlers: HashMap<Entity, PasteHandler>,
    pub(crate) validation_errors: HashMap<Entity, ValidationError>,
    text_input_clients: HashMap<Entity, crate::TextInputBinding>,
    next_text_client_id: u64,
    pub(crate) focus_request: Option<FocusRequest>,
    pub(crate) autofocus_request: Option<Entity>,
    reveal_requests: Vec<(Entity, crate::ScrollIntoViewOptions)>,
    focused: Option<Entity>,
    focus_path: RefCell<Vec<Identity>>,
    popup_highlight: Option<Entity>,
    focus_visible: bool,
    pub(crate) virtual_snap_rebases: HashSet<Entity>,
    pub(crate) virtual_snap_targets_changed: bool,
    pub(crate) virtual_snap_rows: HashMap<Entity, crate::virtual_list::VirtualSnapRows>,
    pub(crate) scroll_requests: HashMap<Entity, f32>,
    pub(crate) inline_scroll_requests: HashMap<Entity, f32>,
    horizontal_pan: HashMap<Entity, Vec<(f32, f32)>>,
    scroll_viewports: HashMap<Entity, [f32; 2]>,
    inline_scroll_viewports: HashMap<Entity, [f32; 2]>,
    layout_sizes: HashMap<Entity, [f32; 2]>,
    box_observers: RefCell<HashSet<Entity>>,
    resolved_boxes: HashMap<Entity, crate::ResolvedBoxModel>,
    grid_observers: RefCell<HashSet<Entity>>,
    resolved_grids: HashMap<Entity, crate::ResolvedGridTracks>,
    layout_size_observers: RefCell<HashSet<Entity>>,
    presentation_bounds: HashMap<Entity, [f32; 4]>,
    pub(crate) shared_elements: HashMap<Entity, (Key, crate::Animation)>,
    presentation_observers: RefCell<HashSet<Entity>>,
    visibility_observers: RefCell<HashSet<Entity>>,
    clipped_observers: HashSet<Entity>,
    view_observers: RefCell<HashMap<Entity, Vec<view_observers::ViewObservation>>>,
    scroll_paths: Vec<(Vec<crate::PathKey>, [f32; 2])>,
    width: f32,
    height: f32,
    theme: Theme,
    requested_theme: Theme,
    display_preferences: crate::DisplayPreferences,
    safe_area: crate::Edges<f32>,
    device_scale: f64,
    device_scale_observed: std::cell::Cell<bool>,
    window_active: bool,
    window_occluded: bool,
    theme_dirty: bool,
    viewport_dirty: bool,
    pub(crate) changes: Changes,
    pub(crate) time: crate::FrameTime,
    pub(crate) format_buffer: String,
    pub(crate) memos: crate::memo::MemoStore,
    memo_stack: Vec<(Entity, Entity)>,
    /// Host-owned inputs and environment observed by declarations.
    pub(crate) declaration_context_revision: std::cell::Cell<u64>,
    /// Whether the preceding declaration requested another pass.
    pub(crate) replaying_view_change: bool,
    pub(crate) memo_deadline_due: bool,
    pub(crate) animation_requests: u64,
}
impl Default for Engine {
    fn default() -> Self {
        let mut nodes = Arena::default();
        let placeholder = Entity::default();
        let root = nodes.insert(Node::new(
            Identity {
                parent: placeholder,
                key: Key::Static("root"),
                scope: 0,
            },
            Kind::Root,
        ));
        Self {
            nodes,
            lookup: HashMap::new(),
            root,
            root_overlay_count: 0,
            root_popup_candidates: Default::default(),
            popup_anchors: Default::default(),
            predictive_back: Default::default(),
            epoch: 0,
            stats: FrameStats::default(),
            error: None,
            declaration_issues: VecDeque::new(),
            declarations: Vec::new(),
            accessibility: Default::default(),
            locals: Default::default(),
            notifications: Default::default(),
            storage: Default::default(),
            removed: Vec::new(),
            removed_since_sync: Vec::new(),
            unmatched_clicks: Vec::new(),
            unmatched_values: Vec::new(),
            settle_dirty: Vec::new(),
            settle_node_changes: HashMap::new(),
            settle_changes: Changes::empty(),
            dirty_nodes: Vec::new(),
            node_changes: Vec::new(),
            hovered: None,
            hovered_path: None,
            pressed: None,
            pointer_press: None,
            pointer_press_fraction: None,
            drag_contacts: HashMap::new(),
            pointer_position: None,
            pointer_observed: std::cell::Cell::new(false),
            hover_regions: Default::default(),
            pointer_regions: Default::default(),
            gesture_inputs: 0,
            gestures: HashMap::new(),
            pointer_releases: HashMap::new(),
            clicks: Vec::new(),
            deferred_clicks: Vec::new(),
            collection_events: HashMap::new(),
            scoped_shortcuts: HashMap::new(),
            pending_shortcut: None,
            collection_shortcuts: HashMap::new(),
            accessible_values: HashMap::new(),
            accessible_metadata: HashMap::new(),
            active_descendants: HashMap::new(),
            announcements_enabled: false,
            accessibility_announcements: Vec::new(),
            haptics: VecDeque::new(),
            external_urls: VecDeque::new(),
            clipboard_writes: VecDeque::new(),
            bitmaps: HashMap::new(),
            view_handlers: HashMap::new(),
            drawings: HashMap::new(),
            drawing_animations: HashMap::new(),
            retained_drawing_animation: false,
            tooltips: HashMap::new(),
            embedded_views: HashMap::new(),
            inline_links: HashMap::new(),
            next_inline_link: 1,
            inline_link_activations: HashMap::new(),
            inline_tooltip_request: None,
            inline_tooltip_portal: None,
            inline_link_menus: HashMap::new(),
            inline_link_menu_selections: HashMap::new(),
            selection_copy: HashMap::new(),
            selection_menu_labels: HashMap::new(),
            text_edit_menu_slot: None,
            text_edit_menu_labels: HashMap::new(),
            scroll_states: HashMap::new(),
            collection_rename: HashMap::new(),
            collection_edits: HashMap::new(),
            collection_drag_count: None,
            drag_drop: Default::default(),
            native_drag: Default::default(),
            toolbar_overflow: HashMap::new(),
            secondary_clicks: Vec::new(),
            context_menu_request: None,
            anchored_menu_owner: None,
            menu_keyboard_focus: None,
            context_menu_selections: Vec::new(),
            click_paths: Vec::new(),
            values: Vec::new(),
            high_values: Vec::new(),
            range_thumbs: HashMap::new(),
            value_paths: Vec::new(),
            inputs: HashMap::new(),
            input_paste_handlers: HashMap::new(),
            validation_errors: HashMap::new(),
            text_input_clients: HashMap::new(),
            next_text_client_id: u64::MAX,
            focus_request: None,
            autofocus_request: None,
            reveal_requests: Vec::new(),
            focused: None,
            focus_path: RefCell::default(),
            popup_highlight: None,
            focus_visible: false,
            scroll_requests: HashMap::new(),
            virtual_snap_rows: HashMap::new(),
            virtual_snap_targets_changed: false,
            virtual_snap_rebases: HashSet::new(),
            inline_scroll_requests: HashMap::new(),
            horizontal_pan: HashMap::new(),
            scroll_viewports: HashMap::new(),
            inline_scroll_viewports: HashMap::new(),
            layout_sizes: HashMap::new(),
            box_observers: Default::default(),
            resolved_boxes: Default::default(),
            inspector_performance: None,
            picker: Default::default(),
            grid_observers: Default::default(),
            resolved_grids: Default::default(),
            layout_size_observers: RefCell::new(HashSet::new()),
            presentation_bounds: HashMap::new(),
            shared_elements: HashMap::new(),
            presentation_observers: RefCell::new(HashSet::new()),
            visibility_observers: Default::default(),
            clipped_observers: Default::default(),
            view_observers: Default::default(),
            scroll_paths: Vec::new(),
            width: 720.,
            height: 820.,
            theme: Theme::default(),
            requested_theme: Theme::default(),
            display_preferences: Default::default(),
            safe_area: Default::default(),
            device_scale: 1.,
            device_scale_observed: Default::default(),
            window_active: true,
            window_occluded: false,
            theme_dirty: false,
            viewport_dirty: true,
            changes: Changes::empty(),
            time: Default::default(),
            format_buffer: String::new(),
            memos: Default::default(),
            memo_stack: Vec::new(),
            declaration_context_revision: std::cell::Cell::new(0),
            replaying_view_change: false,
            memo_deadline_due: false,
            animation_requests: 0,
        }
    }
}
pub(crate) struct CollectionShortcuts {
    pub keys: &'static [&'static str],
    pub characters: CharacterShortcuts,
}

pub(crate) enum CharacterShortcuts {
    None,
    AsciiDigits,
    OneOf([char; 4]),
}

impl CollectionShortcuts {
    fn matches(&self, event: &crate::KeyEvent) -> bool {
        if event.modifiers.is_empty() && self.keys.contains(&event.key.as_str()) {
            return true;
        }
        if !event.modifiers.is_empty() && event.modifiers != crate::Modifiers::SHIFT {
            return false;
        }
        let mut chars = event.key.chars();
        let (Some(first), None) = (chars.next(), chars.next()) else {
            return false;
        };
        match self.characters {
            CharacterShortcuts::None => false,
            CharacterShortcuts::AsciiDigits => first.is_ascii_digit(),
            CharacterShortcuts::OneOf(chars) => chars
                .iter()
                .any(|key| key.to_lowercase().eq(first.to_lowercase())),
        }
    }
}

impl Engine {
    pub(crate) fn bump_declaration_context(&self) {
        self.declaration_context_revision
            .set(self.declaration_context_revision.get().wrapping_add(1));
    }
    /// Serialize only when a host requests a checkpoint, never during normal frames.
    pub fn persisted_snapshot(&self) -> Result<crate::StateStorageSnapshot, crate::StorageError> {
        self.storage.snapshot()
    }
    /// Atomically replace storage. Call before declaring restored UI.
    pub fn restore_persisted(
        &mut self,
        snapshot: crate::StateStorageSnapshot,
    ) -> Result<(), crate::StorageError> {
        self.storage.restore(snapshot)
    }
    /// Export storage bytes for host-managed local storage or disk files.
    pub fn dump_persisted(&self) -> Result<Vec<u8>, crate::StorageError> {
        rmp_serde::to_vec_named(&self.persisted_snapshot()?)
            .map_err(|source| crate::StorageError::Encode { source })
    }
    /// Decode and validate before replacing live storage; malformed input is atomic.
    pub fn load_persisted(&mut self, bytes: &[u8]) -> Result<(), crate::StorageError> {
        let snapshot = rmp_serde::from_slice(bytes)
            .map_err(|source| crate::StorageError::Decode { source })?;
        self.restore_persisted(snapshot)
    }
    pub fn clear_persisted(&mut self) {
        self.storage.clear();
    }
    /// Per-slot migration failures; only incompatible slots are reset.
    pub fn take_persisted_resets(&mut self) -> Vec<String> {
        self.storage.take_resets()
    }

    /// Accessible name: explicit text wins; composable buttons derive it from text descendants.
    pub fn accessible_name(&self, entity: Entity) -> Option<Cow<'_, str>> {
        if let Some(label) = self.accessible_label_source(entity)
            && let Some(name) = self.accessibility_reference_text(label)
        {
            return Some(name);
        }
        self.declared_accessible_name(entity)
    }

    /// Reference supplying this node's name, if it has one.
    pub fn accessible_label_source(&self, entity: Entity) -> Option<Entity> {
        self.accessibility_relations(entity)
            .and_then(|relations| relations.labelled_by)
            .or_else(|| match self.nodes.get(entity)?.field_binding.as_deref()? {
                crate::model::FieldBinding::Control { name_from, .. } => *name_from,
                _ => None,
            })
    }

    pub(crate) fn declared_accessible_name(&self, entity: Entity) -> Option<Cow<'_, str>> {
        let node = self.nodes.get(entity)?;
        if let Some(label) = node.semantic_label.as_deref() {
            return Some(Cow::Borrowed(label));
        }
        if matches!(
            node.kind,
            Kind::Svg | Kind::Shader | Kind::Image | Kind::TooltipAnchor
        ) {
            return None;
        }
        if !node.text.is_empty() {
            return Some(Cow::Borrowed(&node.text));
        }
        if node.kind != Kind::ButtonBase {
            return None;
        }
        fn append(engine: &Engine, entity: Entity, text: &mut String) {
            let Some(node) = engine.nodes.get(entity) else {
                return;
            };
            if node.kind == Kind::Text && !node.text.is_empty() {
                if !text.is_empty() {
                    text.push(' ');
                }
                text.push_str(&node.text);
            }
            for child in &node.children {
                append(engine, *child, text);
            }
        }
        let mut text = String::new();
        for child in &node.children {
            append(self, *child, &mut text);
        }
        (!text.is_empty()).then_some(Cow::Owned(text))
    }

    /// The focus the backend last synchronized, for widgets and tests that
    /// report a focused state in the same frame.
    pub fn focused(&self) -> Option<Entity> {
        self.focused
    }
    /// Return the focused entity when it belongs to `ancestor`'s retained
    /// subtree. Router page hosts use this before making a page inert so Back
    /// can restore the same control.
    pub(crate) fn focused_within_entity(&self, ancestor: Entity) -> Option<Entity> {
        let focused = self.focused?;
        let mut current = focused;
        loop {
            if current == ancestor {
                return Some(focused);
            }
            let node = self.nodes.get(current)?;
            if current == self.root || node.identity.parent == current {
                return None;
            }
            current = node.identity.parent;
        }
    }
    /// Whether the last synchronized focus belongs to this exact scoped container.
    pub(crate) fn focus_within(&self, identity: Identity) -> bool {
        let Some(focused) = self.focused else {
            return false;
        };
        let mut path = self.focus_path.borrow_mut();
        if path.is_empty() {
            // Retained identities include the parent. Reordering siblings
            // leaves this path intact; removal or refocusing invalidates it.
            let mut entity = focused;
            while let Some(node) = self.nodes.get(entity) {
                path.push(node.identity);
                if entity == self.root {
                    break;
                }
                entity = node.identity.parent;
            }
        }
        // Only one child of each parent can belong to a focus path.
        path.iter()
            .rev()
            .find(|node| node.parent == identity.parent)
            .is_some_and(|node| *node == identity)
    }
    pub(crate) fn visible_focus_within(&self, identity: Identity) -> bool {
        self.focus_visible && self.focus_within(identity)
    }

    pub(crate) fn focus_visible_at(&self, entity: Entity) -> bool {
        self.focus_visible && self.focused == Some(entity)
    }
    /// Synchronize the backend-owned focus into the declaration engine.
    #[doc(hidden)]
    pub fn set_focused(&mut self, focused: Option<Entity>) {
        self.set_focus_state(focused, false);
    }
    /// Synchronize focus and its keyboard-visible state in one update.
    #[doc(hidden)]
    pub fn set_focus_state(&mut self, focused: Option<Entity>, visible: bool) {
        if self.focused != focused || self.focus_visible != visible {
            self.bump_declaration_context();
        }
        if self.focused != focused {
            self.focus_path.get_mut().clear();
            if let Some(old) = self.focused {
                self.send_view_input(old, crate::ViewInput::Blur);
            }
        }
        self.focused = focused;
        self.focus_visible = visible;
    }
    /// Synchronize the active option of an anchored listbox into declarations.
    #[doc(hidden)]
    pub fn set_popup_highlight(&mut self, option: Option<Entity>) -> bool {
        if self.popup_highlight == option {
            return false;
        }
        self.popup_highlight = option;
        self.bump_declaration_context();
        true
    }
    pub(crate) fn popup_highlighted_child(&self, parent: Entity) -> Option<Key> {
        let identity = self.nodes.get(self.popup_highlight?)?.identity;
        (identity.parent == parent).then_some(identity.key)
    }

    pub(crate) fn popup_highlighted(&self, identity: Identity) -> bool {
        self.popup_highlight
            .and_then(|option| self.nodes.get(option))
            .is_some_and(|node| node.identity == identity)
    }
    /// Consume a one-shot native focus request. Invalid/unmounted targets are ignored.
    pub fn take_focus_request(&mut self) -> Option<Entity> {
        self.take_focus_request_with_origin()
            .map(|(target, _)| target)
    }

    /// Consume the focus target and whether it came from a pointer gesture.
    #[doc(hidden)]
    pub fn take_focus_request_with_origin(&mut self) -> Option<(Entity, bool)> {
        let request = self.focus_request.take()?;
        self.nodes.get(request.target)?;
        Some((request.target, request.from_pointer))
    }

    pub(crate) fn request_focus(&mut self, target: Entity) {
        self.focus_request = Some(FocusRequest {
            target,
            from_pointer: false,
        });
    }

    pub(crate) fn request_pointer_focus(&mut self, target: Entity) {
        self.focus_request = Some(FocusRequest {
            target,
            from_pointer: true,
        });
    }

    /// Consume a mount-time focus suggestion separately from an explicit request.
    #[doc(hidden)]
    pub fn take_autofocus_request(&mut self) -> Option<Entity> {
        self.autofocus_request.take()
    }

    pub(crate) fn request_reveal(&mut self, entity: Entity, options: crate::ScrollIntoViewOptions) {
        if let Some(animation) = options.animation {
            animation.validate();
        }
        if let Some((_, previous)) = self
            .reveal_requests
            .iter_mut()
            .find(|(id, _)| *id == entity)
        {
            if options != crate::ScrollIntoViewOptions::default() {
                *previous = options;
            }
        } else {
            self.reveal_requests.push((entity, options));
        }
    }

    #[doc(hidden)]
    pub fn take_reveal_requests(&mut self) -> Vec<(Entity, crate::ScrollIntoViewOptions)> {
        std::mem::take(&mut self.reveal_requests)
    }
    #[doc(hidden)]
    pub fn take_virtual_snap_rebase(&mut self, entity: Entity) -> bool {
        self.virtual_snap_rebases.remove(&entity)
    }

    #[doc(hidden)]
    pub fn take_virtual_snap_targets_changed(&mut self) -> bool {
        std::mem::take(&mut self.virtual_snap_targets_changed)
    }

    /// Consume programmatic scroll requests emitted during declaration.
    pub fn take_scroll_requests(&mut self) -> HashMap<Entity, f32> {
        std::mem::take(&mut self.scroll_requests)
    }

    pub fn take_inline_scroll_requests(&mut self) -> HashMap<Entity, f32> {
        std::mem::take(&mut self.inline_scroll_requests)
    }

    pub(crate) fn bind_scroll(&mut self, entity: Entity, state: Option<crate::ScrollState>) {
        let Some(state) = state else {
            if !self.scroll_states.is_empty() {
                self.scroll_states.remove(&entity);
            }
            return;
        };
        if self
            .scroll_states
            .get(&entity)
            .is_none_or(|(old, _)| !old.same_storage(&state))
        {
            self.scroll_states
                .insert(entity, (state, std::cell::Cell::new(true)));
        }
    }

    #[doc(hidden)]
    pub fn tracked_scrolls(&self) -> impl Iterator<Item = Entity> + '_ {
        self.scroll_states.keys().copied()
    }

    #[doc(hidden)]
    pub fn scroll_state(&self, entity: Entity) -> Option<&crate::ScrollState> {
        self.scroll_states.get(&entity).map(|(state, _)| state)
    }

    #[doc(hidden)]
    pub fn take_scroll_request(
        &self,
        entity: Entity,
    ) -> Option<(&crate::ScrollState, crate::ScrollRequest)> {
        let (state, restore) = self.scroll_states.get(&entity)?;
        Some((state, state.take_request(restore.replace(false))?))
    }

    #[doc(hidden)]
    pub fn report_scroll(&self, entity: Entity, position: crate::ScrollPosition) -> bool {
        let changed = self
            .scroll_states
            .get(&entity)
            .is_some_and(|(state, _)| state.report(position));
        if changed {
            self.bump_declaration_context();
        }
        changed
    }
    /// Host feedback in logical pixels: vertical offset and viewport height.
    pub fn set_scroll_viewport(&mut self, entity: Entity, offset: f32, height: f32) {
        if self.nodes.get(entity).is_some() && offset.is_finite() && height.is_finite() {
            let viewport = [offset.max(0.), height.max(0.)];
            if self.scroll_viewports.get(&entity) != Some(&viewport) {
                self.bump_declaration_context();
                self.scroll_viewports.insert(entity, viewport);
            }
        }
    }
    /// Host feedback in logical pixels: leading-edge offset and viewport width.
    #[doc(hidden)]
    pub fn set_inline_scroll_viewport(&mut self, entity: Entity, viewport: [f32; 2]) -> bool {
        if self.nodes.get(entity).is_none()
            || !viewport.iter().all(|v| v.is_finite() && *v >= 0.)
            || self.inline_scroll_viewports.get(&entity) == Some(&viewport)
        {
            return false;
        }
        self.bump_declaration_context();
        self.inline_scroll_viewports.insert(entity, viewport);
        true
    }
    /// Portable host feedback for modules that reconstruct their engine per call.
    pub fn set_scroll_viewport_paths(&mut self, paths: Vec<(Vec<crate::PathKey>, [f32; 2])>) {
        let paths: Vec<_> = paths
            .into_iter()
            .filter(|(_, v)| v.iter().all(|n| n.is_finite() && *n >= 0.))
            .collect();
        if self.scroll_paths != paths {
            self.bump_declaration_context();
            self.scroll_paths = paths;
        }
    }
    /// Backend query: did this container's declaration read its scroll geometry?
    #[doc(hidden)]
    pub fn observes_scroll(&self, entity: Entity) -> bool {
        self.observes_scroll_axis(entity, 1)
    }
    /// Backend query for scroll feedback on the specified axis (X=0, Y=1).
    #[doc(hidden)]
    pub fn observes_scroll_axis(&self, entity: Entity, axis: usize) -> bool {
        self.nodes
            .get(entity)
            .is_some_and(|node| node.scroll_observed.get()[axis])
    }
    /// Backend query: did this node's declaration read its laid-out size?
    #[doc(hidden)]
    pub fn observes_layout_size(&self, entity: Entity) -> bool {
        self.layout_size_observers.borrow().contains(&entity)
    }
    /// Sparse snapshot used by hosts to feed only nodes that requested size.
    #[doc(hidden)]
    pub fn layout_size_observers(&self) -> Vec<Entity> {
        self.layout_size_observers
            .borrow()
            .iter()
            .copied()
            .collect()
    }
    /// Host feedback for an observed node's border-box size in logical pixels.
    /// Returns whether the value changed enough to require another declaration.
    #[doc(hidden)]
    pub fn set_layout_size(&mut self, entity: Entity, size: [f32; 2]) -> bool {
        if self.nodes.get(entity).is_none()
            || !size.iter().all(|value| value.is_finite() && *value >= 0.)
        {
            return false;
        }
        if self.layout_sizes.get(&entity) == Some(&size) {
            return false;
        }
        self.bump_declaration_context();
        self.layout_sizes.insert(entity, size);
        true
    }
    #[doc(hidden)]
    pub fn box_model_observers(&self) -> Vec<Entity> {
        self.box_observers.borrow().iter().copied().collect()
    }
    #[doc(hidden)]
    pub fn set_resolved_box_model(
        &mut self,
        id: Entity,
        model: Option<crate::ResolvedBoxModel>,
    ) -> bool {
        if self.resolved_boxes.get(&id) == model.as_ref() {
            return false;
        }
        if let Some(model) = model {
            self.resolved_boxes.insert(id, model);
        } else {
            self.resolved_boxes.remove(&id);
        }
        self.bump_declaration_context();
        true
    }
    pub(crate) fn resolved_box_model(&self, id: Entity) -> Option<crate::ResolvedBoxModel> {
        self.nodes.get(id)?;
        self.box_observers.borrow_mut().insert(id);
        self.resolved_boxes.get(&id).copied()
    }

    #[doc(hidden)]
    pub fn grid_track_observers(&self) -> Vec<Entity> {
        self.grid_observers.borrow().iter().copied().collect()
    }

    #[doc(hidden)]
    pub fn set_resolved_grid_tracks(
        &mut self,
        entity: Entity,
        tracks: Option<crate::ResolvedGridTracks>,
    ) -> bool {
        if self.resolved_grids.get(&entity) == tracks.as_ref() {
            return false;
        }
        if let Some(tracks) = tracks {
            self.resolved_grids.insert(entity, tracks);
        } else {
            self.resolved_grids.remove(&entity);
        }
        self.bump_declaration_context();
        true
    }

    pub(crate) fn resolved_grid_tracks(
        &self,
        entity: Entity,
    ) -> Option<&crate::ResolvedGridTracks> {
        if self.nodes.get(entity)?.style.layout.display != crate::Display::Grid {
            return None;
        }
        self.grid_observers.borrow_mut().insert(entity);
        self.resolved_grids.get(&entity)
    }
    pub(crate) fn layout_size(&self, entity: Entity) -> Option<[f32; 2]> {
        if self.nodes.get(entity).is_some() {
            self.layout_size_observers.borrow_mut().insert(entity);
        }
        self.layout_sizes.get(&entity).copied()
    }
    #[doc(hidden)]
    pub fn presentation_observers(&self) -> Vec<Entity> {
        self.presentation_observers
            .borrow()
            .iter()
            .copied()
            .collect()
    }

    /// Visibility-only observers are invalidated when crossing a clip edge,
    /// independently of declarations that observe the full moving rectangle.
    #[doc(hidden)]
    pub fn visibility_observers(&self) -> Vec<Entity> {
        self.visibility_observers.borrow().iter().copied().collect()
    }

    #[doc(hidden)]
    pub fn set_presentation_visible(&mut self, entity: Entity, visible: bool) -> bool {
        let changed = if visible {
            self.clipped_observers.remove(&entity)
        } else {
            self.clipped_observers.insert(entity)
        };
        if !changed {
            return false;
        }
        self.bump_declaration_context();
        true
    }

    pub(crate) fn presentation_visible(&self, entity: Entity) -> bool {
        self.visibility_observers.borrow_mut().insert(entity);
        !self.window_occluded() && !self.clipped_observers.contains(&entity)
    }

    #[doc(hidden)]
    pub fn set_presentation_bounds(&mut self, entity: Entity, bounds: Option<[f32; 4]>) -> bool {
        let bounds = bounds.filter(|rect| rect.iter().all(|v| v.is_finite()));
        if self.presentation_bounds.get(&entity).copied() == bounds {
            return false;
        }
        self.bump_declaration_context();
        if let Some(rect) = bounds {
            self.presentation_bounds.insert(entity, rect);
        } else {
            self.presentation_bounds.remove(&entity);
        }
        true
    }

    pub(crate) fn presentation_bounds(&self, entity: Entity) -> Option<[f32; 4]> {
        if self.nodes.get(entity).is_some() {
            self.presentation_observers.borrow_mut().insert(entity);
        }
        self.presentation_bounds.get(&entity).copied()
    }

    #[doc(hidden)]
    pub fn selection_copy(&self, owner: Entity) -> Option<&crate::selection::SelectionCopy> {
        self.selection_copy.get(&owner)
    }

    #[doc(hidden)]
    pub fn selection_menu_labels(
        &self,
        owner: Entity,
    ) -> Option<&crate::selection::SelectionMenuLabels> {
        self.selection_menu_labels.get(&owner)
    }

    #[doc(hidden)]
    pub fn set_text_edit_menu_slot(&mut self, key: Key) {
        self.text_edit_menu_slot = Some(key);
    }

    #[doc(hidden)]
    pub fn text_edit_menu_labels(&self, entity: Entity) -> Option<&crate::TextEditMenuLabels> {
        self.text_edit_menu_labels.get(&entity)
    }

    /// Opt-in match candidates for the current declaration tree.
    #[doc(hidden)]
    pub fn shared_elements(
        &self,
    ) -> impl ExactSizeIterator<Item = (Entity, Key, crate::Animation)> + '_ {
        self.shared_elements
            .iter()
            .map(|(&entity, &(key, animation))| (entity, key, animation))
    }

    pub(crate) fn scroll_viewport(&self, entity: Entity) -> Option<[f32; 2]> {
        self.observe_scroll_axis(entity, 1);
        self.scroll_viewports.get(&entity).copied().or_else(|| {
            self.scroll_paths
                .iter()
                .find(|(path, _)| self.matches_path(entity, path))
                .map(|(_, viewport)| *viewport)
        })
    }
    pub(crate) fn inline_scroll_viewport(&self, entity: Entity) -> Option<[f32; 2]> {
        self.observe_scroll_axis(entity, 0);
        self.inline_scroll_viewports.get(&entity).copied()
    }
    fn observe_scroll_axis(&self, entity: Entity, axis: usize) {
        if let Some(node) = self.nodes.get(entity) {
            let mut observed = node.scroll_observed.get();
            observed[axis] = true;
            node.scroll_observed.set(observed);
        }
    }
    pub(crate) fn declared_popup_anchor(&self, token: u64) -> Option<Entity> {
        let declared = |entity| {
            self.nodes
                .get(entity)
                .is_some_and(|node| node.touched == self.epoch)
        };
        match self.popup_anchor_candidates(token) {
            [] => None,
            &[anchor] => declared(anchor).then_some(anchor),
            // Preserve arena order when several declarations publish a token.
            _ => self.nodes.iter().find_map(|(entity, node)| {
                (node.style.anchor_id == Some(token) && node.touched == self.epoch)
                    .then_some(entity)
            }),
        }
    }

    pub(crate) fn find_identity(&self, identity: Identity) -> Option<Entity> {
        self.lookup.get(&identity).copied()
    }

    pub(crate) fn hovered_identity(&self, identity: Identity) -> bool {
        self.lookup
            .get(&identity)
            .is_some_and(|id| self.hovered_within(*id))
    }
    pub(crate) fn lookup_shader(&self, identity: Identity) -> Option<u64> {
        self.lookup
            .get(&identity)
            .and_then(|e| self.nodes.get(*e))
            .map(|n| n.style.shader_revision)
    }
    pub(crate) fn pressed_identity(&self, identity: Identity) -> bool {
        self.pressed.is_some() && self.lookup.get(&identity).copied() == self.pressed
    }
    pub(crate) fn lookup_numeric(&self, identity: Identity) -> Option<u64> {
        self.lookup
            .get(&identity)
            .and_then(|e| self.nodes.get(*e))
            .map(|n| n.style.numeric_revision)
    }
    pub(crate) fn set_numeric(&mut self, entity: Entity, range: crate::NumericRange) {
        self.nodes
            .get_mut(entity)
            .unwrap()
            .set_numeric(Some(range), Changes::PAINT);
    }
    /// Window edges covered by system UI, in logical pixels.
    pub fn safe_area(&self) -> crate::Edges<f32> {
        self.safe_area
    }

    /// Keep normal content within the safe area. Absolute overlays still span the window.
    pub fn set_safe_area(&mut self, insets: crate::Edges<f32>) -> bool {
        let [top, right, bottom, left] = insets
            .values()
            .map(|v| if v.is_finite() { v.max(0.) } else { 0. });
        let insets = crate::Edges::new(top, right, bottom, left);
        if self.safe_area == insets {
            return false;
        }
        self.safe_area = insets;
        let root = self.nodes.get_mut(self.root).unwrap();
        root.style.layout.padding = Some(crate::Edges::new(
            crate::px(top),
            crate::px(right),
            crate::px(bottom),
            crate::px(left),
        ));
        root.pending_changes |=
            Changes::LAYOUT | Changes::PAINT | Changes::HIT_TEST | Changes::SEMANTICS;
        self.bump_declaration_context();
        true
    }

    /// Physical pixels per logical pixel for the current presentation.
    pub fn device_scale(&self) -> f64 {
        self.device_scale_observed.set(true);
        self.device_scale
    }
    /// Update a valid host scale, returning whether a declaration observed the old value.
    pub fn set_device_scale(&mut self, scale: f64) -> bool {
        if !scale.is_finite() || scale <= 0. || self.device_scale == scale {
            return false;
        }
        self.device_scale = scale;
        let observed = self.device_scale_observed.take();
        if observed {
            self.bump_declaration_context();
        }
        observed
    }
    pub fn viewport_size(&self) -> [f32; 2] {
        [self.width, self.height]
    }
    pub fn set_viewport(&mut self, width: f32, height: f32) -> Result<(), FrameError> {
        if !height.is_finite() || height <= 0. {
            return Err(FrameError::InvalidViewport);
        }
        self.set_width(width)?;
        self.viewport_dirty |= self.height != height;
        self.height = height;
        Ok(())
    }
    pub fn viewport_width(&self) -> f32 {
        self.width
    }
    pub fn set_width(&mut self, width: f32) -> Result<(), FrameError> {
        if !width.is_finite() || width <= 0. {
            return Err(FrameError::InvalidViewport);
        }
        self.viewport_dirty |= self.width != width;
        self.width = width;
        Ok(())
    }
    pub fn set_theme(&mut self, theme: Theme) {
        self.requested_theme = theme;
        let theme = theme.follow_preferences(self.display_preferences);
        if self.theme != theme {
            self.theme = theme;
            self.theme_dirty = true;
        }
    }
    /// Apply host display preferences. Returns whether declarations must refresh.
    pub fn set_display_preferences(&mut self, preferences: crate::DisplayPreferences) -> bool {
        if self.display_preferences == preferences {
            return false;
        }
        self.display_preferences = preferences;
        self.set_theme(self.requested_theme);
        self.theme_dirty = true;
        true
    }
    /// Host accessibility preferences exposed to custom components.
    pub fn display_preferences(&self) -> crate::DisplayPreferences {
        self.display_preferences
    }
    /// Whether this UI is being presented as the window receiving input.
    pub fn window_active(&self) -> bool {
        self.window_active
    }
    /// Whether the compositor reports the whole window as hidden.
    pub fn window_occluded(&self) -> bool {
        self.window_occluded
    }
    /// Update compositor visibility independently of keyboard focus.
    pub fn set_window_occluded(&mut self, occluded: bool) -> bool {
        if self.window_occluded == occluded {
            return false;
        }
        self.window_occluded = occluded;
        self.bump_declaration_context();
        true
    }
    /// Update the presentation state supplied by the window host.
    pub fn set_window_active(&mut self, active: bool) -> bool {
        if self.window_active == active {
            return false;
        }
        self.window_active = active;
        self.bump_declaration_context();
        true
    }
    pub fn theme(&self) -> Theme {
        self.theme
    }
    pub fn root(&self) -> Entity {
        self.root
    }
    /// Top-level overlay portals in committed paint order.
    #[doc(hidden)]
    pub fn root_overlays(&self) -> &[Entity] {
        if self.root_overlay_count == 0 {
            return &[];
        }
        let children = &self.nodes.get(self.root).unwrap().children;
        &children[children.len() - self.root_overlay_count..]
    }
    /// Find a unique direct child by explicit local key, across component scopes.
    /// Returns None when several scoped instances use that local key.
    pub fn find(&self, parent: Entity, key: impl Into<Key>) -> Option<Entity> {
        let key = key.into();
        let mut matches = self
            .nodes
            .get(parent)?
            .children
            .iter()
            .copied()
            .filter(|child| {
                self.nodes
                    .get(*child)
                    .is_some_and(|node| node.identity.key == key)
            });
        let first = matches.next()?;
        matches.next().is_none().then_some(first)
    }
    /// Edges in declaration order, including replayed memo subtrees.
    pub(crate) fn declaration_edges(&self) -> &[(Entity, Entity)] {
        &self.declarations
    }

    /// Read the stored style for host geometry without resolving field or accessibility state.
    #[doc(hidden)]
    pub fn retained_style(&self, entity: Entity) -> Option<&Style> {
        self.nodes.get(entity).map(|node| &node.style)
    }

    pub fn node(&self, entity: Entity) -> Option<NodeRef<'_>> {
        let n = self.nodes.get(entity)?;
        let mut style = n.style;
        let (mut label_target, field_error, field_hint) = match n.field_binding.as_deref() {
            Some(crate::model::FieldBinding::Caption {
                control, disabled, ..
            }) => {
                if *disabled && !style.disabled {
                    style.opacity *= 0.5;
                    style.disabled = true;
                }
                (*control, None, None)
            }
            Some(crate::model::FieldBinding::Control {
                error,
                hint,
                invalid,
                ..
            }) => {
                style.input_invalid |= invalid;
                (None, *error, *hint)
            }
            None => (None, None, None),
        };
        if let Some((target, disabled)) = self.accessibility.caption(entity) {
            label_target = Some(target);
            if disabled && !style.disabled {
                style.opacity *= 0.5;
                style.disabled = true;
            }
        }
        style.input_invalid |= self
            .accessibility_relations(entity)
            .is_some_and(|relations| relations.invalid);
        Some(NodeRef {
            entity,
            kind: n.kind,
            text: n.semantic_label.as_deref().unwrap_or(&n.text),
            semantic_label: n.semantic_label.as_deref(),
            content: &n.text,
            spans: &n.spans,
            grid: n.grid.as_ref(),
            shader: n.shader.as_ref(),
            numeric: n.numeric,
            semantic_description: n.semantic_description,
            label_target,
            field_control: matches!(
                n.field_binding.as_deref(),
                Some(crate::model::FieldBinding::Control { .. })
            ),
            field_error,
            field_hint,
            style,
            size: n.size,
            children: &n.children,
        })
    }
    pub(crate) fn set_field_binding(
        &mut self,
        entity: Entity,
        binding: Option<crate::model::FieldBinding>,
    ) {
        let Some(node) = self.nodes.get_mut(entity) else {
            return;
        };
        if node.field_binding.as_deref() == binding.as_ref() {
            if let Some(crate::model::FieldBinding::Caption {
                control: Some(control),
                ..
            }) = binding
                && node.pending_changes.contains(Changes::SEMANTICS)
                && let Some(target) = self.nodes.get_mut(control)
            {
                target.pending_changes |= Changes::SEMANTICS;
            }
            return;
        }
        match (node.field_binding.as_mut(), binding) {
            (Some(current), Some(binding)) => **current = binding,
            (_, binding) => node.field_binding = binding.map(Box::new),
        }
        node.pending_changes |= Changes::SEMANTICS | Changes::PAINT | Changes::HIT_TEST;
        let parent = node.identity.parent;
        if let Some(frame) = self.nodes.get_mut(parent)
            && frame.style.input_field_focus
        {
            frame.pending_changes |= Changes::PAINT;
        }
    }

    pub(crate) fn declaration_count(&self) -> usize {
        self.declarations.len()
    }

    pub(crate) fn declarations_since(&self, start: usize) -> impl Iterator<Item = Entity> + '_ {
        self.declarations[start..].iter().map(|&(_, entity)| entity)
    }
    pub(crate) fn set_validation_error(&mut self, entity: Entity, error: Option<ValidationError>) {
        if self.validation_errors.get(&entity) == error.as_ref() {
            return;
        }
        if let Some(error) = error {
            self.validation_errors.insert(entity, error);
        } else {
            self.validation_errors.remove(&entity);
        }
        self.nodes.get_mut(entity).unwrap().pending_changes |= Changes::SEMANTICS;
    }

    /// Validation of an editor that has no enclosing field to display it.
    pub fn standalone_validation_error(&self, entity: Entity) -> Option<&str> {
        let error = self.validation_errors.get(&entity)?;
        error.field.is_none().then_some(error.message.as_str())
    }
    /// Whether this node requested another declaration sample for motion.
    #[doc(hidden)]
    pub fn node_animation_requested(&self, entity: Entity) -> bool {
        self.nodes
            .get(entity)
            .is_some_and(|node| node.animation_requested)
    }

    pub fn time(&self) -> crate::FrameTime {
        self.time
    }
    pub fn set_time(&mut self, time: crate::FrameTime) {
        self.time = time;
    }
    /// Parent identity for retained-runtime adapters.
    #[doc(hidden)]
    pub fn parent(&self, entity: Entity) -> Option<Entity> {
        if entity == self.root {
            None
        } else {
            self.nodes.get(entity).map(|node| node.identity.parent)
        }
    }

    /// Anchor for an open non-modal overlay that can share the owning dialog's input scope.
    #[doc(hidden)]
    pub fn passive_popup_anchor(&self, entity: Entity) -> Option<u64> {
        let node = self.nodes.get(entity)?;
        (node.kind == Kind::Overlay
            && node.style.modal_open
            && (node.style.popup_keeps_focus || node.style.layout.popup_pass_through))
            .then_some(node.style.popup_anchor)
            .flatten()
    }

    /// The selectable row and collection that host an in-place editor.
    #[doc(hidden)]
    pub fn collection_edit_row(&self, entity: Entity) -> Option<(Entity, Entity)> {
        let mut row = None;
        for parent in std::iter::successors(Some(entity), |&id| self.parent(id)) {
            let node = self.nodes.get(parent)?;
            if node.kind == Kind::Collection {
                return row.map(|row| (row, parent));
            }
            if node.kind == Kind::CollectionItem && node.style.selected.is_some() {
                row.get_or_insert(parent);
            }
        }
        None
    }

    /// Resolve the semantic thumb registered by a range slider declaration.
    #[doc(hidden)]
    pub fn range_thumb(&self, owner: Entity, thumb: SliderThumb) -> Option<Entity> {
        let thumbs = self.range_thumbs.get(&owner)?;
        let entity = thumbs[usize::from(thumb == SliderThumb::Maximum)];
        self.nodes
            .get(entity)
            .filter(|node| node.style.slider_thumb == Some(thumb))?;
        Some(entity)
    }

    /// Find the declaring range slider through any intervening layout containers.
    #[doc(hidden)]
    pub fn range_owner(&self, entity: Entity) -> Option<(Entity, SliderThumb)> {
        let thumb = self.nodes.get(entity)?.style.slider_thumb?;
        let mut ancestor = self.parent(entity);
        while let Some(owner) = ancestor {
            if self.range_thumb(owner, thumb) == Some(entity) {
                return Some((owner, thumb));
            }
            ancestor = self.parent(owner);
        }
        None
    }

    /// FrameStats of the most recent declaration pass.
    pub fn last_stats(&self) -> FrameStats {
        self.stats
    }
    /// Nodes whose declared properties changed in the latest successful pass.
    pub fn node_changes(&self) -> &[NodeChange] {
        &self.node_changes
    }
    /// Entities removed since the last drain, accumulated across declaration
    /// passes. Structural hosts call this instead of rescanning the arena;
    /// the simulated-measurement `frame` path clears it per frame instead.
    pub fn take_removed(&mut self) -> Vec<Entity> {
        std::mem::take(&mut self.removed_since_sync)
    }
    /// Consume the removal journal while retaining its allocation for the next batch.
    pub fn drain_removed(&mut self) -> impl Iterator<Item = Entity> + '_ {
        self.removed_since_sync.drain(..)
    }
    /// Path-addressed clicks and values that no declaration consumed. Reload
    /// hosts surface them so identity drift after an edit is observable.
    pub fn take_unmatched_paths(&mut self) -> UnmatchedPaths {
        UnmatchedPaths {
            clicks: std::mem::take(&mut self.unmatched_clicks),
            values: std::mem::take(&mut self.unmatched_values),
        }
    }
    /// Presence exit keeps the last committed child tree, not a fresh
    /// evaluation of application state that may already have been cleared.
    pub(crate) fn retain_exiting_children(&mut self, parent: Entity) {
        let children = self.nodes.get(parent).unwrap().children.clone();
        self.nodes.get_mut(parent).unwrap().declared_children = children.len();
        self.nodes.get_mut(parent).unwrap().retained_exit = true;
        for child in children {
            if self.nodes.get(child).unwrap().touched == self.epoch {
                self.error.get_or_insert(FrameError::DuplicateKey {
                    parent,
                    key: self.nodes.get(child).unwrap().identity.key,
                });
                continue;
            }
            let node = self.nodes.get_mut(child).unwrap();
            node.touched = self.epoch;
            node.retained_exit = true;
            node.wake_at = None;
            node.order_dirty = false;
            self.stats.visited += 1;
            self.declarations.push((parent, child));
            self.retain_exiting_children(child);
        }
    }
    pub(crate) fn try_reuse_memo<D: PartialEq + 'static>(
        &mut self,
        key: crate::memo::MemoKey,
        dependency: &D,
    ) -> bool {
        if self.replaying_view_change
            || self.theme_dirty
            || self.viewport_dirty
            || self.has_pending_declaration_events()
            || self.memo_deadline_due
        {
            return false;
        }
        let context_revision = self.declaration_context_revision.get();
        let Some(hit) = self.memos.hit(key, dependency, context_revision) else {
            return false;
        };
        if hit
            .wake_at
            .is_some_and(|deadline| deadline <= self.time.now)
            || hit.roots.iter().any(|(parent, entity)| {
                self.nodes.get(*parent).is_none() || self.nodes.get(*entity).is_none()
            })
        {
            return false;
        }
        let roots = hit.roots.clone();
        self.locals.touch(&hit.locals, self.epoch);
        self.accessibility
            .declarations
            .extend_from_slice(&hit.relations);
        self.memos.touch(key, self.epoch);
        self.stats.memo_hits += 1;
        self.retain_memo_roots(&roots);
        true
    }
    pub(crate) fn declared_nodes(&self) -> &[(Entity, Entity)] {
        &self.declarations
    }

    pub(crate) fn memo_mark(
        &self,
        parent: Entity,
    ) -> (usize, usize, usize, u64, Option<std::time::Duration>) {
        (
            self.declarations.len(),
            self.locals.access_mark(),
            self.accessibility.declarations.len(),
            self.animation_requests,
            self.nodes.get(parent).and_then(|node| node.wake_at),
        )
    }
    pub(crate) fn store_memo<D: 'static>(
        &mut self,
        key: crate::memo::MemoKey,
        dependency: D,
        mark: (usize, usize, usize, u64, Option<std::time::Duration>),
    ) {
        let (declaration_mark, local_mark, relation_mark, animation_mark, parent_wake_before) =
            mark;
        let declared: HashSet<_> = self.declarations[declaration_mark..]
            .iter()
            .map(|(_, entity)| *entity)
            .collect();
        let roots = self.declarations[declaration_mark..]
            .iter()
            .copied()
            .filter(|(parent, _)| !declared.contains(parent))
            .collect::<std::rc::Rc<[(Entity, Entity)]>>();
        let locals = self.locals.accesses_since(local_mark);
        let parent_wake_after = self.nodes.get(key.parent).and_then(|node| node.wake_at);
        let parent_wake = (parent_wake_after != parent_wake_before)
            .then_some(parent_wake_after)
            .flatten();
        let wake_at = roots
            .iter()
            .filter_map(|(_, entity)| self.subtree_deadline(*entity))
            .chain(parent_wake)
            .min();
        self.memos.insert(
            key,
            crate::memo::MemoSlot {
                dependency: Box::new(dependency),
                roots,
                relations: self.accessibility.declarations[relation_mark..].to_vec(),
                epoch: self.epoch,
                context_revision: self.declaration_context_revision.get(),
                animated: self.animation_requests != animation_mark,
                locals,
                wake_at,
            },
        );
    }
    fn has_pending_declaration_events(&self) -> bool {
        !self.clicks.is_empty()
            || !self.collection_events.is_empty()
            || !self.secondary_clicks.is_empty()
            || self.has_inline_link_activations()
            || !self.inline_link_menu_selections.is_empty()
            || !self.context_menu_selections.is_empty()
            || !self.click_paths.is_empty()
            || !self.values.is_empty()
            || !self.high_values.is_empty()
            || !self.value_paths.is_empty()
    }
    fn subtree_deadline(&self, entity: Entity) -> Option<std::time::Duration> {
        let node = self.nodes.get(entity).unwrap();
        node.children
            .iter()
            .filter_map(|child| self.subtree_deadline(*child))
            .chain(node.wake_at)
            .min()
    }
    fn retain_memo_roots(&mut self, roots: &[(Entity, Entity)]) {
        for &(parent, entity) in roots {
            if !self.retain_memo_node(parent, entity) {
                continue;
            }
            let parent_node = self.nodes.get_mut(parent).unwrap();
            parent_node.order_dirty |=
                parent_node.children.get(parent_node.declared_children) != Some(&entity);
            parent_node.declared_children += 1;
            while let Some((parent, entity)) = self.memo_stack.pop() {
                self.retain_memo_node(parent, entity);
            }
        }
    }

    fn retain_memo_node(&mut self, parent: Entity, entity: Entity) -> bool {
        let node = self.nodes.get_mut(entity).unwrap();
        if node.touched == self.epoch {
            self.error.get_or_insert(FrameError::DuplicateKey {
                parent,
                key: node.identity.key,
            });
            return false;
        }
        node.touched = self.epoch;
        // Descendants of a retained root replay their committed sibling order.
        node.declared_children = node.children.len();
        node.order_dirty = false;
        node.retained_exit = true;
        self.memo_stack
            .extend(node.children.iter().rev().map(|&child| (entity, child)));
        self.declarations.push((parent, entity));
        self.stats.memo_nodes += 1;
        true
    }
    pub fn dirty_nodes(&self) -> &[Entity] {
        &self.dirty_nodes
    }
    pub fn presence_deadline(&self) -> Option<std::time::Duration> {
        self.nodes
            .iter()
            .filter_map(|(_, n)| n.style.presence_until_ms)
            .min()
            .map(std::time::Duration::from_millis)
    }
    /// Earliest retained component deadline, including presence exits.
    pub fn wake_deadline(&self) -> Option<std::time::Duration> {
        self.nodes
            .iter()
            .filter_map(|(_, n)| {
                n.wake_at
                    .into_iter()
                    .chain(
                        n.style
                            .presence_until_ms
                            .map(std::time::Duration::from_millis),
                    )
                    .min()
            })
            .chain(self.memos.wake_deadline())
            .min()
    }
    pub fn changes(&self) -> Changes {
        self.changes
    }
    /// Native bindings are deliberately excluded from snapshot()/ViewNode.
    pub(crate) fn bind_text_input_client(
        &mut self,
        entity: Entity,
        client: Option<std::sync::Arc<dyn crate::TextInputClient>>,
    ) {
        if let Some(client) = client {
            if self
                .text_input_clients
                .get(&entity)
                .is_some_and(|old| std::sync::Arc::ptr_eq(&old.client, &client))
            {
                return;
            }
            let id = self.next_text_client_id;
            self.next_text_client_id -= 1;
            self.text_input_clients
                .insert(entity, crate::TextInputBinding { id, client });
        } else if !self.text_input_clients.is_empty() {
            self.text_input_clients.remove(&entity);
        }
    }

    #[doc(hidden)]
    pub fn text_input_client(&self, entity: Entity) -> Option<&crate::TextInputBinding> {
        self.text_input_clients.get(&entity)
    }

    /// Allow an editor's optional paste callback to consume text before insertion.
    #[doc(hidden)]
    pub fn input_paste_consumed(&self, entity: Entity, text: &str) -> bool {
        self.input_paste_handlers
            .get(&entity)
            .is_some_and(|handler| handler(text))
    }

    #[doc(hidden)]
    pub fn has_input_paste_handler(&self, entity: Entity) -> bool {
        self.input_paste_handlers.contains_key(&entity)
    }

    pub fn input(&self, entity: Entity) -> Option<(&crate::TextBuffer, &str)> {
        self.inputs
            .get(&entity)
            .map(|(buffer, hint, _)| (buffer, hint.as_str()))
    }
    /// Stable logical path of a node, rebuilt from identity keys and scopes.
    /// Reload transports use it to address native bindings across images.
    pub fn logical_path(&self, entity: Entity) -> Vec<crate::PathKey> {
        let mut path = Vec::new();
        let mut current = entity;
        while let Some(node) = self.nodes.get(current)
            && current != self.root
        {
            path.push(crate::PathKey::scoped(
                node.identity.key,
                node.identity.scope,
            ));
            current = node.identity.parent;
        }
        path.reverse();
        path
    }
    /// All live native input bindings with their logical paths.
    pub fn input_bindings(
        &self,
    ) -> impl Iterator<Item = (Vec<crate::PathKey>, &crate::TextBuffer)> + '_ {
        self.nodes.iter().filter_map(|(entity, _)| {
            self.inputs
                .get(&entity)
                .map(|(buffer, _, _)| (self.logical_path(entity), buffer))
        })
    }
    #[doc(hidden)]
    pub fn restore_input_submit(&mut self, path: &[crate::PathKey], count: u64) {
        let entity = self
            .inputs
            .keys()
            .copied()
            .find(|entity| self.logical_path(*entity) == path);
        if let Some(entity) = entity
            && let Some((buffer, _, previous)) = self.inputs.get_mut(&entity)
        {
            buffer.restore_submit_count(count);
            *previous = buffer.counters();
        }
    }
    #[doc(hidden)]
    pub fn input_hint_path(&self, path: &[crate::PathKey]) -> Option<&str> {
        self.inputs
            .iter()
            .find(|(entity, _)| self.logical_path(**entity) == path)
            .map(|(_, (_, hint, _))| hint.as_str())
    }
    pub fn pending_value(&self, entity: Entity) -> Option<f64> {
        self.values
            .iter()
            .find(|(id, _)| *id == entity)
            .map(|(_, value)| *value)
    }
    pub fn queue_value(&mut self, entity: Entity, value: f64) {
        if !value.is_finite() {
            return;
        }
        if let Some((_, previous)) = self.values.iter_mut().find(|(id, _)| *id == entity) {
            *previous = value;
        } else {
            self.values.push((entity, value));
        }
    }
    /// Set the upper value of a range slider.
    pub fn queue_high_value(&mut self, entity: Entity, value: f64) {
        if !value.is_finite() {
            return;
        }
        if let Some((_, previous)) = self.high_values.iter_mut().find(|(id, _)| *id == entity) {
            *previous = value;
        } else {
            self.high_values.push((entity, value));
        }
    }
    /// The queued upper range value for this entity, if any.
    pub fn pending_high_value(&self, entity: Entity) -> Option<f64> {
        self.high_values
            .iter()
            .find(|(id, _)| *id == entity)
            .map(|(_, value)| *value)
    }
    pub fn queue_value_path(&mut self, path: Vec<crate::PathKey>, value: f64) {
        if value.is_finite() {
            if let Some((_, previous)) = self
                .value_paths
                .iter_mut()
                .find(|(existing, _)| existing == &path)
            {
                *previous = value;
            } else {
                self.value_paths.push((path, value));
            }
        }
    }
    pub(crate) fn high_value(&mut self, entity: Entity) -> Option<f64> {
        if let Some(index) = self.high_values.iter().position(|(id, _)| *id == entity) {
            Some(self.high_values.swap_remove(index).1)
        } else {
            None
        }
    }
    pub(crate) fn value(&mut self, entity: Entity) -> Option<f64> {
        let value = if let Some(index) = self.values.iter().position(|(id, _)| *id == entity) {
            Some(self.values.swap_remove(index).1)
        } else if let Some(index) = self
            .value_paths
            .iter()
            .rposition(|(path, _)| self.matches_path(entity, path))
        {
            Some(self.value_paths.swap_remove(index).1)
        } else {
            None
        };
        if value.is_some() {
            self.changes.insert(Changes::VIEW);
        }
        value
    }
    /// Host input snapshot. Hover is persistent state, not a consumed event.
    pub fn set_hovered(&mut self, entity: Option<Entity>) {
        if self.hovered != entity || self.hovered_path.is_some() {
            self.bump_declaration_context();
        }
        self.hovered = entity;
        self.hovered_path = None;
    }
    /// Host primary-button snapshot: the entity the press started on.
    pub fn set_pressed(&mut self, entity: Option<Entity>) {
        if self.pressed != entity {
            self.bump_declaration_context();
        }
        self.pressed = entity;
    }
    /// Whether the primary pointer press started on `entity`.
    pub fn pressed(&self, entity: Entity) -> bool {
        self.pressed == Some(entity)
    }

    /// Record the modifiers at a primary pointer press, independently of keyboard activation.
    pub fn set_pointer_press(
        &mut self,
        press: Option<(Entity, crate::Modifiers)>,
        fraction: Option<[f32; 2]>,
    ) {
        self.pointer_press = press;
        self.pointer_press_fraction = fraction;
    }

    pub(crate) fn pointer_press_modifiers(&self, entity: Entity) -> Option<crate::Modifiers> {
        self.pointer_press
            .filter(|(target, _)| *target == entity && self.pressed(entity))
            .map(|(_, modifiers)| modifiers)
    }
    pub(crate) fn pointer_press_fraction(&self, entity: Entity) -> Option<[f32; 2]> {
        self.pointer_press_modifiers(entity)
            .and(self.pointer_press_fraction)
    }
    pub(crate) fn pressed_within(&self, entity: Entity) -> bool {
        let mut pressed = self.pressed;
        while let Some(current) = pressed {
            if current == entity {
                return self
                    .nodes
                    .get(entity)
                    .is_some_and(|node| !node.style.disabled);
            }
            pressed = self
                .nodes
                .get(current)
                .map(|node| node.identity.parent)
                .filter(|parent| *parent != current);
        }
        false
    }

    /// Host pointer snapshot in window logical pixels; None clears it.
    pub fn set_pointer_position(&mut self, position: Option<(f64, f64)>) {
        if self.pointer_position != position {
            self.bump_declaration_context();
        }
        self.pointer_position = position;
    }
    /// Current host pointer position in window logical pixels, when inside.
    pub fn pointer_position(&self) -> Option<(f64, f64)> {
        self.pointer_observed.set(true);
        self.pointer_position
    }
    /// Whether the current declaration reads the host pointer position.
    pub fn observes_pointer_position(&self) -> bool {
        self.pointer_observed.get()
    }
    /// Logical hover identity across module/host arenas. None clears the snapshot.
    pub fn set_hovered_path(&mut self, path: Option<Vec<crate::PathKey>>) {
        if self.hovered.is_some() || self.hovered_path != path {
            self.bump_declaration_context();
        }
        self.hovered = None;
        self.hovered_path = path;
    }
    pub(crate) fn hovered(&self, entity: Entity) -> bool {
        self.nodes
            .get(entity)
            .is_some_and(|node| !node.style.disabled)
            && (self.hovered == Some(entity)
                || self
                    .hovered_path
                    .as_ref()
                    .is_some_and(|path| self.matches_path(entity, path)))
    }
    pub(crate) fn hovered_within(&self, entity: Entity) -> bool {
        if self
            .nodes
            .get(entity)
            .is_none_or(|node| node.style.disabled)
        {
            return false;
        }
        let geometry = self.hover_regions.borrow_mut().observe(entity);
        let mut hovered = self.hovered;
        while let Some(current) = hovered {
            if current == entity {
                return true;
            }
            hovered = self
                .nodes
                .get(current)
                .and_then(|node| (current != self.root).then_some(node.identity.parent));
        }
        geometry
    }
    /// Last host-projected pointer position relative to an entity's layout
    /// rectangle. Values are normalized to its width and height and may be
    /// outside 0..=1 while a drag continues beyond the rectangle.
    pub(crate) fn pointer_fraction(&self, entity: Entity) -> Option<[f32; 2]> {
        *self
            .pointer_regions
            .borrow_mut()
            .entry(entity)
            .or_insert(None)
    }
    #[doc(hidden)]
    pub fn queue_pointer_release(&mut self, entity: Entity, position: [f32; 2]) {
        self.pointer_releases.insert(entity, position);
    }

    pub(crate) fn take_pointer_release(&mut self, entity: Entity) -> Option<[f32; 2]> {
        self.pointer_releases.remove(&entity)
    }

    /// Refresh normalized pointer readers from the host's transformed layout.
    pub fn update_pointer_regions(
        &self,
        mut sample: impl FnMut(Entity) -> Option<[f32; 2]>,
    ) -> bool {
        let mut changed = false;
        self.pointer_regions
            .borrow_mut()
            .retain(|entity, position| {
                if self.nodes.get(*entity).is_none() {
                    return false;
                }
                let next = sample(*entity);
                changed |= next != *position;
                *position = next;
                true
            });
        if changed {
            self.declaration_context_revision
                .set(self.declaration_context_revision.get().wrapping_add(1));
        }
        changed
    }
    #[doc(hidden)]
    pub fn has_context_menu(&self, entity: Entity) -> bool {
        self.nodes
            .get(entity)
            .is_some_and(|node| node.context_menu || node.style.layout.drawn_context_target)
    }

    /// Anchor of a queued context menu, or of a menu button awaiting the host.
    #[doc(hidden)]
    pub fn context_menu_opener(&self) -> Option<Entity> {
        self.context_menu_request
            .as_ref()
            .map(|request| request.owner)
            .or(self.anchored_menu_owner)
    }

    #[doc(hidden)]
    pub fn take_context_menu_request(&mut self) -> Option<crate::ContextMenuInvocation> {
        let request = self.context_menu_request.take()?;
        if self.nodes.get(request.owner).is_some() {
            Some(request)
        } else {
            self.close_button_menu(request.owner);
            None
        }
    }

    #[doc(hidden)]
    pub fn queue_menu_keyboard_click(&mut self, entity: Entity, focus: crate::MenuKeyboardFocus) {
        self.menu_keyboard_focus = Some((entity, focus));
        self.queue_click(entity);
    }

    #[doc(hidden)]
    pub fn queue_drawn_context_menu_key(&mut self, entity: Entity) {
        self.menu_keyboard_focus = Some((entity, crate::MenuKeyboardFocus::First));
        self.queue_secondary_click(entity);
    }

    #[doc(hidden)]
    pub fn close_button_menu(&mut self, owner: Entity) -> bool {
        if self.anchored_menu_owner != Some(owner) {
            return false;
        }
        self.anchored_menu_owner = None;
        true
    }

    #[doc(hidden)]
    pub fn complete_context_menu(
        &mut self,
        owner: Entity,
        selection: crate::ContextMenuSelection,
    ) -> bool {
        if self.nodes.get(owner).is_none_or(|node| node.style.disabled) {
            return false;
        }
        self.context_menu_selections.push((owner, selection));
        true
    }

    /// Queue a secondary-button activation. It never triggers primary activation.
    pub fn queue_secondary_click(&mut self, entity: Entity) {
        if !self.secondary_clicks.contains(&entity) {
            self.secondary_clicks.push(entity);
        }
    }
    pub(crate) fn pending_secondary_click_for_anchor(&self, token: u64) -> bool {
        self.secondary_clicks.iter().any(|&entity| {
            self.nodes.get(entity).is_some_and(|node| {
                node.touched == self.epoch && node.style.anchor_id == Some(token)
            })
        })
    }
    pub(crate) fn secondary_clicked(&mut self, entity: Entity) -> bool {
        if let Some(i) = self.secondary_clicks.iter().position(|id| *id == entity) {
            self.secondary_clicks.swap_remove(i);
            self.changes.insert(Changes::VIEW);
            true
        } else {
            false
        }
    }
    pub fn queue_click(&mut self, entity: Entity) {
        // A declaration exposes a boolean click. Coalesce repeated activation
        // of the same control until it is consumed, including local replays.
        if !self.clicks.contains(&entity) {
            self.clicks.push(entity);
        }
    }

    #[doc(hidden)]
    pub fn queue_collection_event(&mut self, owner: Entity, event: CollectionEvent) {
        self.collection_events.entry(owner).or_default().push(event);
    }

    #[doc(hidden)]
    pub fn scoped_shortcut_owner(
        &self,
        focused: Entity,
        key: &crate::KeyEvent,
    ) -> Option<(Entity, crate::Shortcut)> {
        if self.scoped_shortcuts.is_empty() {
            return None;
        }
        std::iter::successors(Some(focused), |&id| self.parent(id)).find_map(|id| {
            self.scoped_shortcuts
                .get(&id)?
                .iter()
                .copied()
                .find(|binding| binding.matches(key))
                .map(|binding| (id, binding))
        })
    }

    #[doc(hidden)]
    pub fn activate_scoped_shortcut(&mut self, owner: Entity, shortcut: crate::Shortcut) {
        self.pending_shortcut = Some((owner, shortcut));
        self.bump_declaration_context();
    }

    /// A composed control may override the host's default key bindings.
    pub fn collection_shortcuts(&self, owner: Entity) -> Option<&'static [&'static str]> {
        self.collection_shortcuts
            .get(&owner)
            .map(|binding| binding.keys)
    }

    #[doc(hidden)]
    pub fn matches_collection_shortcut(&self, owner: Entity, event: &crate::KeyEvent) -> bool {
        self.collection_shortcuts
            .get(&owner)
            .is_some_and(|binding| binding.matches(event))
    }

    #[doc(hidden)]
    pub fn enable_accessibility_announcements(&mut self, enabled: bool) {
        self.announcements_enabled = enabled;
        if !enabled {
            self.accessibility_announcements.clear();
        }
    }

    #[doc(hidden)]
    pub fn take_accessibility_announcements(&mut self) -> Vec<String> {
        std::mem::take(&mut self.accessibility_announcements)
    }

    /// Queue an external URL for the host. The host controls allowed schemes.
    #[doc(hidden)]
    pub fn request_open_url(&mut self, url: impl Into<String>) {
        let url = url.into();
        if !url.trim().is_empty() {
            self.external_urls.push_back(url);
        }
    }

    /// Drain feedback in declaration order after the frame is accepted.
    #[doc(hidden)]
    pub fn take_haptic(&mut self) -> Option<crate::HapticFeedback> {
        self.haptics.pop_front()
    }

    /// Drain the next external URL requested by this window.
    #[doc(hidden)]
    pub fn take_external_url(&mut self) -> Option<String> {
        self.external_urls.pop_front()
    }

    /// Drain the next plain-text clipboard write requested by this window.
    #[doc(hidden)]
    pub fn take_clipboard_write(&mut self) -> Option<String> {
        self.clipboard_writes.pop_front()
    }

    pub(crate) fn announce(&mut self, text: &str) {
        if self.announcements_enabled && !text.trim().is_empty() {
            self.accessibility_announcements.push(text.to_owned());
        }
    }

    /// The authored value of a composed control.
    pub fn accessible_value(&self, entity: Entity) -> Option<&str> {
        self.accessible_values.get(&entity).map(String::as_str)
    }

    /// Descriptive text and keyboard bindings authored on the control itself.
    pub fn accessibility_metadata(&self, entity: Entity) -> Option<&crate::AccessibilityMetadata> {
        self.accessible_metadata.get(&entity)
    }

    pub(crate) fn set_accessibility_metadata(
        &mut self,
        entity: Entity,
        metadata: crate::AccessibilityMetadata,
    ) {
        let metadata = (metadata != crate::AccessibilityMetadata::default()).then_some(metadata);
        if self.accessible_metadata.get(&entity) == metadata.as_ref() {
            return;
        }
        if let Some(metadata) = metadata {
            self.accessible_metadata.insert(entity, metadata);
        } else {
            self.accessible_metadata.remove(&entity);
        }
        if let Some(node) = self.nodes.get_mut(entity) {
            node.pending_changes |= Changes::SEMANTICS;
        }
    }

    #[doc(hidden)]
    pub fn active_descendant(&self, owner: Entity) -> Option<Entity> {
        self.active_descendants.get(&owner).copied()
    }

    /// The retained local vector commands for a container, when present.
    pub fn drawing(&self, entity: Entity) -> Option<&std::sync::Arc<crate::drawing::Drawing>> {
        self.drawings.get(&entity).map(|drawing| &drawing.list)
    }

    /// Tooltip authored directly on a container or through a tooltip wrapper.
    pub fn tooltip_text(&self, entity: Entity) -> Option<&str> {
        let node = self.nodes.get(entity)?;
        self.tooltips.get(&entity).map(String::as_str).or_else(|| {
            (node.kind == Kind::TooltipAnchor && !node.text.is_empty())
                .then_some(node.text.as_str())
        })
    }

    #[doc(hidden)]
    pub fn observes_horizontal_pan(&self, entity: Entity) -> bool {
        self.nodes
            .get(entity)
            .is_some_and(|node| node.horizontal_pan && !node.style.disabled)
    }

    #[doc(hidden)]
    pub fn queue_horizontal_pan(&mut self, entity: Entity, x: f32, delta: f32) {
        self.horizontal_pan
            .entry(entity)
            .or_default()
            .push((x, delta));
    }

    pub(crate) fn horizontal_pan(&mut self, entity: Entity) -> Vec<(f32, f32)> {
        self.nodes.get_mut(entity).unwrap().horizontal_pan = true;
        self.horizontal_pan.remove(&entity).unwrap_or_default()
    }

    pub(crate) fn take_collection_events(&mut self, owner: Entity) -> Vec<CollectionEvent> {
        let events = self.collection_events.remove(&owner).unwrap_or_default();
        if events.iter().any(|event| {
            matches!(
                event,
                CollectionEvent::Key(_)
                    | CollectionEvent::Activate { .. }
                    | CollectionEvent::ReorderFinished(Some(_))
                    | CollectionEvent::ReorderRowsFinished(Some(_))
                    | CollectionEvent::Disclosure { .. }
                    | CollectionEvent::TreeExpansion(_)
                    | CollectionEvent::TableCell {
                        input: TableCellInput::Select { .. }
                            | TableCellInput::Submit
                            | TableCellInput::EndDrag,
                        ..
                    }
                    | CollectionEvent::TableColumn {
                        input: TableColumnInput::Sort(_)
                            | TableColumnInput::SelectAll
                            | TableColumnInput::Fit(_)
                            | TableColumnInput::Drag { finished: true, .. },
                        ..
                    }
            )
        }) {
            self.changes.insert(Changes::VIEW);
        }
        events
    }
    pub(crate) fn set_collection_drag_count(&mut self, owner: Entity, count: Option<usize>) {
        if let Some(count) = count {
            self.collection_drag_count = Some((owner, count));
        } else if self
            .collection_drag_count
            .is_some_and(|(id, _)| id == owner)
        {
            self.collection_drag_count = None;
        }
    }

    #[doc(hidden)]
    pub fn collection_drag_count(&self, owner: Entity) -> usize {
        self.collection_drag_count
            .filter(|&(entity, _)| entity == owner)
            .map_or(1, |(_, count)| count)
    }

    pub(crate) fn defer_click(&mut self, entity: Entity) {
        if !self.deferred_clicks.contains(&entity) {
            self.deferred_clicks.push(entity);
        }
        self.changes.insert(Changes::VIEW);
    }

    #[doc(hidden)]
    pub const TOOLBAR_MORE_KEY: Key = Key::Static("__plico_toolbar_more");

    /// Toolbar children excluded from the last layout, in declaration order.
    #[doc(hidden)]
    pub fn toolbar_overflow(&self, toolbar: Entity) -> &[Entity] {
        self.toolbar_overflow
            .get(&toolbar)
            .map_or(&[], Vec::as_slice)
    }

    /// Visible representative of a control moved into a toolbar overflow.
    #[doc(hidden)]
    pub fn toolbar_overflow_proxy(&self, mut entity: Entity) -> Option<Entity> {
        if self.toolbar_overflow.is_empty() {
            return None;
        }
        while let Some(parent) = self.parent(entity) {
            if self.toolbar_overflow(parent).contains(&entity) {
                return self.find(parent, Self::TOOLBAR_MORE_KEY);
            }
            entity = parent;
        }
        None
    }

    /// Update overflow after layout so declarations can reuse the real controls.
    #[doc(hidden)]
    pub fn set_toolbar_overflow(&mut self, overflow: HashMap<Entity, Vec<Entity>>) -> bool {
        if self.toolbar_overflow == overflow {
            return false;
        }
        self.toolbar_overflow = overflow;
        self.bump_declaration_context();
        true
    }
    pub(crate) fn clicked(&mut self, entity: Entity) -> bool {
        let clicked = if let Some(i) = self.clicks.iter().position(|id| *id == entity) {
            self.clicks.swap_remove(i);
            true
        } else if let Some(i) = self
            .click_paths
            .iter()
            .position(|path| self.matches_path(entity, path))
        {
            self.click_paths.swap_remove(i);
            true
        } else {
            false
        };
        if clicked {
            self.changes.insert(Changes::VIEW);
        }
        clicked
    }
    pub fn queue_click_path(&mut self, path: Vec<crate::PathKey>) {
        self.click_paths.push(path);
    }
    fn matches_path(&self, mut entity: Entity, path: &[crate::PathKey]) -> bool {
        for key in path.iter().rev() {
            if entity == self.root {
                return false;
            }
            let Some(node) = self.nodes.get(entity) else {
                return false;
            };
            if !key.matches_scoped(node.identity.key, node.identity.scope) {
                return false;
            }
            entity = node.identity.parent;
        }
        entity == self.root
    }
    pub fn snapshot(&self) -> Vec<crate::ViewNode> {
        fn node(engine: &Engine, e: Entity) -> crate::ViewNode {
            let n = engine.nodes.get(e).unwrap();
            crate::ViewNode {
                key: crate::PathKey::scoped(n.identity.key, n.identity.scope),
                kind: n.kind,
                style: n.style,
                text: n.semantic_label.as_deref().unwrap_or(&n.text).to_owned(),
                bitmap: engine.bitmap(e).cloned(),
                spans: n.spans.clone(),
                grid: n.grid.clone(),
                shader: n.shader.clone(),
                numeric: n.numeric,
                children: n.children.iter().map(|c| node(engine, *c)).collect(),
            }
        }
        self.nodes
            .get(self.root)
            .unwrap()
            .children
            .iter()
            .map(|e| node(self, *e))
            .collect()
    }
    /// Platform view declarations from the current retained tree.
    #[doc(hidden)]
    pub fn embedded_views(&self) -> &HashMap<Entity, crate::EmbeddedViewKey> {
        &self.embedded_views
    }

    pub(crate) fn auto_key(&mut self, parent: Entity) -> Key {
        let node = self.nodes.get_mut(parent).unwrap();
        let key = Key::Auto(node.auto);
        node.auto += 1;
        key
    }
    /// Release declaration scratch and excess child-list capacity after a large
    /// page is closed. Entity identities, pending events and deltas are preserved.
    /// The next declaration may allocate again; ordinary frames reuse capacity.
    pub fn trim_declaration_buffers(&mut self) {
        self.declarations.clear();
        self.declarations.shrink_to_fit();
        self.memo_stack.shrink_to_fit();
        self.format_buffer.clear();
        self.format_buffer.shrink_to_fit();
        for (_, node) in self.nodes.iter_mut() {
            node.children.shrink_to_fit();
        }
    }

    pub(crate) fn declare(
        &mut self,
        parent: Entity,
        key: Key,
        scope: u64,
        kind: Kind,
        style: Style,
        text: Cow<'_, str>,
    ) -> Entity {
        let identity = Identity { parent, key, scope };
        // Stable sibling order is the common case. Position is only a lookup
        // hint: verify the full identity before bypassing the hash table. A
        // reorder/insertion/scope change still resolves by the original key.
        let ordered = self
            .nodes
            .get(parent)
            .and_then(|node| node.children.get(node.declared_children).copied())
            .filter(|id| {
                self.nodes
                    .get(*id)
                    .is_some_and(|node| node.identity == identity)
            });
        let entity = if let Some(id) = ordered.or_else(|| self.lookup.get(&identity).copied()) {
            self.stats.reused += 1;
            id
        } else {
            let id = self.nodes.insert(Node::new(identity, kind));
            self.lookup.insert(identity, id);
            self.stats.created += 1;
            id
        };
        let node = self.nodes.get_mut(entity).unwrap();
        let mut incoming = style;
        incoming.layout.template_revision = node.style.layout.template_revision;
        let same_style = incoming == node.style;
        let style_valid = if same_style {
            node.style_valid
        } else {
            incoming.valid()
        };
        if !style_valid {
            self.error.get_or_insert(FrameError::InvalidStyle);
        }
        if node.touched == self.epoch {
            self.error
                .get_or_insert(FrameError::DuplicateKey { parent, key });
            return entity;
        }
        if node.style.gesture_input.is_some() != style.gesture_input.is_some() {
            if style.gesture_input.is_some() {
                self.gesture_inputs += 1;
            } else {
                self.gesture_inputs -= 1;
            }
        }
        if node.numeric.is_some_and(|range| range.high.is_some()) {
            self.range_thumbs.remove(&entity);
        }
        node.declared_children = 0;
        node.order_dirty = false;
        node.scroll_observed.set([false; 2]);
        node.horizontal_pan = false;
        self.box_observers.get_mut().remove(&entity);
        self.grid_observers.get_mut().remove(&entity);
        self.layout_size_observers.get_mut().remove(&entity);
        node.context_menu = false;
        self.inline_link_menus.remove(&entity);
        self.drag_drop.targets.remove(&entity);
        self.scoped_shortcuts.remove(&entity);
        self.native_drag.targets.remove(&entity);
        self.native_drag.sources.remove(&entity);
        self.drag_drop.sources.remove(&entity);
        self.presentation_observers.get_mut().remove(&entity);
        self.visibility_observers.get_mut().remove(&entity);
        if let Some(queries) = self.view_observers.get_mut().get_mut(&entity) {
            for query in queries {
                query.active = false;
            }
        }
        self.shared_elements.remove(&entity);
        if !self.embedded_views.is_empty() {
            self.embedded_views.remove(&entity);
        }
        if node.style.selectable {
            self.selection_copy.remove(&entity);
            if !style.selectable {
                self.selection_menu_labels.remove(&entity);
            }
        }
        node.auto = 0;
        node.touched = self.epoch;
        node.wake_at = None;
        node.animation_requested = false;
        node.retained_exit = false;
        if node.kind != kind {
            self.bitmaps.remove(&entity);
            self.inline_links.remove(&entity);
            self.inputs.remove(&entity);
            self.input_paste_handlers.remove(&entity);
            self.validation_errors.remove(&entity);
            self.text_input_clients.remove(&entity);
            self.scroll_states.remove(&entity);
            self.collection_shortcuts.remove(&entity);
            self.accessible_values.remove(&entity);
            self.accessible_metadata.remove(&entity);
            self.active_descendants.remove(&entity);
            self.tooltips.remove(&entity);
            node.pending_changes |= Changes::STRUCTURE
                | Changes::MEASURE
                | Changes::LAYOUT
                | Changes::PAINT
                | Changes::SEMANTICS;
            node.pending_properties = StyleProperties::all();
            node.kind = kind;
            node.semantic_label = None;
            node.grid = None;
            if kind != Kind::Text {
                node.spans.clear();
            }
            if !matches!(kind, Kind::Slider | Kind::ValueControl) {
                node.numeric = None;
            }
            if kind != Kind::Shader {
                node.shader = None;
            }
            node.measure_key = None;
            node.layout_key = None;
        }
        if node.text != text {
            match text {
                Cow::Owned(text) => node.text = text,
                Cow::Borrowed(text) => {
                    node.text.clear();
                    node.text.push_str(text);
                }
            }
            node.text_revision += 1;
            node.pending_changes |=
                Changes::MEASURE | Changes::LAYOUT | Changes::PAINT | Changes::SEMANTICS;
            self.stats.text_writes += 1;
        }
        // Diff at the mutation site: both the old and new style are in hand
        // here, so no committed-style snapshot is retained for a second pass.
        if !same_style {
            if parent == self.root {
                self.root_popup_candidates.update(&node.style, &incoming);
            }
            if node.style.anchor_id != incoming.anchor_id {
                if let Some(token) = node.style.anchor_id {
                    self.popup_anchors.remove(token, entity);
                }
                if let Some(token) = incoming.anchor_id {
                    self.popup_anchors.insert(token, entity);
                }
            }
            let diff = incoming.diff(node.style);
            node.pending_changes |= diff.changes;
            node.pending_properties |= diff.properties;
            node.style = incoming;
            node.style_valid = style_valid;
        }
        self.stats.visited += 1;
        let parent_node = self.nodes.get_mut(parent).unwrap();
        parent_node.order_dirty |=
            parent_node.children.get(parent_node.declared_children) != Some(&entity);
        parent_node.declared_children += 1;
        self.declarations.push((parent, entity));
        entity
    }
    #[doc(hidden)]
    pub fn bitmap(&self, entity: Entity) -> Option<&crate::Bitmap> {
        self.bitmaps.get(&entity)
    }
    pub(crate) fn set_bitmap(&mut self, entity: Entity, bitmap: Option<crate::Bitmap>) {
        if bitmap.as_ref().is_some_and(|b| !b.valid()) {
            self.error.get_or_insert(FrameError::InvalidStyle);
            return;
        }
        let previous = self.bitmaps.get(&entity);
        if previous
            .zip(bitmap.as_ref())
            .is_some_and(|(a, b)| a.same_frame(b))
            || previous.is_none() && bitmap.is_none()
        {
            return;
        }
        let node = self.nodes.get_mut(entity).unwrap();
        if previous.map(crate::Bitmap::dimensions) != bitmap.as_ref().map(crate::Bitmap::dimensions)
        {
            node.pending_changes |= Changes::MEASURE | Changes::LAYOUT;
        }
        node.pending_changes |= Changes::PAINT;
        if let Some(bitmap) = bitmap {
            self.bitmaps.insert(entity, bitmap);
        } else {
            self.bitmaps.remove(&entity);
        }
    }
    pub(crate) fn set_grid(&mut self, entity: Entity, grid: Option<&crate::GridTemplate>) {
        if grid.is_some_and(|g| !g.valid()) {
            self.error.get_or_insert(FrameError::InvalidStyle);
            return;
        }
        let node = self.nodes.get_mut(entity).unwrap();
        if node.grid.as_ref() != grid {
            node.grid = grid.cloned();
            node.style.layout.template_revision =
                node.style.layout.template_revision.wrapping_add(1);
            node.pending_changes |= Changes::LAYOUT | Changes::HIT_TEST | Changes::SEMANTICS;
            node.pending_properties |= StyleProperties::LAYOUT;
        }
    }
    #[doc(hidden)]
    pub fn queue_inline_link_activation(
        &mut self,
        document: Entity,
        destination: crate::InlineLinkActivation,
    ) {
        self.inline_link_activations
            .entry(document)
            .or_default()
            .push(destination);
    }

    #[doc(hidden)]
    pub fn has_inline_link_activations(&self) -> bool {
        !self.inline_link_activations.is_empty()
    }

    pub(crate) fn take_inline_link_activations(
        &mut self,
        document: Entity,
    ) -> Vec<crate::InlineLinkActivation> {
        self.inline_link_activations
            .remove(&document)
            .unwrap_or_default()
    }

    #[doc(hidden)]
    pub fn inline_link_menu(&self, owner: Entity) -> Option<&crate::InlineLinkMenuBuilder> {
        self.inline_link_menus.get(&owner)
    }

    #[doc(hidden)]
    pub fn queue_inline_link_menu_selection(
        &mut self,
        owner: Entity,
        selection: crate::InlineLinkMenuSelection,
    ) {
        self.inline_link_menu_selections
            .entry(owner)
            .or_default()
            .push(selection);
    }

    #[doc(hidden)]
    pub fn has_activatable_inline_links(&self, owner: Entity) -> bool {
        self.inline_links(owner)
            .iter()
            .any(crate::InlineLink::can_activate)
    }

    #[doc(hidden)]
    pub fn set_inline_tooltip_request(
        &mut self,
        request: Option<crate::InlineTooltipRequest>,
    ) -> bool {
        self.set_tooltip_preview_request(request.map(crate::TooltipPreviewRequest::Inline))
    }

    #[doc(hidden)]
    pub fn set_tooltip_preview_request(
        &mut self,
        request: Option<crate::TooltipPreviewRequest>,
    ) -> bool {
        if request == self.inline_tooltip_request {
            return false;
        }
        self.inline_tooltip_request = request;
        self.changes.insert(Changes::VIEW);
        true
    }

    #[doc(hidden)]
    pub fn inline_tooltip_request(&self) -> Option<&crate::InlineTooltipRequest> {
        match self.tooltip_preview_request()? {
            crate::TooltipPreviewRequest::Inline(link) => Some(link),
            _ => None,
        }
    }
    #[doc(hidden)]
    pub fn tooltip_preview_request(&self) -> Option<&crate::TooltipPreviewRequest> {
        self.inline_tooltip_request.as_ref()
    }

    #[doc(hidden)]
    pub fn inline_tooltip_portal(&self) -> Option<(u64, Entity)> {
        self.inline_tooltip_portal
            .filter(|&(_, entity)| self.nodes.get(entity).is_some())
    }

    #[doc(hidden)]
    pub fn has_inline_links(&self) -> bool {
        !self.inline_links.is_empty()
    }

    #[doc(hidden)]
    pub fn inline_links(&self, entity: Entity) -> &[crate::InlineLink] {
        self.inline_links
            .get(&entity)
            .map_or(&[], |(_, links)| links.as_ref())
    }

    #[doc(hidden)]
    pub fn inline_link_id(&self, entity: Entity, index: usize) -> Option<u64> {
        let (ids, _) = self.inline_links.get(&entity)?;
        // The entity arena reserves slot zero. Ordinary nodes therefore
        // never have a semantic ID with these low bits.
        ids.get(index).map(|&id| u64::from(id) << 32)
    }

    pub(crate) fn set_inline_links(
        &mut self,
        entity: Entity,
        links: Option<std::sync::Arc<[crate::InlineLink]>>,
    ) {
        if let Some(links) = links {
            let node = self.nodes.get_mut(entity).unwrap();
            let mut end = 0;
            if links.iter().any(|link| {
                let range = link.range();
                let valid = range.start >= end && node.text.get(range.clone()).is_some();
                end = range.end;
                !valid
            }) {
                self.error.get_or_insert(FrameError::InvalidStyle);
                return;
            }
            if self
                .inline_links
                .get(&entity)
                .is_none_or(|(_, old)| old != &links)
            {
                let previous = self.inline_links.get(&entity);
                let ids = links
                    .iter()
                    .enumerate()
                    .map(|(index, link)| {
                        if let Some((ids, old)) = previous
                            && old.get(index).is_some_and(|old| old.same_activation(link))
                        {
                            ids[index]
                        } else {
                            let id = self.next_inline_link;
                            self.next_inline_link = id
                                .checked_add(1)
                                .expect("inline semantic ID space exhausted");
                            id
                        }
                    })
                    .collect();
                self.inline_links.insert(entity, (ids, links));
                node.pending_changes |= Changes::SEMANTICS | Changes::HIT_TEST;
            }
        } else if self.inline_links.remove(&entity).is_some() {
            self.nodes.get_mut(entity).unwrap().pending_changes |=
                Changes::SEMANTICS | Changes::HIT_TEST;
        }
    }

    pub(crate) fn set_spans(&mut self, entity: Entity, spans: &[crate::TextSpan]) {
        let node = self.nodes.get_mut(entity).unwrap();
        if spans.iter().any(|span| !span.valid_for(&node.text)) {
            self.error.get_or_insert(FrameError::InvalidStyle);
            return;
        }
        if node.spans != spans {
            let metrics_changed = node.spans.len() != spans.len()
                || node.spans.iter().zip(spans).any(|(old, new)| {
                    let mut metrics = old.clone();
                    metrics.color = new.color;
                    metrics != *new
                });
            node.spans.clear();
            node.spans.extend_from_slice(spans);
            node.pending_changes |= Changes::PAINT;
            if metrics_changed {
                node.text_revision += 1;
                node.pending_changes |= Changes::MEASURE | Changes::LAYOUT | Changes::SEMANTICS;
            }
        }
    }
    pub fn frame(
        &mut self,
        view: impl FnOnce(&mut UiContext<'_>),
    ) -> Result<FrameStats, FrameError> {
        self.frame_inner(view, true)
    }
    /// Commit declarations while an external backend owns measurement and layout.
    pub fn frame_declarations(
        &mut self,
        view: impl FnOnce(&mut UiContext<'_>),
    ) -> Result<FrameStats, FrameError> {
        self.frame_inner(view, false)
    }
    /// The single settle protocol: rerun declarations while the view requests
    /// another pass, at most eight times, aggregating dirty nodes and change
    /// flags across passes. Native and reload hosts both drive this; the
    /// semantics can no longer drift between them.
    pub fn declare_until_settled(&mut self, view: &mut dyn View) -> Result<u8, FrameError> {
        self.declare_until_settled_with(view, |_| false)
    }

    /// Run a host commit after each stable declaration. Return true from
    /// the callback to project a synchronous host change within the same frame.
    #[doc(hidden)]
    pub fn declare_until_settled_with<V: View + ?Sized>(
        &mut self,
        view: &mut V,
        mut commit: impl FnMut(&mut V) -> bool,
    ) -> Result<u8, FrameError> {
        self.settle_dirty.clear();
        self.settle_node_changes.clear();
        self.settle_changes = Changes::empty();
        let haptics_before = self.haptics.len();
        let external_urls_before = self.external_urls.len();
        let clipboard_before = self.clipboard_writes.len();
        for pass in 0..8u8 {
            self.set_theme(view.theme());
            if let Err(error) = self.frame_declarations(|ui| view.show(ui)) {
                self.haptics.truncate(haptics_before);
                self.external_urls.truncate(external_urls_before);
                self.clipboard_writes.truncate(clipboard_before);
                self.reset_settle();
                return Err(error);
            }
            for change in &self.node_changes {
                match self.settle_node_changes.entry(change.entity) {
                    std::collections::hash_map::Entry::Occupied(mut entry) => {
                        entry.get_mut().changes |= change.changes;
                        entry.get_mut().properties |= change.properties;
                    }
                    std::collections::hash_map::Entry::Vacant(entry) => {
                        entry.insert(StyleDiff {
                            changes: change.changes,
                            properties: change.properties,
                        });
                        self.settle_dirty.push(change.entity);
                    }
                }
            }
            self.settle_changes |= self.changes();
            if !self.changes().contains(Changes::VIEW) && !commit(view) {
                return Ok(pass + 1);
            }
        }
        // A failed settle must not leak partial aggregation to the host.
        self.haptics.truncate(haptics_before);
        self.external_urls.truncate(external_urls_before);
        self.clipboard_writes.truncate(clipboard_before);
        self.reset_settle();
        self.record_declaration_issue(FrameError::DidNotSettle);
        Err(FrameError::DidNotSettle)
    }
    /// Dirty entities aggregated across the passes of the last settle loop.
    pub fn take_settle_dirty(&mut self) -> Vec<Entity> {
        std::mem::take(&mut self.settle_dirty)
    }
    /// Drain without discarding reusable allocation capacity.
    pub fn drain_settle_dirty(&mut self) -> impl Iterator<Item = Entity> + '_ {
        self.settle_dirty.drain(..)
    }
    /// Change flags aggregated across the passes of the last settle loop.
    pub fn take_settle_changes(&mut self) -> Changes {
        std::mem::replace(&mut self.settle_changes, Changes::empty())
    }
    /// One settled frame's journal, aggregated for an incremental backend.
    ///
    /// `changes` unions the per-pass node journals and adds every node the
    /// settle loop created (new nodes enter with all channels stale), `removed`
    /// is the unmount journal accumulated across passes, and `frame` is the
    /// frame-wide union with `VIEW` cleared. Taking consumes it: a backend
    /// observes each change exactly once. The per-pass accessors above stay
    /// for hosts that sync after each pass instead.
    pub fn take_frame_delta(&mut self) -> FrameDelta {
        // Per-pass journals are unique by entity. Merge exact flags retained
        // during settling, rather than allocating another set and guessing
        // broad invalidations for nodes changed only in an earlier pass.
        let mut union: Vec<NodeChange> =
            Vec::with_capacity(self.settle_dirty.len().max(self.node_changes.len()));
        for change in self.node_changes.drain(..) {
            if self.nodes.get(change.entity).is_some() {
                let earlier = self
                    .settle_node_changes
                    .remove(&change.entity)
                    .unwrap_or_default();
                union.push(NodeChange {
                    entity: change.entity,
                    changes: change.changes | earlier.changes,
                    properties: change.properties | earlier.properties,
                });
            }
        }
        for entity in self.settle_dirty.drain(..) {
            if let Some(diff) = self.settle_node_changes.remove(&entity)
                && self.nodes.get(entity).is_some()
            {
                union.push(NodeChange {
                    entity,
                    changes: diff.changes,
                    properties: diff.properties,
                });
            }
        }
        self.settle_node_changes.clear();
        // New nodes' first-pass flags are retained exactly like later updates;
        // no broad fallback invalidation is needed for earlier settle passes.
        let removed: Vec<Entity> = self.drain_removed().collect();
        let mut frame = self.take_settle_changes();
        frame.remove(Changes::VIEW);
        FrameDelta {
            changes: union,
            removed,
            frame,
        }
    }
    fn reset_settle(&mut self) {
        self.settle_dirty.clear();
        self.settle_node_changes.clear();
        self.settle_changes = Changes::empty();
    }
    #[doc(hidden)]
    pub fn set_component_wake(&self, wake: std::sync::Arc<dyn Fn() + Send + Sync>) {
        self.notifications.set_wake(wake);
    }

    #[doc(hidden)]
    pub fn poll_component_rebuilds(&mut self) -> bool {
        let dirty = self.notifications.take();
        if dirty.is_empty() {
            return false;
        }
        self.memos
            .retain(|_, slot| !slot.locals.iter().any(|key| dirty.contains(key)));
        true
    }

    fn frame_inner(
        &mut self,
        view: impl FnOnce(&mut UiContext<'_>),
        measure: bool,
    ) -> Result<FrameStats, FrameError> {
        self.poll_component_rebuilds();
        self.replaying_view_change = self.changes.contains(Changes::VIEW);
        self.memo_deadline_due = self
            .memos
            .wake_deadline()
            .is_some_and(|deadline| deadline <= self.time.now);
        self.epoch = self
            .epoch
            .checked_add(1)
            .ok_or(FrameError::EpochExhausted)?;
        self.stats = FrameStats::default();
        self.dirty_nodes.clear();
        self.node_changes.clear();
        self.changes = Changes::empty();
        if self.viewport_dirty {
            self.changes |= Changes::LAYOUT | Changes::PAINT | Changes::SEMANTICS;
        }
        if self.theme_dirty {
            self.changes.insert(Changes::PAINT);
        }
        self.error = None;
        self.pointer_observed.set(false);
        if measure {
            // The simulated-measurement path owns the whole tree; nobody drains
            // removals or unmatched events, so per-frame clearing keeps both
            // accumulators bounded.
            self.removed_since_sync.clear();
            self.unmatched_clicks.clear();
            self.unmatched_values.clear();
        }
        let frame_root = self.root;
        let inherited = crate::ui::InheritedStyle {
            font_size: self.theme.metrics.font_size,
            ..Default::default()
        };
        let namespace = self.nodes.get(frame_root).unwrap().identity.scope;
        let in_button = false;
        let root = self.nodes.get_mut(frame_root).unwrap();
        root.touched = self.epoch;
        root.wake_at = None;
        root.animation_requested = false;
        root.retained_exit = false;
        root.auto = 0;
        root.scroll_observed.set([false; 2]);
        root.horizontal_pan = false;
        root.context_menu = false;
        self.inline_link_menus.remove(&self.root);
        self.drag_drop.targets.remove(&self.root);
        self.native_drag.targets.remove(&self.root);
        self.native_drag.sources.remove(&self.root);
        self.drag_drop.sources.remove(&self.root);
        self.scoped_shortcuts.remove(&self.root);
        root.declared_children = 0;
        root.order_dirty = false;
        self.declarations.clear();
        self.locals.clear_accesses();
        self.accessibility.declarations.clear();
        self.collection_rename.clear();
        let parent = frame_root;
        let announcements_before = self.accessibility_announcements.len();
        let haptics_before = self.haptics.len();
        let external_urls_before = self.external_urls.len();
        let clipboard_before = self.clipboard_writes.len();
        view(&mut UiContext {
            engine: self,
            localizer: &crate::localization::ENGLISH,
            mobile_look: Default::default(),
            parent,
            scope: namespace,
            inherited,
            in_button,
            button_context: crate::ui::ButtonContext::Ordinary,
            menu_columns: Default::default(),
            accordion_items: false,
            accordion_index: 0,
            form_columns: None,
            validation_field: None,
        });
        if let Some(error) = self.error.take() {
            self.record_declaration_issue(error);
            self.accessibility_announcements
                .truncate(announcements_before);
            self.haptics.truncate(haptics_before);
            self.external_urls.truncate(external_urls_before);
            self.clipboard_writes.truncate(clipboard_before);
            self.deferred_clicks.clear();
            return Err(error);
        }
        if self.locals.take_changed() | self.storage.take_changed() {
            self.changes.insert(Changes::VIEW);
        }
        self.removed.clear();
        // A successful pass declares each entity at most once (duplicate keys
        // return above). If all live nodes were visited, none can be removed.
        if self.stats.visited + self.stats.memo_nodes + 1 != self.nodes.len() {
            for (id, node) in self.nodes.iter() {
                if node.touched != self.epoch {
                    self.removed.push(id);
                }
            }
        }
        if !self.removed.is_empty() {
            self.focus_path.get_mut().clear();
        }
        for id in self.removed.iter().copied() {
            self.scoped_shortcuts.remove(&id);
            self.collection_shortcuts.remove(&id);
            self.accessible_values.remove(&id);
            self.accessible_metadata.remove(&id);
            self.active_descendants.remove(&id);
            self.bitmaps.remove(&id);
            self.view_handlers.remove(&id);
            self.drawings.remove(&id);
            self.drawing_animations.remove(&id);
            self.tooltips.remove(&id);
            self.embedded_views.remove(&id);
            self.inline_links.remove(&id);
            self.inline_link_menus.remove(&id);
            self.scroll_viewports.remove(&id);
            self.virtual_snap_rows.remove(&id);
            self.virtual_snap_rebases.remove(&id);
            self.horizontal_pan.remove(&id);
            self.inline_scroll_viewports.remove(&id);
            self.layout_sizes.remove(&id);
            self.presentation_bounds.remove(&id);
            self.shared_elements.remove(&id);
            self.selection_copy.remove(&id);
            self.selection_menu_labels.remove(&id);
            self.text_edit_menu_labels.remove(&id);
            self.drag_drop.targets.remove(&id);
            self.native_drag.targets.remove(&id);
            self.native_drag.sources.remove(&id);
            self.drag_drop.sources.remove(&id);
            self.presentation_observers.get_mut().remove(&id);
            self.visibility_observers.get_mut().remove(&id);
            self.clipped_observers.remove(&id);
            self.view_observers.get_mut().remove(&id);
            self.picker.remove(id);
            crate::widgets::inspector::performance::History::track(
                &mut self.inspector_performance,
                id,
                false,
            );
            self.grid_observers.get_mut().remove(&id);
            self.box_observers.get_mut().remove(&id);
            self.resolved_boxes.remove(&id);
            self.resolved_grids.remove(&id);
            self.layout_size_observers.get_mut().remove(&id);
            self.hover_regions.get_mut().remove(&id);
            self.pointer_regions.get_mut().remove(&id);
            self.predictive_back.remove(id);
            let node = self.nodes.remove(id).unwrap();
            if node.identity.parent == self.root {
                self.root_popup_candidates.remove(&node.style);
            }
            if let Some(token) = node.style.anchor_id {
                self.popup_anchors.remove(token, id);
            }
            if node.style.gesture_input.is_some() {
                self.gesture_inputs -= 1;
            }
            self.lookup.remove(&node.identity);
            self.inputs.remove(&id);
            self.input_paste_handlers.remove(&id);
            self.validation_errors.remove(&id);
            self.text_input_clients.remove(&id);
            self.scroll_states.remove(&id);
            self.range_thumbs.remove(&id);
            self.stats.removed += 1;
        }
        self.locals.retain(|parent, epoch| {
            if self.nodes.get(parent).is_none() {
                return false;
            }
            if epoch == self.epoch || self.nodes.get(parent).unwrap().retained_exit {
                return true;
            }
            false
        });
        let nodes = &self.nodes;
        let epoch = self.epoch;
        self.memos.retain(|key, slot| {
            nodes.get(key.parent).is_some()
                && (slot.epoch == epoch
                    || (!slot.roots.is_empty()
                        && slot.roots.iter().all(|(parent, entity)| {
                            nodes.get(*parent).is_some() && nodes.get(*entity).is_some()
                        })))
        });
        self.removed_since_sync.extend(self.removed.iter().copied());
        // Keep the old hierarchy intact until declaration succeeds. A single
        // contiguous journal replaces a pending Vec allocation on every parent.
        // Portals are compared in their committed (stable partitioned) order.
        let has_portals = self.declarations.iter().any(|&(parent, id)| {
            parent == self.root && self.nodes.get(id).unwrap().kind == Kind::Overlay
        });
        self.removed.clear();
        self.root_overlay_count = 0;
        if has_portals {
            let mut ordinary_children = 0;
            for overlay in [false, true] {
                self.removed
                    .extend(self.declarations.iter().filter_map(|&(parent, id)| {
                        (parent == self.root
                            && (self.nodes.get(id).unwrap().kind == Kind::Overlay) == overlay)
                            .then_some(id)
                    }));
                if !overlay {
                    ordinary_children = self.removed.len();
                }
            }
            self.root_overlay_count = self.removed.len() - ordinary_children;
            let root = self.nodes.get_mut(self.root).unwrap();
            root.order_dirty = root.children != self.removed;
        }
        for (_, node) in self.nodes.iter_mut() {
            node.order_dirty |= node.children.len() != node.declared_children;
            if node.order_dirty {
                self.stats.order_changes += 1;
                node.children.clear();
            }
        }
        for &(parent, entity) in &self.declarations {
            if !has_portals || parent != self.root {
                let node = self.nodes.get_mut(parent).unwrap();
                if node.order_dirty {
                    node.children.push(entity);
                }
            }
        }
        if has_portals {
            let root = self.nodes.get_mut(self.root).unwrap();
            if root.order_dirty {
                root.children.extend_from_slice(&self.removed);
            }
        }
        self.root_popup_candidates
            .commit(self.nodes.get(self.root).unwrap(), &self.nodes);
        self.removed.clear();
        self.collection_edits.retain(|owner, (row, editor)| {
            self.nodes.get(*owner).is_some()
                && self.nodes.get(*row).is_some()
                && self.nodes.get(*editor).is_some()
        });
        self.inline_tooltip_portal = self.inline_tooltip_portal();
        self.apply_accessibility_relations();
        self.virtual_snap_rows.retain(|entity, rows| {
            self.nodes.get(*entity).is_some_and(|node| {
                rows.epoch == self.epoch || node.touched != self.epoch || node.retained_exit
            })
        });
        self.view_handlers.retain(|id, (epoch, _)| {
            self.nodes
                .get(*id)
                .is_some_and(|node| *epoch == self.epoch || node.touched != self.epoch)
        });
        self.drawings.retain(|entity, drawing| {
            let node = self.nodes.get_mut(*entity).unwrap();
            let keep =
                drawing.epoch == self.epoch || node.touched != self.epoch || node.retained_exit;
            if !keep {
                node.pending_changes |= Changes::PAINT;
            }
            keep
        });
        self.drawing_animations.retain(|entity, _| {
            self.drawings.contains_key(entity) && !self.nodes.get(*entity).unwrap().retained_exit
        });
        if measure {
            self.layout(self.root, self.width);
        }
        for (id, node) in self.nodes.iter_mut() {
            // Drain invalidation accumulated at each mutation site during
            // declaration; add the frame-global causes that only the commit
            // pass can see (ordering, measured sizes, theme).
            let mut changes = std::mem::take(&mut node.pending_changes);
            let mut properties = std::mem::take(&mut node.pending_properties);
            if node.order_dirty {
                changes |= Changes::STRUCTURE | Changes::LAYOUT | Changes::SEMANTICS;
            }
            if node.paint_size != Some(node.size) {
                changes |= Changes::LAYOUT | Changes::SEMANTICS;
            }
            if self.theme_dirty && node.style.themed(node.kind) {
                changes.insert(Changes::PAINT);
                properties |= StyleProperties::BACKGROUND
                    | StyleProperties::FOREGROUND
                    | StyleProperties::BORDER_COLOR;
            }
            if !changes.is_empty() {
                self.dirty_nodes.push(id);
                self.node_changes.push(NodeChange {
                    entity: id,
                    changes,
                    properties,
                });
                self.changes |= changes;
            }
            if changes.intersects(
                Changes::LAYOUT | Changes::PAINT | Changes::TRANSFORM | Changes::MEASURE,
            ) {
                self.stats.paint_updates += 1;
            }
            node.paint_size = Some(node.size);
        }
        if self.stats.created > 0 || self.stats.removed > 0 || self.stats.order_changes > 0 {
            self.changes.insert(Changes::STRUCTURE);
        }
        if self.stats.created > 0
            || self.stats.removed > 0
            || self.stats.order_changes > 0
            || self.stats.text_writes > 0
            || self.stats.measure_calls > 0
            || self.stats.layout_runs > 0
        {
            self.changes |= Changes::LAYOUT | Changes::PAINT | Changes::SEMANTICS;
        }
        if self.stats.paint_updates > 0 {
            self.changes.insert(Changes::PAINT);
        }
        self.theme_dirty = false;
        self.viewport_dirty = false;
        self.clicks.clear();
        self.pending_shortcut = None;
        self.collection_events.clear();
        self.pointer_releases.clear();
        self.drag_contacts
            .retain(|owner, _| Some(*owner) == self.pressed);
        self.gestures.clear();
        self.clicks.append(&mut self.deferred_clicks);
        self.secondary_clicks.clear();
        self.inline_link_activations.clear();
        self.inline_link_menu_selections.clear();
        self.context_menu_selections.clear();
        self.native_drag.dropped = None;
        self.native_drag.outcome = None;
        self.drag_drop.dropped = None;
        self.drag_drop.missed = None;
        // Leftover path-addressed events survived no declaration this pass;
        // keep them observable instead of silently discarding them.
        self.unmatched_clicks.append(&mut self.click_paths);
        self.values.clear();
        self.high_values.clear();
        self.unmatched_values.append(&mut self.value_paths);
        Ok(self.stats)
    }
    fn layout(&mut self, entity: Entity, available: f32) -> bool {
        let node = self.nodes.get(entity).unwrap();
        let kind = node.kind;
        let style = node.style;
        let previous = node.size;
        let width = style.width.unwrap_or(available).min(available).max(0.);
        let px = style.horizontal_padding() + style.border_width;
        let py = style.vertical_padding() + style.border_width;
        let inner = (width - px * 2.).max(1.);
        if kind.leaf() {
            let node = self.nodes.get_mut(entity).unwrap();
            let key = MeasureKey {
                text_revision: node.text_revision,
                font_size: style.font_size,
                available,
                width: style.width,
                height: style.height,
                padding: px,
                padding_y: py,
            };
            if node.measure_key != Some(key) {
                self.stats.measure_calls += 1;
                // Fake text metrics, intentionally isolated from any renderer.
                let natural = node.text.chars().count() as f32 * style.font_size as f32 * 0.55;
                let lines = (natural / inner).ceil().max(1.);
                node.size = Size {
                    width: style.width.unwrap_or(natural + px * 2.).min(available),
                    height: style
                        .height
                        .unwrap_or(lines * style.font_size as f32 * 1.4 + py * 2.),
                };
                node.measure_key = Some(key);
            }
        } else {
            let mut children_changed = false;
            let count = node.children.len();
            let mut flow_count = 0usize;
            let mut extent = 0.;
            let mut cross: f32 = 0.;
            for i in 0..count {
                let child = self.nodes.get(entity).unwrap().children[i];
                children_changed |= self.layout(child, inner);
                let child_node = self.nodes.get(child).unwrap();
                if child_node.style.absolute.is_some() || child_node.style.overlay {
                    continue;
                }
                flow_count += 1;
                let size = child_node.size;
                match kind {
                    Kind::Row | Kind::ButtonBase => {
                        extent += size.width;
                        cross = cross.max(size.height);
                    }
                    _ => {
                        extent += size.height;
                        cross = cross.max(size.width);
                    }
                }
            }
            let node = self.nodes.get_mut(entity).unwrap();
            let key = LayoutKey {
                flow_count,
                width,
                height: style.height,
                gap: style.gap,
                padding: px,
                padding_y: py,
            };
            if node.layout_key != Some(key) || node.order_dirty || children_changed {
                self.stats.layout_runs += 1;
                let gap = flow_count.saturating_sub(1) as f32 * style.gap;
                node.size = Size {
                    width,
                    height: style.height.unwrap_or(
                        if matches!(kind, Kind::Row | Kind::ButtonBase) {
                            cross + py * 2.
                        } else {
                            extent + gap + py * 2.
                        },
                    ),
                };
                node.layout_key = Some(key);
            }
        }
        self.nodes.get(entity).unwrap().size != previous
    }
}

#[cfg(test)]
mod declaration_storage_tests {
    use super::*;
    use crate::widgets::{button, text};

    #[test]
    fn failed_declaration_preserves_order_and_next_pass_recovers() {
        let mut engine = Engine::default();
        engine
            .frame(|cx| {
                text(cx, "A").key("a");
                text(cx, "B").key("b");
            })
            .unwrap();
        let original = engine.node(engine.root()).unwrap().children.to_vec();
        assert!(
            engine
                .frame(|cx| {
                    text(cx, "B").key("b");
                    text(cx, "B").key("b");
                })
                .is_err()
        );
        assert_eq!(engine.node(engine.root()).unwrap().children, original);
        engine
            .frame(|cx| {
                text(cx, "B").key("b");
                text(cx, "A").key("a");
            })
            .unwrap();
        assert_eq!(
            engine.node(engine.root()).unwrap().children,
            [original[1], original[0]]
        );
    }

    #[test]
    fn interleaved_portals_do_not_report_false_order_changes() {
        let mut engine = Engine::default();
        for measure in [true, false] {
            let view = |cx: &mut UiContext<'_>| {
                for (key, kind) in [("overlay", Kind::Overlay), ("normal", Kind::Text)] {
                    let root = cx.engine.root;
                    cx.engine.declare(
                        root,
                        key.into(),
                        0,
                        kind,
                        Style::default(),
                        Cow::Borrowed(""),
                    );
                }
            };
            let first = engine.frame_inner(view, measure).unwrap();
            let children = engine.node(engine.root()).unwrap().children;
            assert_eq!(engine.node(children[0]).unwrap().kind, Kind::Text);
            assert_eq!(engine.node(children[1]).unwrap().kind, Kind::Overlay);
            assert_eq!(engine.root_overlays(), &children[1..]);
            let second = engine.frame_inner(view, measure).unwrap();
            assert_eq!(second.order_changes, 0);
            assert!(first.created == 0 || first.order_changes > 0);
        }
    }

    #[test]
    fn overlay_suffix_follows_committed_portal_order_and_removal() {
        let mut engine = Engine::default();
        let view = |cx: &mut UiContext<'_>, keys: [&'static str; 2]| {
            for key in keys {
                cx.portal_element(key.into(), Kind::Overlay, Style::default(), "", |_| {});
            }
            text(cx, "Background");
        };
        engine
            .frame_declarations(|cx| view(cx, ["a", "b"]))
            .unwrap();
        let overlays = engine.root_overlays().to_vec();
        assert_eq!(overlays.len(), 2);
        assert!(
            engine
                .frame_declarations(|cx| view(cx, ["b", "b"]))
                .is_err()
        );
        assert_eq!(engine.root_overlays(), overlays);
        engine
            .frame_declarations(|cx| view(cx, ["b", "a"]))
            .unwrap();
        assert_eq!(engine.root_overlays(), [overlays[1], overlays[0]]);
        engine
            .frame_declarations(|cx| {
                text(cx, "Background");
            })
            .unwrap();
        assert!(engine.root_overlays().is_empty());
    }

    #[test]
    fn trim_releases_scratch_without_losing_handles_or_pending_events() {
        let mut engine = Engine::default();
        engine
            .frame(|cx| {
                for i in 0..1024_u64 {
                    button(cx).text("item").key(i);
                }
            })
            .unwrap();
        engine
            .frame(|cx| {
                button(cx).text("item").key(0_u64);
            })
            .unwrap();
        let id = engine.node(engine.root()).unwrap().children[0];
        engine.queue_click(id);
        assert!(engine.declarations.capacity() >= 1024);
        assert!(engine.nodes.get(engine.root).unwrap().children.capacity() >= 1024);
        engine.trim_declaration_buffers();
        assert_eq!(engine.declarations.capacity(), 0);
        assert_eq!(
            engine.nodes.get(engine.root).unwrap().children.capacity(),
            1
        );
        assert_eq!(engine.node(engine.root()).unwrap().children, [id]);
        let mut clicked = false;
        let stats = engine
            .frame(|cx| {
                clicked = button(cx).text("item").key(0_u64).clicked();
            })
            .unwrap();
        assert!(clicked);
        assert_eq!(stats.created, 0);
        assert_eq!(stats.order_changes, 0);
    }
}

#[cfg(test)]
mod range_relation_tests {
    use super::*;
    use crate::widgets::column;

    #[test]
    fn wrapped_thumbs_resolve_to_the_registered_group_and_expire_on_unmount() {
        let mut engine = Engine::default();
        engine
            .frame_declarations(|ui| {
                column(ui).key("group").children(|ui| {
                    column(ui).key("wrapper").children(|ui| {
                        for (key, thumb) in [
                            ("low", SliderThumb::Minimum),
                            ("high", SliderThumb::Maximum),
                        ] {
                            ui.element_with_grid(
                                Key::Static(key),
                                Kind::ValueControl,
                                Style {
                                    slider_thumb: Some(thumb),
                                    ..Default::default()
                                },
                                "",
                                None,
                                |_| {},
                            );
                        }
                    });
                });
            })
            .unwrap();
        let group = engine.find(engine.root(), "group").unwrap();
        let wrapper = engine.find(group, "wrapper").unwrap();
        let low = engine.find(wrapper, "low").unwrap();
        let high = engine.find(wrapper, "high").unwrap();
        engine.range_thumbs.insert(group, [low, high]);
        for (entity, thumb) in [(low, SliderThumb::Minimum), (high, SliderThumb::Maximum)] {
            assert_eq!(engine.range_owner(entity), Some((group, thumb)));
            assert_eq!(engine.range_thumb(group, thumb), Some(entity));
        }
        engine.frame_declarations(|_| {}).unwrap();
        assert!(engine.range_thumbs.is_empty());
        assert_eq!(engine.range_owner(low), None);
    }
}
