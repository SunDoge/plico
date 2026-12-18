//! Hierarchical retained widget tree with O(1) steady-state reconciliation,
//! true O(1) `memo`, Taffy + custom layout, hit-testing, focus, and Scene painting.

use rustc_hash::FxHashMap;
use std::any::{Any, TypeId};
use std::collections::{HashMap, HashSet};
use std::time::Duration;

use kurbo::{Affine, Point as KurboPoint, Rect, TranslateScale};
use peniko::Fill;
use plico::{CursorStyle, DisplayPreferences, Edges, widgets::PrefixSearch};
use plico_renderer::{
    KeyPhase, PointerButton, PointerEvent, PointerId, PointerPhase, PointerProperties, PointerType,
    Scene, SemanticNode, SemanticRole, SemanticSnapshot, SemanticStates, TextContext, UiEvent,
};
use std::sync::Arc;

use crate::{
    key::{Key, NodeId},
    style::{FrameTime, Theme, resolve_color},
    ui::Ui,
    widget::{
        BoxConstraints, DirtyFlags, EventCx, EventResult, LayoutCx, PaintCx, Point, Size, Widget,
    },
};

mod context_menu;
mod gesture;
pub use gesture::GestureAxis;
mod layout_motion;
mod matched;
mod menu_keyboard;
mod placement;
mod scrollbar_hover;
mod spatial;
mod toolbar_keyboard;
mod wheel_motion;

/// Transparent root container widget.
struct RootWidget;

impl Widget for RootWidget {
    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        let safe_area = cx.tree.safe_area;
        let viewport = constraints.max;
        let content_size = Size::new(
            (viewport.width - safe_area.left - safe_area.right).max(0.),
            (viewport.height - safe_area.top - safe_area.bottom).max(0.),
        );
        let content_constraints = BoxConstraints::tight(content_size);
        let origin = Point::new(
            safe_area.left.min(viewport.width),
            safe_area.top.min(viewport.height),
        );
        for child in cx.children() {
            cx.layout_child(child, content_constraints);
            cx.place_child(child, origin);
        }
        viewport
    }

    fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        cx.paint_children(scene);
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

/// Transparent wrapper for explicit scopes and memoized subtrees.
pub(crate) struct PassThroughWidget {
    pub(crate) dep: Option<Box<dyn Any>>,
}

impl PassThroughWidget {
    pub(crate) fn scope() -> Self {
        Self { dep: None }
    }
}

impl Widget for PassThroughWidget {
    fn taffy_style(&self) -> taffy::Style {
        taffy::Style {
            size: taffy::Size {
                width: taffy::Dimension::percent(1.0),
                height: taffy::Dimension::percent(1.0),
            },
            ..taffy::Style::DEFAULT
        }
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        let children = cx.children();
        let mut max_w: f32 = 0.;
        let mut max_h: f32 = 0.;
        for child in children {
            let sz = cx.layout_child(child, constraints);
            cx.place_child(child, Point::ZERO);
            max_w = max_w.max(sz.width);
            max_h = max_h.max(sz.height);
        }
        constraints.constrain(Size::new(max_w, max_h))
    }

    fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        cx.paint_children(scene);
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

/// Retained slot for one mounted [`Widget`] node.
pub(crate) struct WidgetPod {
    id: NodeId,
    pub(crate) scope: u64,
    pub(crate) parent: Option<NodeId>,
    pub(crate) widget_type: TypeId,
    pub(crate) widget: Option<Box<dyn Widget>>,
    pub(crate) children: Vec<(Key, NodeId)>,
    pub(crate) duplicate_children: bool,
    pub(crate) hit_axis: std::cell::Cell<placement::HitAxis>,
    pub(crate) origin: Point,
    // Position at which native glyphs are snapped. Placement deltas stay fractional.
    pub(crate) layout_rest: Point,
    pub(crate) layout_motion: Option<Box<layout_motion::LayoutMotion>>,
    pub(crate) size: Size,
    pub(crate) layout_hidden: bool,
    pub(crate) style_motion_active: bool,
    pub(crate) world_rect: Rect,
    pub(crate) world_scale: f64,
    pub(crate) presentation: crate::Presentation,
    // Keep the glyph phase stable for directly sampled poses as well as runtime tweens.
    pub(crate) text_rest: [f32; 2],
    pub(crate) dirty: DirtyFlags,
    pub(crate) last_constraints: Option<BoxConstraints>,
    pub(crate) taffy: crate::shared_layout::LayoutSlot,
    pub(crate) cached_scene: Option<Scene>,
    pub(crate) last_paint_state: (bool, bool, bool, bool),
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum GlyphRaster {
    Hinted,
    Device,
    Transformed,
}

pub(crate) fn glyph_raster(scale: f64) -> GlyphRaster {
    if (scale - 1.).abs() < 1e-9 {
        GlyphRaster::Hinted
    } else if (0.875..=1.125).contains(&scale) {
        // Control springs should transform the glyphs shaped at layout density.
        // Keep larger zooms at their actual density to preserve detail.
        GlyphRaster::Device
    } else {
        GlyphRaster::Transformed
    }
}

fn append_presented(scene: &mut Scene, content: Scene, transform: Affine, opacity: f32, blur: f32) {
    if opacity <= 0. {
        return;
    }
    if blur > 0. {
        scene.push_filtered_layer(
            opacity,
            transform,
            plico_renderer::filter::GaussianBlur {
                sigma: blur,
                edge: plico_renderer::filter::BlurEdge::Transparent,
            },
        );
        scene.append_cached_scene(content, transform);
        scene.pop_layer();
    } else if opacity == 1. {
        scene.append_cached_scene(content, transform);
    } else {
        scene.push_opacity_layer(opacity);
        scene.append_cached_scene(content, transform);
        scene.pop_layer();
    }
}

impl WidgetPod {
    fn anonymous_layout(&self) -> bool {
        self.widget_type == TypeId::of::<PassThroughWidget>()
            || self
                .widget
                .as_deref()
                .and_then(|w| w.as_any().downcast_ref::<crate::widgets::FlexWidget>())
                .is_some_and(crate::widgets::FlexWidget::anonymous_layout)
    }

    pub(crate) fn placement(&self) -> Affine {
        let (origin, size) = self.displayed_box();
        self.presentation.placement(origin, size).into()
    }

    pub(crate) fn world_to_local(&self, point: KurboPoint) -> kurbo::Vec2 {
        (point - self.world_rect.origin()) / self.world_scale
    }

    pub(crate) fn local_to_world(&self, point: kurbo::Vec2) -> KurboPoint {
        self.world_rect.origin() + point * self.world_scale
    }

    // Event handlers use unscaled widget units with the window-relative origin.
    fn event_rect(&self) -> Rect {
        let (_, size) = self.displayed_box();
        Rect::from_origin_size(
            self.world_rect.origin(),
            (f64::from(size.width), f64::from(size.height)),
        )
    }

    fn event_point(&self, point: KurboPoint) -> KurboPoint {
        self.world_rect.origin() + self.world_to_local(point)
    }
}

/// Scoped typed environment stack for retained declarations.
#[derive(Default)]
pub(crate) struct EnvStack {
    slots: HashMap<TypeId, Vec<Box<dyn Any>>>,
}

impl EnvStack {
    pub(crate) fn push<T: 'static>(&mut self, value: T) {
        self.slots
            .entry(TypeId::of::<T>())
            .or_default()
            .push(Box::new(value));
    }

    pub(crate) fn pop<T: 'static>(&mut self) {
        if let Some(stack) = self.slots.get_mut(&TypeId::of::<T>()) {
            stack.pop();
        }
    }

    #[inline]
    pub(crate) fn get<T: 'static>(&self) -> Option<&T> {
        self.slots
            .get(&TypeId::of::<T>())?
            .last()?
            .downcast_ref::<T>()
    }
}

pub(crate) struct PaintSchedule {
    pub(crate) at: Duration,
    pub(crate) next_frame: bool,
}

#[derive(Clone, Copy)]
struct SecondaryPress {
    owner: NodeId,
    pointer: PointerId,
    click: bool,
}

/// Internal storage of [`Tree`], borrowed by [`LayoutCx`] and [`PaintCx`].
pub(crate) type LayoutObserver = Box<dyn Fn(&TreeInner) -> bool>;

pub(crate) struct TreeInner {
    pods: Vec<Option<WidgetPod>>,
    // Local keys are needed for checkpoints even before a parent's pending children are published.
    checkpoint_local_keys: Vec<Key>,
    free: Vec<usize>,
    layout_pool: crate::shared_layout::LayoutPool,
    pub(crate) root: NodeId,
    pub(crate) storage: Option<Box<crate::persisted_state::StateStorage>>,
    pub(crate) memo_generation: u64,
    pub(crate) inspector_picker: Option<crate::widgets::inspector::picker::PickerTarget>,
    pub(crate) hovered: Option<NodeId>,
    gestures: gesture::GestureArena,
    pub(crate) pressed: Option<NodeId>,
    pressed_pointer: PointerProperties,
    secondary_pressed: Option<SecondaryPress>,
    pointer_position: Option<KurboPoint>,
    scrollbar_hover: Vec<NodeId>,
    scrollbar_hover_scratch: Vec<NodeId>,
    pub(crate) focused: Option<NodeId>,
    pub(crate) focus_restored_from_popup: Option<NodeId>,
    pub(crate) scoped_shortcuts: HashMap<NodeId, &'static [plico::Shortcut]>,
    pub(crate) accessibility: crate::accessibility::Accessibility,
    pub(crate) pending_shortcut: Option<(NodeId, plico::Shortcut)>,
    pub(crate) pending_inline_event: Option<NodeId>,
    pub(crate) pending_urls: std::collections::VecDeque<String>,
    pub(crate) pending_dialogs: std::collections::VecDeque<crate::dialogs::PendingDialog>,
    focus_reveal: Option<NodeId>,
    pub(crate) scroll_reveal: Option<(NodeId, Option<[f32; 2]>)>,
    pub(crate) option_focus: Option<NodeId>,
    pub(crate) focus_revision: u64,
    pub(crate) focus_rebuild_revision: u64,
    pub(crate) window_focused: bool,
    pub(crate) focus_visible: bool,
    pub(crate) multi_click_settings: plico_renderer::MultiClickSettings,
    pub(crate) presentation_lead: Duration,
    pub(crate) event_time: Duration,
    pub(crate) visited: usize,
    pub(crate) created: usize,
    pub(crate) removed: usize,
    pub(crate) duplicate_keys: usize,
    pub(crate) first_duplicate: Option<(NodeId, Key, &'static str)>,
    pub(crate) svg_cache: plico_renderer::svg::SvgCache,
    pub(crate) layout_runs: usize,
    measurements: FxHashMap<NodeId, crate::layout_measurements::LayoutMeasurements>,
    measuring: bool,
    deferred_placements: usize,
    placement_roots: HashSet<NodeId>,
    placement_visits: usize,
    pub(crate) matches: matched::Matches,
    pub(crate) layout_active: rustc_hash::FxHashSet<NodeId>,
    pub(crate) position_scope: Option<(NodeId, plico::Animation)>,
    layout_window: Option<(Size, f64)>,
    layout_instant: bool,
    pub(crate) style_motions: FxHashMap<NodeId, crate::style_motion::StyleMotion>,
    pub(crate) live: crate::presentation::LiveBindings,
    pub(crate) presentation_motions: FxHashMap<NodeId, crate::presentation::PlacementMotion>,
    pub(crate) animate_scroll: bool,
    wheel_motions: HashSet<NodeId>,
    pub(crate) layout_needs_rebuild: bool,
    pub(crate) layout_observers: Vec<LayoutObserver>,
    layout_observers_pending: bool,
    pub(crate) paint_runs: usize,
    pub(crate) paint_deadlines: HashMap<NodeId, PaintSchedule>,
    pub(crate) pointer_paint: Vec<NodeId>,
    due_paint: Vec<NodeId>,
    pub(crate) overlays: Vec<NodeId>,
    overlay_target_rects: HashMap<NodeId, Option<Rect>>,
    overlay_layout_runs: usize,
    pub(crate) image_flights: Vec<(NodeId, Scene)>,
    pub(crate) modal_openers: HashMap<NodeId, NodeId>,
    pub(crate) shortcut_capture: Option<Box<crate::widgets::shortcut_recorder::Capture>>,
    pub(crate) hover_groups: rustc_hash::FxHashSet<NodeId>,
    pub(crate) preview_anchors: rustc_hash::FxHashSet<NodeId>,
    pub(crate) popup_controls: HashMap<NodeId, NodeId>,
    menu_search: Option<(NodeId, PrefixSearch)>,
    // A projected toolbar command opens its original menu from the visible overflow button.
    pub(crate) overflow_openers: HashMap<NodeId, NodeId>,
    pub(crate) relocated_popups: HashMap<NodeId, NodeId>,
    pub(crate) native_drags: crate::native_drag_source::NativeDrags,
    pub(crate) native_drops: crate::native_drop::NativeDrops,
    pub(crate) native_menus: crate::widgets::native_menu::NativeMenus,
    pub(crate) embedded_views: crate::embedded_view::EmbeddedViews,
    pub(crate) hosted: crate::source::hosted::HostedServices,
    pub(crate) semantics_revision: u64,
    pub(crate) announcements: Vec<String>,
    pub(crate) format_buf: String,
    pub(crate) canvas_drawing: plico::drawing::Drawing,
    pub(crate) env: EnvStack,
    pub(crate) viewport: Size,
    pub(crate) fractional_layout: bool,
    pub(crate) visibility: crate::visibility::Visibility,
    pub(crate) local_states: crate::local_state::LocalStates,
    pub(crate) tooltips: crate::tooltip::Tooltips,
    pub(crate) text_selection: crate::selection::Selection,
    pub(crate) display_preferences: DisplayPreferences,
    pub(crate) window_occluded: bool,
    pub(crate) rebuild_inbox: std::sync::Arc<crate::rebuild::RebuildInbox>,
    pub(crate) safe_area: Edges<f32>,
    pub(crate) device_scale: f64,
    pub(crate) animation_requested: bool,
    pub(crate) animation_owners: Vec<NodeId>,
    pub(crate) declaration_requested: bool,
    pub(crate) rebuild_at: Option<std::time::Duration>,
}

impl TreeInner {
    fn new() -> Self {
        let root = NodeId::allocate(0);
        Self {
            pods: vec![Some(Self::new_pod(
                root,
                None,
                0,
                TypeId::of::<RootWidget>(),
                Box::new(RootWidget),
            ))],
            checkpoint_local_keys: vec![Key::pos(0)],
            free: Vec::new(),
            layout_pool: Default::default(),
            root,
            storage: None,
            memo_generation: 0,
            inspector_picker: None,
            hovered: None,
            gestures: Default::default(),
            pressed: None,
            pressed_pointer: PointerProperties::default(),
            secondary_pressed: None,
            pointer_position: None,
            scrollbar_hover: Vec::new(),
            scrollbar_hover_scratch: Vec::new(),
            focused: None,
            focus_restored_from_popup: None,
            scoped_shortcuts: HashMap::new(),
            accessibility: Default::default(),
            pending_shortcut: None,
            pending_inline_event: None,
            pending_urls: Default::default(),
            pending_dialogs: Default::default(),
            focus_reveal: None,
            scroll_reveal: None,
            option_focus: None,
            focus_revision: 0,
            focus_rebuild_revision: 0,
            window_focused: true,
            focus_visible: true,
            multi_click_settings: Default::default(),
            presentation_lead: Duration::ZERO,
            event_time: Duration::ZERO,
            visited: 0,
            created: 0,
            removed: 0,
            duplicate_keys: 0,
            first_duplicate: None,
            svg_cache: Default::default(),
            layout_runs: 0,
            measurements: FxHashMap::default(),
            measuring: false,
            deferred_placements: 0,
            placement_roots: HashSet::new(),
            placement_visits: 0,
            matches: Default::default(),
            layout_active: Default::default(),
            position_scope: None,
            layout_window: None,
            layout_instant: false,
            live: Default::default(),
            presentation_motions: FxHashMap::default(),
            style_motions: FxHashMap::default(),
            animate_scroll: false,
            wheel_motions: HashSet::new(),
            layout_needs_rebuild: false,
            layout_observers: Vec::new(),
            layout_observers_pending: false,
            paint_runs: 0,
            paint_deadlines: HashMap::new(),
            pointer_paint: Vec::new(),
            due_paint: Vec::new(),
            overlays: Vec::new(),
            overlay_target_rects: HashMap::new(),
            overlay_layout_runs: 0,
            image_flights: Vec::new(),
            modal_openers: HashMap::new(),
            shortcut_capture: None,
            hover_groups: Default::default(),
            preview_anchors: Default::default(),
            popup_controls: HashMap::new(),
            menu_search: None,
            overflow_openers: HashMap::new(),
            relocated_popups: HashMap::new(),
            native_drags: Default::default(),
            native_drops: Default::default(),
            native_menus: Default::default(),
            hosted: Default::default(),
            embedded_views: Default::default(),
            semantics_revision: 0,
            announcements: Vec::new(),
            format_buf: String::new(),
            canvas_drawing: Default::default(),
            env: EnvStack::default(),
            viewport: Size::new(800., 600.),
            fractional_layout: false,
            visibility: Default::default(),
            local_states: Default::default(),
            tooltips: Default::default(),
            text_selection: Default::default(),
            display_preferences: DisplayPreferences::default(),
            window_occluded: false,
            rebuild_inbox: Default::default(),
            safe_area: Edges::all(0.),
            device_scale: 1.,
            animation_requested: false,
            animation_owners: Vec::new(),
            declaration_requested: false,
            rebuild_at: None,
        }
    }

    pub(crate) fn alloc_pod(
        &mut self,
        parent: Option<NodeId>,
        identity: crate::key::ChildIdentity,
        widget_type: TypeId,
        widget: Box<dyn Widget>,
    ) -> NodeId {
        self.created += 1;
        let slot = self.free.pop().unwrap_or(self.pods.len());
        let id = NodeId::allocate(slot);
        let mut pod = Self::new_pod(id, parent, identity.scope, widget_type, widget);
        pod.taffy = self.layout_pool.acquire();
        if slot == self.pods.len() {
            self.pods.push(Some(pod));
            self.checkpoint_local_keys.push(identity.key);
        } else {
            self.pods[slot] = Some(pod);
            self.checkpoint_local_keys[slot] = identity.key;
        }
        id
    }

    pub(crate) fn checkpoint_key(&self, id: NodeId, scope: u64) -> Key {
        crate::key::ChildIdentity {
            key: self.checkpoint_local_keys[id.slot()],
            scope,
        }
        .encoded_key()
    }

    fn new_pod(
        id: NodeId,
        parent: Option<NodeId>,
        scope: u64,
        widget_type: TypeId,
        widget: Box<dyn Widget>,
    ) -> WidgetPod {
        let presentation = widget.presentation();
        WidgetPod {
            id,
            scope,
            parent,
            widget_type,
            presentation,
            text_rest: presentation.translation(),
            widget: Some(widget),
            children: Vec::new(),
            duplicate_children: false,
            hit_axis: Default::default(),
            origin: Point::ZERO,
            layout_rest: Point::ZERO,
            layout_motion: None,
            size: Size::ZERO,
            layout_hidden: false,
            style_motion_active: false,
            world_rect: Rect::ZERO,
            world_scale: 1.,
            dirty: DirtyFlags::ALL,
            last_constraints: None,
            taffy: Default::default(),
            cached_scene: None,
            last_paint_state: (false, false, false, false),
        }
    }

    pub(crate) fn apply_presentation(&mut self, id: NodeId, value: crate::Presentation) {
        let composed = self.live.compose(id, value);
        self.apply_composed_presentation(id, composed);
    }

    pub(crate) fn apply_composed_presentation(&mut self, id: NodeId, value: crate::Presentation) {
        let pod = self.pod_mut(id);
        if pod.presentation == value {
            return;
        }
        let repositioned = !pod.presentation.same_transform(value);
        pod.presentation = value;
        let parent = pod.parent;
        if repositioned {
            self.placement_roots.insert(id);
        }
        // The parent assembles the positioned or faded fragment; the local paint stays cached.
        if let Some(parent) = parent {
            self.mark_dirty(parent, DirtyFlags::PAINT);
        }
    }

    /// Propagate dirty flags upward so unchanged sibling subtrees stay cached.
    pub(crate) fn mark_dirty(&mut self, id: NodeId, mut flags: DirtyFlags) {
        if flags.contains(DirtyFlags::PLACEMENT) {
            flags.remove(DirtyFlags::PLACEMENT);
            self.cancel_presentation_motion(id);
            if let Some(widget) = self.pod(id).widget.as_deref() {
                let presentation = widget.presentation();
                self.apply_presentation(id, presentation);
            }
        }
        if flags.is_empty() {
            return;
        }
        let mut current = Some(id);
        while let Some(nid) = current {
            let Some(pod) = self.pods.get_mut(nid.slot()).and_then(Option::as_mut) else {
                break;
            };
            if flags.contains(DirtyFlags::LAYOUT) {
                self.measurements.remove(&nid);
                pod.taffy.invalidate();
            }
            let prev = pod.dirty;
            pod.dirty.insert(flags);
            if flags.contains(DirtyFlags::PAINT) {
                pod.cached_scene = None;
            }
            // Portals have their own scene entry. A paint-only change inside
            // one does not invalidate the cached scene behind it.
            if pod.dirty == prev
                || (flags == DirtyFlags::PAINT
                    && pod.widget.as_deref().is_some_and(Widget::is_overlay))
            {
                break;
            }
            current = pod.parent;
        }
    }

    pub(crate) fn remove_subtree(&mut self, id: NodeId) {
        if self
            .inspector_picker
            .as_ref()
            .is_some_and(|(root, _)| *root == id)
        {
            self.inspector_picker = None;
        }
        if let Some(pod) = self.pods[id.slot()].take() {
            self.measurements.remove(&id);
            self.removed += 1;
            self.live.remove(id);
            self.matches.remove(id);
            self.layout_active.remove(&id);
            self.presentation_motions.remove(&id);
            if pod.style_motion_active {
                self.style_motions.remove(&id);
            }
            self.wheel_motions.remove(&id);
            self.text_selection.set_scope(id, false);
            if !self.paint_deadlines.is_empty() {
                self.paint_deadlines.remove(&id);
            }
            self.layout_pool.release(pod.taffy);
            self.free.push(id.slot());
            if self.hovered == Some(id) {
                self.hovered = None;
            }
            if self.pressed == Some(id) {
                self.gestures.clear();
                self.pressed = None;
            }
            if self
                .secondary_pressed
                .is_some_and(|press| press.owner == id)
            {
                self.secondary_pressed = None;
            }
            if self.focused == Some(id) {
                self.focused = None;
                self.focus_revision = self.focus_revision.wrapping_add(1);
            }
            self.overflow_openers.remove(&id);
            self.overflow_openers.retain(|_, anchor| *anchor != id);
            self.relocated_popups.remove(&id);
            self.relocated_popups.retain(|_, anchor| *anchor != id);
            self.overlays.retain(|&oid| oid != id);
            self.overlay_target_rects.remove(&id);
            self.image_flights.retain(|(node, _)| *node != id);
            self.pointer_paint.retain(|&node| node != id);
            self.visibility.remove(id);
            self.local_states.remove(id);
            self.accessibility.remove(id);
            self.hosted.nodes.retain(|&node| node != id);
            if self
                .shortcut_capture
                .as_ref()
                .is_some_and(|c| c.owner == id)
            {
                self.shortcut_capture = None;
            }
            self.hover_groups.remove(&id);
            self.preview_anchors.remove(&id);
            self.tooltips.remove(id);
            self.scoped_shortcuts.remove(&id);
            self.native_drags.remove(id);
            self.native_drops.remove(id);
            if self.native_menus.remove(id) {
                self.tooltips.popup_closed(id);
            }
            if let Some(anchor) = pod.widget.as_deref().and_then(Widget::overlay_anchor)
                && self.popup_controls.get(&anchor) == Some(&id)
            {
                self.popup_controls.remove(&anchor);
                self.tooltips.popup_closed(anchor);
            }
            for (_, child) in pod.children {
                self.remove_subtree(child);
            }
            let opener = self.modal_openers.remove(&id);
            if self.focused.is_none()
                && let Some(target) = opener
                && self
                    .get_pod(target)
                    .and_then(|p| p.widget.as_deref())
                    .is_some_and(Widget::focusable)
            {
                self.set_focus(Some(target));
            }
        }
    }

    #[inline]
    pub(crate) fn get_pod(&self, id: NodeId) -> Option<&WidgetPod> {
        self.pods
            .get(id.slot())?
            .as_ref()
            .filter(|pod| pod.id == id)
    }

    #[inline]
    pub(crate) fn pod(&self, id: NodeId) -> &WidgetPod {
        let pod = self.pods[id.slot()].as_ref().expect("valid NodeId");
        assert_eq!(pod.id, id, "stale or foreign layout handle");
        pod
    }

    #[inline]
    pub(crate) fn pod_mut(&mut self, id: NodeId) -> &mut WidgetPod {
        let pod = self.pods[id.slot()].as_mut().expect("valid NodeId");
        assert_eq!(pod.id, id, "stale or foreign layout handle");
        pod
    }

    pub(crate) fn node_count(&self) -> usize {
        self.pods.len() - self.free.len()
    }

    pub(crate) fn rect_of(&self, id: NodeId) -> Option<Rect> {
        let pod = self.get_pod(id)?;
        pod.last_constraints.map(|_| pod.world_rect)
    }

    pub(crate) fn children_of(&self, id: NodeId) -> Vec<NodeId> {
        self.pod(id).children.iter().map(|&(_, c)| c).collect()
    }

    pub(crate) fn layout_hidden(&self, mut id: NodeId) -> bool {
        while let Some(pod) = self.get_pod(id) {
            if pod.layout_hidden {
                return true;
            }
            let Some(parent) = pod.parent else {
                return false;
            };
            id = parent;
        }
        true
    }

    /// Exclude a mounted child from presentation and input without changing its key
    /// or discarding its retained state. Layout can still measure it.
    pub(crate) fn set_layout_hidden(&mut self, child: NodeId, hidden: bool) {
        if self.pod(child).layout_hidden == hidden {
            return;
        }
        self.pod_mut(child).layout_hidden = hidden;
        if hidden && let Some(motion) = &mut self.pod_mut(child).layout_motion {
            motion.hide();
            self.layout_active.remove(&child);
        }
        self.mark_dirty(child, DirtyFlags::PAINT | DirtyFlags::ACCESS);
        if hidden {
            self.release_input(child);
        }
    }

    pub(crate) fn release_input(&mut self, child: NodeId) {
        if self.hovered.is_some_and(|id| self.contains_node(child, id)) {
            self.layout_needs_rebuild |= self.set_hovered(None).request_rebuild;
        }
        if self.pressed.is_some_and(|id| self.contains_node(child, id)) {
            self.gestures.clear();
            self.pressed = None;
        }
        if self
            .secondary_pressed
            .is_some_and(|press| self.contains_node(child, press.owner))
        {
            self.secondary_pressed = None;
        }
        if self.focused.is_some_and(|id| self.contains_node(child, id)) {
            self.set_focus(None);
        }
    }

    pub(crate) fn set_child_origin(&mut self, child: NodeId, origin: Point) {
        self.set_child_placement(child, origin, origin);
    }

    pub(crate) fn set_child_placement(&mut self, child: NodeId, origin: Point, rest: Point) {
        let pod = self.pod_mut(child);
        pod.origin = origin;
        pod.layout_rest = rest;
    }

    fn scope_child_style(&self, pod: &WidgetPod) -> Option<taffy::Style> {
        let widget = pod.widget.as_deref()?;
        if widget.is_overlay() {
            return None;
        }
        if pod.widget_type == TypeId::of::<PassThroughWidget>() {
            // A scope around one visual child inherits its outer style even
            // when it also owns state, animation channels or overlays.
            let mut styles = pod
                .children
                .iter()
                .filter_map(|&(_, child)| self.scope_child_style(self.pod(child)));
            let first = styles.next()?;
            if styles.next().is_none() {
                return Some(first);
            }
        }
        let style = widget.taffy_style();
        (style.display != taffy::Display::None).then_some(style)
    }

    pub(crate) fn taffy_style_of(&self, child: NodeId) -> taffy::Style {
        let pod = self.pod(child);
        if pod.widget_type == TypeId::of::<PassThroughWidget>() {
            self.scope_child_style(pod).unwrap_or(taffy::Style {
                display: taffy::Display::None,
                ..taffy::Style::DEFAULT
            })
        } else {
            pod.widget
                .as_deref()
                .map_or(taffy::Style::DEFAULT, Widget::taffy_style)
        }
    }

    pub(crate) fn is_measuring(&self) -> bool {
        self.measuring
    }

    /// A widget used only the intrinsic constraints to report its size.
    /// A final placement may still be needed with identical constraints.
    pub(crate) fn defer_intrinsic_placement(&mut self) {
        self.deferred_placements += 1;
    }

    pub(crate) fn measure_node(
        &mut self,
        id: NodeId,
        constraints: BoxConstraints,
        text: &mut TextContext,
        theme: &Theme,
    ) -> crate::layout_measurements::LayoutMeasurement {
        let pod = self.pod_mut(id);
        if let Some(widget) = pod.widget.as_deref_mut()
            && !widget.is_overlay()
            && let Some((size, baselines)) = widget.measure_intrinsic(constraints, text, theme)
        {
            return crate::layout_measurements::LayoutMeasurement { size, baselines };
        }
        if pod.dirty.contains(DirtyFlags::LAYOUT) {
            self.measurements.remove(&id);
        } else if let Some(size) = self
            .measurements
            .get(&id)
            .and_then(|measurements| measurements.get(constraints))
        {
            return size;
        }
        let previous = std::mem::replace(&mut self.measuring, true);
        let size = self.layout_node(id, constraints, text, theme);
        self.measuring = previous;
        let result = crate::layout_measurements::LayoutMeasurement {
            size,
            baselines: self
                .pod(id)
                .taffy
                .get()
                .and_then(crate::shared_layout::NodeLayout::baselines)
                .unwrap_or_else(|| {
                    self.pod(id)
                        .widget
                        .as_deref()
                        .map_or([None; 2], Widget::layout_baselines)
                }),
        };
        self.measurements
            .entry(id)
            .or_default()
            .insert(constraints, result);
        result
    }

    pub(crate) fn layout_node(
        &mut self,
        id: NodeId,
        constraints: BoxConstraints,
        text: &mut TextContext,
        theme: &Theme,
    ) -> Size {
        if self
            .pod(id)
            .widget
            .as_deref()
            .is_some_and(Widget::is_overlay)
        {
            return Size::ZERO;
        }
        self.layout_node_direct(id, constraints, text, theme)
    }

    pub(crate) fn layout_node_direct(
        &mut self,
        id: NodeId,
        constraints: BoxConstraints,
        text: &mut TextContext,
        theme: &Theme,
    ) -> Size {
        {
            let pod = self.pod(id);
            if !pod.dirty.contains(DirtyFlags::LAYOUT) && pod.last_constraints == Some(constraints)
            {
                return pod.size;
            }
        }
        self.layout_runs += 1;
        let pod = self.pod_mut(id);
        if let Some(layout) = pod.taffy.get_mut() {
            layout.clear_applied_baselines();
        }
        let mut widget = pod.widget.take().expect("re-entrant widget layout");
        let deferred_placements = self.deferred_placements;
        let size = {
            let mut cx = LayoutCx {
                tree: self,
                text,
                theme,
                node_id: id,
            };
            widget.layout(&mut cx, constraints)
        };
        let needs_final_layout = deferred_placements != self.deferred_placements;
        let pod = self.pod_mut(id);
        pod.widget = Some(widget);
        if pod.size != size {
            pod.cached_scene = None;
            pod.dirty.insert(DirtyFlags::PAINT);
        }
        pod.size = size;
        pod.last_constraints = (!needs_final_layout).then_some(constraints);
        pod.dirty.remove(DirtyFlags::LAYOUT);
        size
    }

    pub(crate) fn paint_node(
        &mut self,
        id: NodeId,
        parent_origin: KurboPoint,
        scene: &mut Scene,
        text: &mut TextContext,
        theme: &Theme,
    ) {
        let pod = self.pod(id);
        if self.matches.flying.contains(&id)
            || pod.layout_hidden
            || pod.widget.as_deref().is_some_and(Widget::is_overlay)
        {
            return;
        }
        self.paint_node_direct(
            id,
            Affine::translate(parent_origin.to_vec2()),
            scene,
            text,
            theme,
        );
    }

    pub(crate) fn paint_node_direct(
        &mut self,
        id: NodeId,
        parent_transform: Affine,
        scene: &mut Scene,
        text: &mut TextContext,
        theme: &Theme,
    ) {
        let focused = self.window_focused && self.focused == Some(id);
        let state = (
            self.hovered == Some(id),
            self.pressed == Some(id),
            focused,
            focused && self.focus_visible,
        );
        let (transform, size, opacity, blur, text_motion) = {
            let pod = self.pod(id);
            if pod.world_scale == 0. {
                return;
            }
            let mut text_motion = pod.presentation.text_motion(pod.text_rest);
            let (origin, size) = pod.displayed_box();
            if origin != pod.layout_rest && pod.world_scale == 1. {
                // Whole physical pixels already preserve the resting glyph phase.
                let residual = |origin: f32, rest: f32| {
                    ((f64::from(origin) - f64::from(rest)) * self.device_scale).fract()
                        / self.device_scale
                };
                text_motion += kurbo::Vec2::new(
                    residual(origin.x, pod.layout_rest.x),
                    residual(origin.y, pod.layout_rest.y),
                );
            }
            let transform = parent_transform * pod.placement();
            let blur = if pod.presentation.blur > 0. {
                // The backend caps the kernel in physical pixels. Stay below
                // the cap after nested uniform scales and HiDPI are applied.
                let physical_scale = (pod.world_scale * self.device_scale).max(1.);
                pod.presentation.blur.min((63. / physical_scale) as f32)
            } else {
                0.
            };
            if !pod.dirty.contains(DirtyFlags::PAINT)
                && pod.last_paint_state == state
                && let Some(cached) = &pod.cached_scene
            {
                append_presented(
                    scene,
                    cached.clone().with_text_motion(text_motion),
                    transform,
                    pod.presentation.opacity,
                    blur,
                );
                return;
            }
            (transform, size, pod.presentation.opacity, blur, text_motion)
        };

        self.paint_runs += 1;
        if !self.paint_deadlines.is_empty() {
            self.paint_deadlines.remove(&id);
        }
        self.image_flights.retain(|(node, _)| *node != id);
        let widget = match self.pod_mut(id).widget.take() {
            Some(w) => w,
            None => return,
        };
        let local_rect = Rect::new(0., 0., f64::from(size.width), f64::from(size.height));
        let mut local_scene = Scene::new();
        {
            let mut cx = PaintCx {
                tree: self,
                text,
                theme,
                node_id: id,
                rect: local_rect,
                hovered: state.0,
                pressed: state.1,
                focused: state.2,
                focus_visible: state.3,
            };
            widget.paint(&mut cx, &mut local_scene);
        }
        append_presented(
            scene,
            local_scene.clone().with_text_motion(text_motion),
            transform,
            opacity,
            blur,
        );

        let pod = self.pod_mut(id);
        pod.widget = Some(widget);
        pod.cached_scene = Some(local_scene);
        pod.last_paint_state = state;
        pod.dirty.remove(DirtyFlags::PAINT);
    }

    fn wheel_target(&self, id: NodeId, point: KurboPoint) -> Option<NodeId> {
        let pod = self.pod(id);
        if pod.layout_hidden
            || !pod.world_rect.contains(point)
            || pod.widget.as_deref().is_some_and(Widget::is_inert)
        {
            return None;
        }
        let promoted = pod
            .widget
            .as_deref()
            .map_or(&[][..], Widget::pointer_priority_children);
        for &child in promoted
            .iter()
            .rev()
            .filter(|&&child| {
                self.get_pod(child)
                    .is_some_and(|pod| pod.parent == Some(id))
            })
            .chain(
                self.hit_candidates(pod, point)
                    .iter()
                    .rev()
                    .map(|(_, child)| child)
                    .filter(|child| !promoted.contains(child)),
            )
        {
            if let Some(target) = self.wheel_target(child, point) {
                return Some(target);
            }
        }
        // Paint-only siblings and transparent scopes must not intercept wheel input.
        let widget = pod.widget.as_deref()?;
        (widget.accepts_wheel()
            && widget.pointer_hit_test(KurboPoint::ORIGIN + pod.world_to_local(point)))
        .then_some(id)
    }

    pub(crate) fn pointer_position(&self) -> Option<KurboPoint> {
        self.pointer_position
    }

    pub(crate) fn pointer_target(&self, point: KurboPoint) -> Option<NodeId> {
        self.hit_at(point, |id, widget, overlay| {
            (overlay.is_some() || widget.interactive() || self.caption_control(id).is_some())
                .then_some(id)
        })
    }

    pub(crate) fn pointer_cursor(&self) -> CursorStyle {
        if self.inspector_picker.as_ref().is_some_and(|(_, picker)| {
            let state = picker.get();
            state.active && state.hovered.is_some()
        }) {
            return CursorStyle::Crosshair;
        }
        if let Some(cursor) = self
            .pressed
            .and_then(|id| self.get_pod(id)?.widget.as_deref()?.captured_cursor())
        {
            return cursor;
        }
        if self.text_selection.dragging() {
            return CursorStyle::Text;
        }
        self.pointer_position
            .and_then(|point| {
                let selectable = self.selection_hit(point);
                self.hit_at(point, |id, widget, overlay| {
                    overlay
                        .or_else(|| (selectable == Some(id)).then_some(CursorStyle::Text))
                        .or_else(|| self.caption_control(id).map(|_| CursorStyle::Pointer))
                        .or_else(|| widget.pointer_cursor())
                })
            })
            .unwrap_or_default()
    }

    pub(crate) fn hit_at<T>(
        &self,
        point: KurboPoint,
        query: impl Fn(NodeId, &dyn Widget, Option<CursorStyle>) -> Option<T> + Copy,
    ) -> Option<T> {
        for &overlay in self.overlays.iter().rev() {
            if let Some(hit) = self.hit_node(overlay, point, query) {
                return Some(hit);
            }
            if self
                .pod(overlay)
                .widget
                .as_deref()
                .is_some_and(Widget::is_modal)
            {
                return None;
            }
        }
        for &id in self.matches.flying.iter().rev() {
            if !self.is_inert(id)
                && let Some(hit) = self.hit_node(id, point, query)
            {
                return Some(hit);
            }
        }
        self.hit_node(self.root, point, query)
    }

    fn tooltip_at(&self, point: KurboPoint) -> Option<(NodeId, Option<crate::tooltip::InlineTip>)> {
        self.hit_at(point, |id, widget, _| {
            if self.tooltips.is_inline_anchor(id) {
                let pod = self.pod(id);
                let local = KurboPoint::ORIGIN + pod.world_to_local(point);
                let mut tip = widget
                    .as_any()
                    .downcast_ref::<crate::widgets::TextWidget>()?
                    .inline_tip(id, local)?;
                tip.rect = Rect::from_points(
                    pod.local_to_world(tip.rect.origin().to_vec2()),
                    pod.local_to_world(kurbo::Vec2::new(tip.rect.x1, tip.rect.y1)),
                )
                .intersect(pod.world_rect);
                return Some((id, Some(tip)));
            }
            self.tooltips.contains(id).then_some((id, None))
        })
    }

    pub(crate) fn refresh_tooltips(&mut self) -> bool {
        if self.tooltips.is_empty() {
            return false;
        }
        let (hover, inline) = self
            .pointer_position
            .filter(|_| self.window_focused)
            .and_then(|point| self.tooltip_at(point))
            .map_or((None, None), |(id, inline)| (Some(id), inline));
        let inline_changed = self.tooltips.set_inline_hover(inline, self.event_time);
        let focused_inline = self.focused_inline_tip();
        let focus_changed = self.tooltips.set_inline_focus(focused_inline);
        let focus = self.focused.filter(|&id| {
            self.window_focused
                && self.tooltips.contains(id)
                && !self.is_inert(id)
                && self.in_active_modal(id)
        });
        let changed = self.tooltips.refresh(hover, focus, self.event_time);
        if (inline_changed || focus_changed)
            && let Some(layer) = self.tooltips.inline_preview_node()
            && self.get_pod(layer).is_some()
        {
            self.mark_dirty(layer, DirtyFlags::LAYOUT | DirtyFlags::PAINT);
        }
        changed || inline_changed || focus_changed
    }

    fn focused_inline_tip(&self) -> Option<crate::tooltip::InlineTip> {
        use crate::widgets::TextWidget;
        let id = self.focused?;
        let pod = self.focused_widget()?;
        let index = TextWidget::focused_inline_index(pod.widget.as_deref()?)?;
        let paragraph = self
            .get_pod(pod.parent?)?
            .widget
            .as_deref()?
            .as_any()
            .downcast_ref::<TextWidget>()?;
        let rect =
            crate::visibility::clipped_bounds(self, id, pod.world_rect, crate::Edges::all(0.))?;
        paragraph.inline_tip_for_index(id, index, rect)
    }

    fn hit_node<T>(
        &self,
        id: NodeId,
        point: KurboPoint,
        query: impl Fn(NodeId, &dyn Widget, Option<CursorStyle>) -> Option<T> + Copy,
    ) -> Option<T> {
        let pod = self.pod(id);
        if pod.layout_hidden || !pod.world_rect.contains(point) {
            return None;
        }
        let widget = pod.widget.as_deref()?;
        if widget.is_inert() {
            return None;
        }
        if let Some(cursor) = widget.pointer_overlay(pod.event_rect(), pod.event_point(point)) {
            return query(id, widget, Some(cursor));
        }
        let promoted = widget.pointer_priority_children();
        for &child in promoted.iter().rev() {
            if self
                .get_pod(child)
                .is_some_and(|pod| pod.parent == Some(id))
                && let Some(hit) = self.hit_node(child, point, query)
            {
                return Some(hit);
            }
        }
        // Reverse paint order (top-most child wins).
        for &(_, child) in self.hit_candidates(pod, point).iter().rev() {
            if !promoted.contains(&child)
                && let Some(hit) = self.hit_node(child, point, query)
            {
                return Some(hit);
            }
        }
        query(id, widget, None)
            .filter(|_| widget.pointer_hit_test(KurboPoint::ORIGIN + pod.world_to_local(point)))
    }

    pub(crate) fn is_inert(&self, mut id: NodeId) -> bool {
        loop {
            let Some(pod) = self.get_pod(id) else {
                return true;
            };
            if pod.layout_hidden || pod.widget.as_deref().is_some_and(Widget::is_inert) {
                return true;
            }
            let Some(parent) = self.relocated_popups.get(&id).copied().or(pod.parent) else {
                return false;
            };
            id = parent;
        }
    }

    pub(crate) fn close_overlay(&mut self, popup: NodeId, anchor: Option<NodeId>) {
        if let Some(anchor) = anchor
            && self.popup_controls.get(&anchor) == Some(&popup)
        {
            self.popup_controls.remove(&anchor);
            self.tooltips.popup_closed(anchor);
        }
        let previous = self.modal_openers.remove(&popup);
        if self
            .menu_search
            .as_ref()
            .is_some_and(|(menu, _)| *menu == popup)
        {
            self.menu_search = None;
        }
        let had_focus = self.focused.is_some_and(|id| self.contains_node(popup, id));
        let empty_modal = anchor.is_none() && self.focused.is_none();
        if had_focus || empty_modal {
            let restore = previous.into_iter().chain(anchor).find(|&candidate| {
                !self.is_inert(candidate)
                    && self
                        .get_pod(candidate)
                        .and_then(|pod| pod.widget.as_deref())
                        .is_some_and(Widget::focusable)
            });
            self.set_focus(restore);
            self.focus_restored_from_popup = restore;
        }
        if let Some(hovered) = self.hovered.filter(|&id| self.contains_node(popup, id)) {
            self.hovered = None;
            self.mark_dirty(hovered, DirtyFlags::PAINT);
        }
        if let Some(pressed) = self.pressed.filter(|&id| self.contains_node(popup, id)) {
            self.pressed = None;
            self.mark_dirty(pressed, DirtyFlags::PAINT);
        }
    }

    pub(crate) fn contains_node(&self, ancestor: NodeId, mut child: NodeId) -> bool {
        while child != ancestor {
            let Some(parent) = self.get_pod(child).and_then(|pod| pod.parent) else {
                return false;
            };
            child = parent;
        }
        true
    }

    pub(crate) fn active_modal(&self) -> Option<NodeId> {
        self.overlays.iter().rev().copied().find(|&id| {
            self.get_pod(id)
                .and_then(|pod| pod.widget.as_deref())
                .is_some_and(Widget::is_modal)
        })
    }

    pub(crate) fn in_active_modal(&self, id: NodeId) -> bool {
        self.active_modal()
            .is_none_or(|modal| self.contains_node(modal, id))
    }

    pub(crate) fn select_option_anchor(&self, id: NodeId) -> Option<NodeId> {
        let option = self
            .get_pod(id)?
            .widget
            .as_deref()?
            .as_any()
            .downcast_ref::<crate::widgets::ButtonWidget>()?;
        if !option.is_select_option() || !option.interactive() {
            return None;
        }
        let mut current = id;
        while let Some(parent) = self.get_pod(current)?.parent {
            let pod = self.get_pod(parent)?;
            if let Some(anchor) = pod.widget.as_deref().and_then(Widget::overlay_anchor) {
                return (self.popup_controls.get(&anchor) == Some(&parent)).then_some(anchor);
            }
            current = parent;
        }
        None
    }

    pub(crate) fn collect_focusable(&self, id: NodeId, out: &mut Vec<NodeId>) {
        let pod = self.pod(id);
        if pod.layout_hidden
            || pod.world_scale == 0.
            || pod.widget.as_deref().is_some_and(Widget::is_inert)
        {
            return;
        }
        if let Some(tree) = pod
            .widget
            .as_deref()
            .and_then(|widget| widget.as_any().downcast_ref::<crate::widgets::TreeWidget>())
        {
            out.extend(tree.tab_entry(self));
            return;
        }
        if let Some(toolbar) = self.toolbar_widget(id) {
            out.extend(self.roving_tab_entry(id, toolbar.last_focus));
            return;
        }
        if let Some(group) = self.toggle_group(id) {
            if !group.disabled {
                out.extend(self.roving_tab_entry(id, group.last_focus));
            }
            return;
        }
        if pod
            .widget
            .as_deref()
            .and_then(|widget| widget.as_any().downcast_ref::<crate::widgets::FlexWidget>())
            .is_some_and(crate::widgets::FlexWidget::is_choice_group)
            && let Some(current) = self.focused.filter(|&id| !self.is_inert(id))
            && let Some(child) = self.get_pod(current)
            && child.parent == Some(id)
            && child.widget.as_deref().is_some_and(Widget::focusable)
        {
            out.push(current);
            return;
        }
        if pod
            .widget
            .as_deref()
            .is_some_and(|widget| widget.focusable() && widget.tab_stop())
            || self.web_view_widget(id).is_some_and(|view| {
                !view.style.disabled && self.embedded_views.tab_stops.contains(&view.view)
            })
        {
            out.push(id);
        }
        for &(_, child) in &pod.children {
            self.collect_focusable(child, out);
        }
    }

    pub(crate) fn collect_window_key_targets(&self, id: NodeId, out: &mut Vec<NodeId>) {
        let pod = self.pod(id);
        if pod.layout_hidden || pod.widget.as_deref().is_some_and(Widget::is_inert) {
            return;
        }
        if pod.widget.as_deref().is_some_and(Widget::wants_window_keys) {
            out.push(id);
        }
        for &(_, child) in &pod.children {
            self.collect_window_key_targets(child, out);
        }
    }

    pub(crate) fn mark_press_observers(&mut self, parent: NodeId) {
        let children: Vec<NodeId> = self.pod(parent).children.iter().map(|&(_, c)| c).collect();
        for child in children {
            if self
                .pod(child)
                .widget
                .as_deref()
                .is_some_and(Widget::observes_parent_press)
            {
                self.mark_dirty(child, DirtyFlags::PAINT);
            }
        }
    }

    pub(crate) fn observe_pointer_down(
        &mut self,
        id: NodeId,
        ev: &plico_renderer::PointerEvent,
        now: Duration,
    ) {
        let pod = self.pod(id);
        let rect = pod.event_rect();
        let local = pod.event_point(KurboPoint::new(ev.position.x, ev.position.y));
        let ev = PointerEvent {
            position: plico_renderer::Point {
                x: local.x,
                y: local.y,
            },
            ..*ev
        };
        let multi_click_settings = self.multi_click_settings;
        let Some(mut widget) = self.pod_mut(id).widget.take() else {
            return;
        };
        let mut request_focus = None;
        let mut cx = EventCx {
            node_id: id,
            rect,
            focused: self.focused == Some(id),
            request_focus: &mut request_focus,
            multi_click_settings,
            now,
            wheel_route: None,
            smooth_wheel: false,
        };
        widget.observe_pointer_down(&mut cx, &ev);
        self.pod_mut(id).widget = Some(widget);
    }

    pub(crate) fn focused_widget(&self) -> Option<&WidgetPod> {
        self.focused
            .filter(|_| self.window_focused)
            .map(|id| self.pod(id))
    }

    pub(crate) fn set_focus_visible(&mut self, visible: bool) -> bool {
        if self.focus_visible == visible {
            return false;
        }
        self.focus_visible = visible;
        if let Some(id) = self.focused {
            self.mark_dirty(id, DirtyFlags::PAINT);
        }
        self.focused.is_some()
    }

    fn set_pointer_focus(&mut self, hit: Option<NodeId>, point: KurboPoint) {
        let Some(target) = hit else {
            self.set_focus(None);
            return;
        };
        let keeps_focus = std::iter::successors(hit, |&id| self.pod(id).parent).any(|id| {
            let pod = self.pod(id);
            pod.widget.as_deref().is_some_and(|widget| {
                widget.retains_focus_on_pointer(pod.event_rect(), pod.event_point(point))
            })
        });
        if keeps_focus {
            return;
        }
        if self
            .pod(target)
            .widget
            .as_deref()
            .is_some_and(Widget::focus_on_pointer)
        {
            self.set_focus(Some(target));
        } else if self
            .focused
            .is_some_and(|focused| !self.contains_node(focused, target))
        {
            self.set_focus(None);
        }
    }

    pub(crate) fn set_focus(&mut self, focus: Option<NodeId>) {
        if self.focused == focus {
            return;
        }
        if let Some(old) = self.focused {
            self.notify_focus(old, false);
        }
        self.focused = focus;
        self.focus_revision = self.focus_revision.wrapping_add(1);
        if let Some(id) = focus {
            self.remember_roving_focus(id);
            if let Some(row) = self.pod(id).widget.as_deref().and_then(|widget| {
                widget
                    .as_any()
                    .downcast_ref::<crate::widgets::TreeItemWidget>()
            }) {
                row.remember_focus(id);
            }
            self.notify_focus(id, self.window_focused);
        }
    }

    pub(crate) fn focus_with_reveal(&mut self, target: NodeId) {
        self.set_focus(Some(target));
        self.focus_reveal = Some(target);
    }

    fn reveal_focused_widget(&mut self) -> bool {
        let Some(target) = self
            .focus_reveal
            .take()
            .filter(|id| self.focused == Some(*id))
        else {
            return false;
        };
        self.reveal_widget(target, None)
    }

    fn reveal_widget(&mut self, target: NodeId, vertical: Option<[f32; 2]>) -> bool {
        use crate::widgets::ScrollWidget;

        let Some(pod) = self.get_pod(target) else {
            return false;
        };
        let mut bounds = pod.world_rect;
        if let Some([top, bottom]) = vertical {
            bounds.y1 = bounds.y0 + f64::from(bottom) * pod.world_scale;
            bounds.y0 += f64::from(top) * pod.world_scale;
        }
        let ring = pod.widget.as_deref().map_or(0., Widget::focus_ring_outset) * pod.world_scale;
        let mut node = target;
        let mut changed = false;
        // Apply the inner scroll offsets to the target box before revealing
        // it in outer viewports. Overlay roots are in window coordinates.
        loop {
            let pod = self.pod(node);
            if pod.widget.as_deref().is_some_and(Widget::is_overlay) {
                break;
            }
            let Some(parent) = pod.parent else { break };
            node = parent;
            let pod = self.pod(node);
            let scale = pod.world_scale;
            let viewport = Affine::scale(1. / scale).transform_rect_bbox(pod.world_rect);
            if !pod
                .widget
                .as_deref()
                .is_some_and(|widget| widget.as_any().is::<ScrollWidget>())
            {
                continue;
            }
            let mut widget = self.pod_mut(node).widget.take().unwrap();
            let scroll = widget.as_any_mut().downcast_mut::<ScrollWidget>().unwrap();
            let local_bounds = Affine::scale(1. / scale).transform_rect_bbox(bounds);
            let moved = scroll.reveal_focus(local_bounds, viewport, ring / scale)
                + scroll.apply_focus_snap(Some(target), self, node);
            self.pod_mut(node).widget = Some(widget);
            if moved != kurbo::Vec2::ZERO {
                bounds = bounds - moved * scale;
                self.mark_dirty(node, DirtyFlags::LAYOUT | DirtyFlags::PAINT);
                changed = true;
            }
        }
        changed
    }

    // The deepest subscribed ancestor identifies the entire chain. Moving
    // between two children in the same group does not invalidate that group.
    fn hover_group(&self, mut hit: Option<NodeId>) -> Option<NodeId> {
        if !self.hover_groups.is_empty() {
            while let Some(id) = hit {
                if self.hover_groups.contains(&id) {
                    return Some(id);
                }
                hit = self.pod(id).parent;
            }
        }
        None
    }

    /// Update hover state and notify only the two affected widgets.
    fn set_hovered(&mut self, hit: Option<NodeId>) -> EventResult {
        if self.hovered == hit {
            return EventResult::IGNORED;
        }
        let old = std::mem::replace(&mut self.hovered, hit);
        let mut rebuild = self.preview_owner(old) != self.preview_owner(hit)
            || self.hover_group(old) != self.hover_group(hit);
        for (id, hovered) in [(old, false), (hit, true)] {
            if let Some(id) = id {
                if let Some(widget) = self.pod_mut(id).widget.as_deref_mut() {
                    rebuild |= widget.hover_changed(hovered);
                }
                self.mark_dirty(id, DirtyFlags::PAINT);
            }
        }
        EventResult {
            request_rebuild: rebuild,
            request_paint: true,
            ..EventResult::IGNORED
        }
    }

    fn notify_focus(&mut self, id: NodeId, focused: bool) {
        let (dirty, rebuild) = self
            .pod_mut(id)
            .widget
            .as_deref_mut()
            .map_or((DirtyFlags::empty(), false), |widget| {
                (widget.focus_changed(focused), widget.rebuild_on_focus())
            });
        let stopped = !focused
            && self
                .shortcut_capture
                .as_ref()
                .is_some_and(|c| c.owner == id);
        if stopped {
            self.shortcut_capture = None;
        }
        if stopped || rebuild || self.preview_owner(Some(id)).is_some() {
            self.focus_rebuild_revision = self.focus_rebuild_revision.wrapping_add(1);
        }
        self.mark_dirty(id, dirty | DirtyFlags::PAINT);
    }

    pub(crate) fn dispatch_to(&mut self, id: NodeId, event: &UiEvent) -> EventResult {
        self.dispatch_with_wheel_route(id, event, None)
    }

    fn dispatch_with_wheel_route(
        &mut self,
        id: NodeId,
        event: &UiEvent,
        mut route: Option<&mut crate::widget::WheelRoute>,
    ) -> EventResult {
        if self.is_inert(id) {
            return EventResult::IGNORED;
        }
        let pod = self.pod(id);
        let rect = pod.event_rect();
        let scale = pod.world_scale;
        if scale == 0. {
            return EventResult::IGNORED;
        }
        let normalized = if scale != 1. {
            let point = |p: plico_renderer::Point| {
                let local = pod.event_point(KurboPoint::new(p.x, p.y));
                plico_renderer::Point {
                    x: local.x,
                    y: local.y,
                }
            };
            match *event {
                UiEvent::Pointer(mut ev) => {
                    ev.position = point(ev.position);
                    Some(UiEvent::Pointer(ev))
                }
                UiEvent::Gesture(mut gesture) => {
                    gesture.map_position(point);
                    if let plico_renderer::GestureEvent::Pan {
                        delta_x, delta_y, ..
                    } = &mut gesture
                    {
                        *delta_x /= scale;
                        *delta_y /= scale;
                    }
                    Some(UiEvent::Gesture(gesture))
                }
                UiEvent::Wheel(mut ev) => {
                    ev.position = point(ev.position);
                    ev.delta_x /= scale;
                    ev.delta_y /= scale;
                    Some(UiEvent::Wheel(ev))
                }
                _ => None,
            }
        } else {
            None
        };
        let event = normalized.as_ref().unwrap_or(event);
        let focused = self.window_focused && self.focused == Some(id);
        let mut request_focus = None;
        let mut widget = match self.pod_mut(id).widget.take() {
            Some(w) => w,
            None => return EventResult::IGNORED,
        };
        let mut result = {
            let mut cx = EventCx {
                node_id: id,
                rect,
                focused,
                request_focus: &mut request_focus,
                multi_click_settings: self.multi_click_settings,
                now: self.event_time,
                wheel_route: route.as_deref_mut(),
                smooth_wheel: self.animate_scroll && !self.display_preferences.reduce_motion,
            };
            widget.on_event(&mut cx, event)
        };
        if let Some(route) = route {
            route.remaining = route.remaining.map(|delta| delta * scale);
        }
        if result.request_rebuild
            && crate::widgets::TextWidget::is_inline_event_target(widget.as_ref())
        {
            self.pending_inline_event = Some(id);
        }
        if let Some(scroll) = widget
            .as_any_mut()
            .downcast_mut::<crate::widgets::ScrollWidget>()
        {
            if scroll.scroll_motion_scheduled() {
                self.wheel_motions.insert(id);
            } else {
                self.wheel_motions.remove(&id);
            }
            if result.request_layout {
                scroll.move_content(self, id);
                self.placement_roots.insert(id);
                result.request_layout = false;
            }
        }
        let pod = self.pod_mut(id);
        pod.widget = Some(widget);
        let mut dirty = DirtyFlags::empty();
        if result.request_paint {
            dirty.insert(DirtyFlags::PAINT);
        }
        if result.request_layout {
            dirty.insert(DirtyFlags::LAYOUT);
        }
        if !dirty.is_empty() {
            self.mark_dirty(id, dirty);
        }
        if let Some(target) = request_focus {
            self.set_focus(Some(target));
        }
        result
    }
}

/// Frame statistics reported by [`Tree::declare`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TreeFrameStats {
    pub visited: usize,
    pub created: usize,
    pub removed: usize,
    pub duplicate_keys: usize,
}

/// Top-level retained UI tree driven by immediate declarations.
pub struct Tree {
    pub(crate) inner: TreeInner,
    pub(crate) theme: Theme,
    requested_theme: Theme,
    spatial_focus: bool,
    text_generation: Option<usize>,
    pub(crate) time: FrameTime,
    pub(crate) needs_rebuild: bool,
    pub(crate) needs_paint: bool,
}

impl Default for Tree {
    fn default() -> Self {
        Self::new()
    }
}

impl Tree {
    pub fn new() -> Self {
        Self {
            inner: TreeInner::new(),
            theme: Theme::light(),
            requested_theme: Theme::light(),
            spatial_focus: false,
            text_generation: None,
            time: FrameTime {
                now: Duration::ZERO,
                delta: Duration::ZERO,
            },
            needs_rebuild: true,
            needs_paint: true,
        }
    }

    pub fn set_theme(&mut self, theme: Theme) {
        self.requested_theme = theme;
        let effective = theme.follow_preferences(self.inner.display_preferences);
        if self.theme != effective {
            let metrics_changed = self.theme.metrics != effective.metrics;
            let delay_changed =
                self.theme.metrics.tooltip_delay_ms != effective.metrics.tooltip_delay_ms;
            self.theme = effective;
            if delay_changed {
                self.inner
                    .tooltips
                    .set_delay(effective.metrics.tooltip_delay_ms);
                self.advance_tooltip_clock();
            }
            if metrics_changed {
                self.invalidate_layout();
            } else {
                self.invalidate_paint();
            }
        }
    }

    /// Apply accessibility preferences supplied by the host.
    pub fn set_display_preferences(&mut self, preferences: DisplayPreferences) -> bool {
        let previous = self.inner.display_preferences;
        if previous == preferences {
            return false;
        }
        self.inner.display_preferences = preferences;
        if preferences.reduce_motion && !previous.reduce_motion {
            self.inner.sample_wheel_motions(self.time.now);
        }
        self.set_theme(self.requested_theme);
        if previous.reduce_transparency != preferences.reduce_transparency
            || previous.reduce_motion != preferences.reduce_motion
        {
            self.invalidate_paint();
        }
        self.needs_rebuild = true;
        true
    }

    pub(crate) fn set_safe_area(&mut self, insets: Edges<f32>) -> bool {
        let [top, right, bottom, left] = insets
            .values()
            .map(|inset| if inset.is_finite() { inset.max(0.) } else { 0. });
        let insets = Edges::new(top, right, bottom, left);
        if self.inner.safe_area == insets {
            return false;
        }
        self.inner.safe_area = insets;
        self.inner.mark_dirty(self.inner.root, DirtyFlags::ALL);
        self.needs_rebuild = true;
        true
    }

    pub(crate) fn set_device_scale(&mut self, scale: f64) {
        if scale.is_finite() && scale > 0. && self.inner.device_scale != scale {
            self.inner.device_scale = scale;
            self.invalidate_paint();
        }
    }

    fn invalidate_paint(&mut self) {
        self.needs_paint = true;
        for pod in self.inner.pods.iter_mut().flatten() {
            pod.dirty.insert(DirtyFlags::PAINT);
            pod.cached_scene = None;
        }
    }

    /// Report each painted, still-mounted invalid SVG source and color once.
    pub fn svg_diagnostics(&self) -> impl Iterator<Item = Arc<str>> + '_ {
        let mut seen = HashSet::new();
        self.inner.pods.iter().flatten().filter_map(move |pod| {
            let widget = pod
                .widget
                .as_deref()?
                .as_any()
                .downcast_ref::<crate::widgets::SvgWidget>()?;
            let (color, error) = widget.parse_error(&self.theme)?;
            seen.insert((widget.markup(), color)).then_some(error)
        })
    }

    /// Report invalid declarations on mounted shader surfaces.
    pub fn shader_diagnostics(&self) -> impl Iterator<Item = &str> {
        self.inner.pods.iter().flatten().filter_map(|pod| {
            pod.widget
                .as_deref()?
                .as_any()
                .downcast_ref::<crate::widgets::ShaderWidget>()?
                .diagnostic()
        })
    }

    pub fn last_created_nodes(&self) -> usize {
        self.inner.created
    }

    pub fn last_layout_runs(&self) -> usize {
        self.inner.layout_runs
    }

    /// World geometry visited during the last layout and presentation sample.
    pub fn last_placement_visits(&self) -> usize {
        self.inner.placement_visits
    }

    /// Cumulative count of overlay roots whose layout callback ran.
    pub fn overlay_layout_runs(&self) -> usize {
        self.inner.overlay_layout_runs
    }

    pub fn last_paint_runs(&self) -> usize {
        self.inner.paint_runs
    }

    pub fn theme(&self) -> &Theme {
        &self.theme
    }

    pub fn set_time(&mut self, time: FrameTime) {
        self.inner.event_time = time.now;
        self.time = time;
        if self
            .inner
            .tooltips
            .deadline()
            .is_some_and(|deadline| time.now >= deadline)
        {
            self.advance_tooltip_clock();
        }
    }

    fn advance_tooltip_clock(&mut self) {
        let previous = self.inner.tooltips.shown_custom();
        self.needs_paint |= self.inner.tooltips.advance(self.time.now);
        self.needs_rebuild |= previous != self.inner.tooltips.shown_custom();
    }

    pub fn set_viewport(&mut self, viewport: Size) {
        self.inner.viewport = viewport;
    }

    pub fn animation_requested(&self) -> bool {
        self.inner.animation_requested
    }

    /// Whether a mounted semantic target or one of its descendants still has animation work.
    /// Removed targets, timers, and independent redraws do not keep the target pending.
    pub fn target_motion_pending(&self, semantic_id: u64) -> bool {
        let Some(target) = NodeId::from_raw(semantic_id) else {
            return false;
        };
        let contains = |mut id| {
            while let Some(pod) = self.inner.get_pod(id) {
                if id == target {
                    return true;
                }
                let Some(parent) = pod.parent else { break };
                id = parent;
            }
            false
        };
        self.inner.animation_owners.iter().copied().any(contains)
            || self
                .inner
                .presentation_motions
                .keys()
                .chain(self.inner.layout_active.iter())
                .chain(self.inner.matches.faces.keys())
                .chain(self.inner.live.active.iter())
                .chain(self.inner.style_motions.keys())
                .copied()
                .any(contains)
            || self
                .inner
                .wheel_motions
                .iter()
                .copied()
                .any(|id| contains(id) && self.inner.is_wheel_moving(id))
            || self.inner.paint_deadlines.iter().any(|(&id, schedule)| {
                schedule.next_frame
                    && contains(id)
                    && crate::visibility::is_paint_visible(&self.inner, id)
            })
    }

    pub fn rebuild_at(&self) -> Option<std::time::Duration> {
        self.inner.rebuild_at
    }

    pub fn time(&self) -> FrameTime {
        self.time
    }

    pub fn focused(&self) -> Option<NodeId> {
        self.inner.focused
    }

    pub fn hovered(&self) -> Option<NodeId> {
        self.inner.hovered
    }

    /// Last presented window-space rectangle. Returns `None` before layout or once
    /// the widget has been removed. Handles from other trees also return `None`.
    pub fn rect_of(&self, id: NodeId) -> Option<Rect> {
        self.inner.rect_of(id)
    }

    /// Portion of a mounted node inside the viewport and its clipping ancestors.
    /// Returns `None` before layout, for removed nodes, and for fully clipped nodes.
    pub fn visible_rect_of(&self, id: NodeId) -> Option<Rect> {
        crate::visibility::clipped_bounds(&self.inner, id, self.rect_of(id)?, crate::Edges::all(0.))
    }

    /// Execute one immediate declaration pass against the retained tree.
    pub fn declare(&mut self, build: impl FnOnce(&mut Ui<'_>)) -> TreeFrameStats {
        #[cfg(feature = "profiling")]
        let span = tracing::trace_span!(target: "plico::perf", "frame.declare");
        #[cfg(feature = "profiling")]
        let _guard = span.enter();

        self.inner.visited = 0;
        self.inner.created = 0;
        self.inner.removed = 0;
        self.inner.duplicate_keys = 0;
        self.inner.first_duplicate = None;
        self.inner.animation_requested = false;
        self.inner.animation_owners.clear();
        self.inner.declaration_requested = false;
        self.inner.layout_observers.clear();
        self.inner.focus_restored_from_popup = None;
        self.inner.rebuild_at = None;
        self.inner.local_states.begin_declaration();
        let root = self.inner.root;
        let mut ui = Ui::new(&mut self.inner, &self.theme, self.time, root);
        build(&mut ui);
        ui.finish_parent();
        self.inner.layout_observers_pending = !self.inner.layout_observers.is_empty();
        self.inner.resolve_captions();
        self.inner.tooltips.finish_preview_declaration();
        self.inner.pending_shortcut = None;
        self.inner.pending_inline_event = None;
        self.inner.refresh_text_selection();
        let storage_changed = self
            .inner
            .storage
            .as_ref()
            .is_some_and(|storage| storage.take_changed());
        if storage_changed || self.inner.duplicate_keys != 0 {
            self.inner.memo_generation = self.inner.memo_generation.wrapping_add(1);
        }
        self.needs_rebuild = self.inner.declaration_requested || storage_changed;
        self.needs_paint = true;
        TreeFrameStats {
            visited: self.inner.visited,
            created: self.inner.created,
            removed: self.inner.removed,
            duplicate_keys: self.inner.duplicate_keys,
        }
    }

    /// Run layout for the entire tree within `viewport` (logical DIPs).
    pub fn layout(&mut self, text: &mut TextContext, viewport: Size) {
        #[cfg(feature = "profiling")]
        let span = tracing::trace_span!(target: "plico::perf", "frame.layout");
        #[cfg(feature = "profiling")]
        let _guard = span.enter();

        self.inner.sample_layout_motions(viewport);
        self.inner.sample_live(self.time.now);
        self.inner.sample_presentations(self.time.now);
        self.needs_paint |= self.inner.sample_styles(self.time.now, &self.theme);
        let fractional_layout = viewport.width.fract() != 0. || viewport.height.fract() != 0.;
        self.sync_text_geometry(text);
        if fractional_layout != self.inner.fractional_layout {
            self.inner.fractional_layout = fractional_layout;
            self.invalidate_layout();
        }
        self.inner.layout_runs = 0;
        self.inner.placement_visits = 0;
        self.inner.layout_needs_rebuild = false;
        let moved = !self.inner.placement_roots.is_empty();
        self.layout_geometry(text, viewport);
        let wheel_moved = self.inner.sample_wheel_motions(self.time.now);
        if wheel_moved {
            self.needs_paint = true;
            self.layout_geometry(text, viewport);
        }
        if self.inner.focused.is_some_and(|id| {
            self.inner.pod(id).world_scale == 0. || !self.inner.in_active_modal(id)
        }) {
            self.inner.set_focus(None);
        }
        let changed = self.inner.reveal_focused_widget();
        let revealed = self
            .inner
            .scroll_reveal
            .take()
            .is_some_and(|(target, vertical)| self.inner.reveal_widget(target, vertical));
        if changed || revealed {
            self.layout_geometry(text, viewport);
        }
        self.inner.validate_modal_text_selection();
        if std::mem::take(&mut self.inner.layout_observers_pending)
            || moved
            || wheel_moved
            || changed
            || revealed
            || self.inner.layout_runs != 0
        {
            let mut observed = false;
            for observe in &self.inner.layout_observers {
                observed |= observe(&self.inner);
            }
            self.inner.layout_needs_rebuild |= observed;
        }
        if moved || wheel_moved || self.inner.layout_runs != 0 {
            let previous_tip = self.inner.tooltips.shown_custom();
            self.inner.refresh_tooltips();
            self.inner.layout_needs_rebuild |= previous_tip != self.inner.tooltips.shown_custom();
            self.inner.layout_needs_rebuild |= self.inner.refresh_native_drop();
        }
    }

    pub(crate) fn sync_text_geometry(&mut self, text: &TextContext) {
        let generation = text.cache_generation();
        if self
            .text_generation
            .replace(generation)
            .is_some_and(|previous| previous != generation)
        {
            self.invalidate_layout();
        }
    }

    fn invalidate_layout(&mut self) {
        self.needs_paint = true;
        self.inner.measurements.clear();
        for pod in self.inner.pods.iter_mut().flatten() {
            pod.dirty |= DirtyFlags::LAYOUT | DirtyFlags::PAINT;
            pod.taffy.invalidate();
        }
    }

    pub(crate) fn geometry_dirty(&self) -> bool {
        self.inner.focus_reveal.is_some()
            || self.inner.scroll_reveal.is_some()
            || !self.inner.placement_roots.is_empty()
            || self
                .inner
                .pod(self.inner.root)
                .dirty
                .contains(DirtyFlags::LAYOUT)
    }

    fn layout_geometry(&mut self, text: &mut TextContext, viewport: Size) {
        let before = self.inner.layout_runs;
        let root = self.inner.root;
        let constraints = BoxConstraints::tight(viewport);
        self.inner
            .layout_node_direct(root, constraints, text, &self.theme);
        if self.inner.layout_runs == before {
            if self.inner.placement_roots.is_empty() {
                return;
            }
            // An anchored overlay may need layout after its anchor moves.
            if self.inner.overlays.is_empty() && self.inner.relocated_popups.is_empty() {
                self.inner.refresh_moved_subtrees();
                return;
            }
        }
        self.inner.placement_roots.clear();

        // The layout callbacks may skip cached subtrees. Collect portal roots
        // while refreshing world geometry so cached siblings stay in paint order.
        self.inner.overlays.clear();
        self.inner
            .compute_world_rects(root, TranslateScale::scale(1.), true);
        let relocated = self
            .inner
            .relocated_popups
            .iter()
            .filter_map(|(&id, &anchor)| {
                (!self.inner.is_inert(anchor)
                    && self
                        .inner
                        .pod(id)
                        .widget
                        .as_deref()
                        .is_some_and(Widget::overlay_present))
                .then_some(id)
            });
        let mut relocated: Vec<_> = relocated.collect();
        relocated.sort_unstable_by_key(|id| id.raw());
        self.inner.overlays.extend(relocated);
        let mut index = 0;
        while let Some(overlay_id) = self.inner.overlays.get(index).copied() {
            let widget = self.inner.pod(overlay_id).widget.as_deref();
            let origin = widget.map_or(Point::ZERO, Widget::overlay_origin);
            let target = widget.and_then(Widget::overlay_layout_target);
            // Ancestors may have assigned a local origin while they were laying out.
            self.inner.set_child_origin(overlay_id, origin);
            if let Some(target) = target {
                let bounds = self.inner.rect_of(target);
                if self.inner.overlay_target_rects.insert(overlay_id, bounds) != Some(bounds) {
                    self.inner
                        .pod_mut(overlay_id)
                        .dirty
                        .insert(DirtyFlags::LAYOUT);
                }
            }
            let before = self.inner.layout_runs;
            self.inner
                .layout_node_direct(overlay_id, constraints, text, &self.theme);
            if self.inner.layout_runs != before {
                self.inner.overlay_layout_runs += 1;
            }
            // Discover nested portals after the already queued sibling portals.
            self.inner
                .compute_world_rects(overlay_id, TranslateScale::scale(1.), true);
            index += 1;
        }
    }

    pub(crate) fn refresh_visibility(&mut self) -> bool {
        let mut visibility = std::mem::take(&mut self.inner.visibility);
        let changed = visibility.refresh(&mut self.inner);
        self.inner.visibility = visibility;
        changed
    }

    pub(crate) fn paint_deadline(&self) -> Option<Duration> {
        self.inner
            .paint_deadlines
            .iter()
            .filter_map(|(&id, schedule)| {
                crate::visibility::is_paint_visible(&self.inner, id).then_some(schedule.at)
            })
            .min()
    }

    pub(crate) fn paint_frame_requested(&self) -> bool {
        self.inner.paint_deadlines.iter().any(|(&id, schedule)| {
            schedule.next_frame && crate::visibility::is_paint_visible(&self.inner, id)
        })
    }

    pub fn node_paint_pending(&self, id: NodeId) -> bool {
        self.inner
            .paint_deadlines
            .get(&id)
            .is_some_and(|schedule| schedule.next_frame)
    }

    fn invalidate_due_paint(&mut self) {
        if self.inner.paint_deadlines.is_empty() {
            return;
        }
        let mut due = std::mem::take(&mut self.inner.due_paint);
        // Retain a clipped widget's pending deadline so layout can make it
        // eligible again when scrolling brings it back into view.
        due.extend(
            self.inner
                .paint_deadlines
                .iter()
                .filter_map(|(&id, schedule)| {
                    (schedule.at <= self.time.now
                        && crate::visibility::is_paint_visible(&self.inner, id))
                    .then_some(id)
                }),
        );
        for id in due.drain(..) {
            self.inner.paint_deadlines.remove(&id);
            // A timer repaints the widget itself. Keep its previous snapshot
            // available only if the subtree was clean. Any concurrent child
            // invalidation (including a second timer) drops it via mark_dirty.
            let pod = self.inner.pod_mut(id);
            let previous = if pod.dirty.intersects(DirtyFlags::LAYOUT | DirtyFlags::PAINT) {
                None
            } else {
                pod.cached_scene.take()
            };
            self.inner.mark_dirty(id, DirtyFlags::PAINT);
            self.inner.pod_mut(id).cached_scene = previous;
        }
        self.inner.due_paint = due;
    }

    /// Paint the logical tree into a scene expressed in physical pixels.
    pub fn paint(&mut self, scene: &mut Scene, text: &mut TextContext, viewport: Size) {
        self.paint_scene(scene, text, viewport, true);
    }

    pub(crate) fn paint_scene(
        &mut self,
        scene: &mut Scene,
        text: &mut TextContext,
        viewport: Size,
        paint_surface: bool,
    ) {
        self.inner.prepare_matches(&self.theme);
        self.inner.paint_runs = 0;
        self.invalidate_due_paint();
        self.inner.sync_embedded_views(viewport);
        scene.reset();
        // Only apply device scale at scene roots. Cached descendant fragments,
        // semantic bounds and input handling retain their logical coordinates.
        let transform = Affine::scale(self.inner.device_scale);
        if paint_surface {
            let bg = resolve_color(&self.theme, crate::Color::Surface);
            let bounds = Rect::new(
                0.,
                0.,
                f64::from(viewport.width),
                f64::from(viewport.height),
            );
            scene.fill(Fill::NonZero, transform, bg, None, &bounds);
        }
        let root = self.inner.root;
        self.inner
            .paint_node_direct(root, transform, scene, text, &self.theme);
        self.inner
            .paint_matches(transform, scene, text, &self.theme);
        for (id, image) in &self.inner.image_flights {
            if crate::visibility::is_paint_visible(&self.inner, *id) {
                scene.append_cached_scene(image.clone(), transform);
            }
        }
        let overlays = self.inner.overlays.clone();
        for overlay_id in overlays {
            self.inner
                .paint_node_direct(overlay_id, transform, scene, text, &self.theme);
        }
        if let Some(anchor) = self.inner.tooltips.shown().and_then(|id| {
            self.inner
                .tooltips
                .inline_rect(id)
                .or_else(|| self.inner.rect_of(id))
        }) {
            self.inner
                .tooltips
                .paint(anchor, viewport, scene, text, &self.theme, transform);
        }
        self.needs_paint = false;
    }

    /// Build an immutable AccessKit-compatible [`SemanticSnapshot`] of the retained tree.
    pub fn build_semantic_snapshot(&mut self) -> Arc<SemanticSnapshot> {
        self.inner.semantics_revision += 1;
        let mut nodes = Vec::new();
        let mut root_children = Vec::new();
        let mut modal_root = None;
        for &overlay_id in self.inner.overlays.iter().rev() {
            if self
                .inner
                .pod(overlay_id)
                .widget
                .as_deref()
                .is_some_and(Widget::is_modal)
            {
                modal_root = Some(overlay_id.raw());
                break;
            }
        }
        self.project_semantics(self.inner.root, false, &mut nodes, &mut root_children);
        for &overlay in &self.inner.overlays {
            if self.inner.relocated_popups.contains_key(&overlay) {
                self.project_semantics(overlay, false, &mut nodes, &mut root_children);
            }
        }
        self.inner.project_accessible_relations(&mut nodes);
        let input_text = nodes
            .iter()
            .filter(|node| node.role == SemanticRole::TextInput)
            .filter_map(|node| {
                let id = NodeId::from_raw(node.id)?;
                let pod = self.inner.get_pod(id)?;
                let mut text = pod.widget.as_deref()?.semantic_text(&crate::AccessCx {
                    theme: &self.theme,
                    rect: pod.world_rect,
                    focused: self.inner.focused == Some(id),
                })?;
                text.scale *= pod.world_scale as f32;
                Some((node.id, text))
            })
            .collect();
        Arc::new(SemanticSnapshot {
            revision: self.inner.semantics_revision,
            nodes,
            root_children,
            focus: self.inner.focused.map(NodeId::raw),
            modal_root,
            hosted_text: None,
            input_text,
        })
    }

    fn project_semantics(
        &self,
        id: NodeId,
        inherited_disabled: bool,
        nodes: &mut Vec<SemanticNode>,
        parent_children: &mut Vec<u64>,
    ) {
        let pod = self.inner.pod(id);
        if pod.layout_hidden
            || pod.world_scale == 0.
            || pod.widget.as_deref().is_some_and(Widget::is_inert)
        {
            return;
        }
        // Unlabelled layout wrappers contribute only their descendants.
        // An attached tooltip can still give a generic anchor meaning.
        if pod.anonymous_layout() && !self.inner.tooltips.has_description(id) {
            self.project_semantic_children(pod, inherited_disabled, nodes, parent_children);
            return;
        }
        let sem_id = id.raw();
        let mut node = SemanticNode {
            id: sem_id,
            role: SemanticRole::Generic,
            label: None,
            value: None,
            numeric_value: None,
            min_numeric_value: None,
            max_numeric_value: None,
            numeric_value_step: None,
            bounds: [
                pod.world_rect.x0 as f32,
                pod.world_rect.y0 as f32,
                pod.world_rect.x1 as f32,
                pod.world_rect.y1 as f32,
            ],
            children: Vec::new(),
            controls: Vec::new(),
            described_by: Vec::new(),
            relations: None,
            active_descendant: None,
            disabled: false,
            states: SemanticStates::default(),
        };
        if let Some(widget) = pod.widget.as_deref() {
            let cx = crate::widget::AccessCx {
                theme: &self.theme,
                rect: pod.world_rect,
                focused: self.inner.focused == Some(id),
            };
            widget.accessibility(&cx, &mut node);
        }
        node.disabled |= inherited_disabled;
        let disabled = node.disabled;
        if self.inner.native_menus.open.contains(&id) {
            node.states.expanded = Some(true);
        }
        node.controls
            .extend(self.inner.popup_controls.get(&id).map(|popup| popup.raw()));
        let tip = self.inner.tooltips.describe(id, &mut node);
        let has_meaning = node.role != SemanticRole::Generic
            || node.label.is_some()
            || node.value.is_some()
            || tip.is_some();
        if has_meaning {
            let slot_idx = nodes.len();
            nodes.push(node);
            parent_children.push(sem_id);
            let mut child_ids = Vec::new();
            self.project_semantic_children(pod, disabled, nodes, &mut child_ids);
            if let Some(tip) = tip {
                child_ids.push(tip.id);
                nodes.push(tip);
            }
            nodes[slot_idx].children = child_ids;
        } else {
            self.project_semantic_children(pod, disabled, nodes, parent_children);
        }
    }

    fn project_semantic_children(
        &self,
        pod: &WidgetPod,
        disabled: bool,
        nodes: &mut Vec<SemanticNode>,
        children: &mut Vec<u64>,
    ) {
        for &(_, child) in &pod.children {
            if !self.inner.relocated_popups.contains_key(&child) {
                self.project_semantics(child, disabled, nodes, children);
            }
        }
    }

    fn update_pointer_position(&mut self, event: &UiEvent) -> bool {
        let UiEvent::Pointer(event) = event else {
            return false;
        };
        let position = (!matches!(event.phase, PointerPhase::Leave | PointerPhase::Cancel))
            .then_some(KurboPoint::new(event.position.x, event.position.y));
        if self.inner.pointer_position == position {
            return false;
        }
        self.inner.pointer_position = position;
        if self.inner.pointer_paint.is_empty() {
            return false;
        }
        let nodes = std::mem::take(&mut self.inner.pointer_paint);
        for &node in &nodes {
            self.inner.mark_dirty(node, DirtyFlags::PAINT);
        }
        self.inner.pointer_paint = nodes;
        self.needs_paint = true;
        true
    }

    /// Route a platform [`UiEvent`] through hit-testing, focus, and retained widgets.
    pub fn handle_event(&mut self, event: &UiEvent) -> EventResult {
        let revision = self.inner.focus_rebuild_revision;
        let mut result = self.dispatch_event(event);
        result.request_rebuild |= revision != self.inner.focus_rebuild_revision;
        result
    }

    fn dispatch_event(&mut self, event: &UiEvent) -> EventResult {
        self.inner.release_native_drag_press(event);
        if let UiEvent::Pointer(pointer) = event {
            let owner = self.inner.pressed_pointer;
            let pressed = self.inner.pressed.is_some();
            let different_pointer = if pressed {
                pointer.properties.id != owner.id
            } else {
                self.inner
                    .secondary_pressed
                    .is_some_and(|press| press.pointer != pointer.properties.id)
            };
            // The primary press belongs to its original pointer. Touch contacts
            // from the same interaction still flow through gesture capture.
            let companion_touch = pressed
                && owner.pointer_type == PointerType::Touch
                && pointer.properties.pointer_type == PointerType::Touch
                && (self.inner.gestures.captured || !pointer.properties.primary);
            if different_pointer && !companion_touch {
                return EventResult::IGNORED;
            }
        }
        if matches!(event, UiEvent::Focus(false))
            || matches!(event, UiEvent::Pointer(ev) if ev.phase == PointerPhase::Cancel
                && self.inner.secondary_pressed.is_some_and(|press| press.pointer == ev.properties.id))
        {
            self.inner.secondary_pressed = None;
        }
        if matches!(event, UiEvent::Focus(false)) {
            self.cancel_caption_press();
        }
        if let UiEvent::Key(key) = event
            && let Some(reply) = self.inner.capture_shortcut(key)
        {
            self.needs_rebuild = true;
            return reply;
        }
        // The active IME client gets Escape before transient overlays.
        if matches!(event, UiEvent::Key(key) if key.phase == KeyPhase::Down && key.key == "Escape")
            && let Some(target) = self.inner.focused
            && self
                .inner
                .focused_widget()
                .and_then(|pod| pod.widget.as_deref())
                .is_some_and(Widget::ime_composing)
        {
            let result = self.inner.dispatch_to(target, event);
            if result.handled {
                self.needs_paint |= result.request_paint;
                self.needs_rebuild |= result.request_rebuild;
                return result;
            }
        }
        let pointer_redraw = self.update_pointer_position(event);
        if let Some(mut result) = self.open_context_menu(event) {
            result.request_paint |= pointer_redraw;
            return result;
        }
        let closed = self.light_dismiss_popups(event);
        if self.inner.tooltips.is_empty() {
            let mut result = self.handle_widget_event(event);
            result.request_paint |= pointer_redraw;
            result.request_rebuild |= closed;
            return result;
        }
        let previous_tip = self.inner.tooltips.shown_custom();
        let target = match event {
            UiEvent::Pointer(ev) if ev.phase == PointerPhase::Down => self
                .inner
                .tooltip_at(KurboPoint::new(ev.position.x, ev.position.y))
                .map(|(id, _)| id)
                .filter(|&id| {
                    self.inner.containing_menu(id).is_none()
                        || self
                            .inner
                            .pod(id)
                            .widget
                            .as_deref()
                            .is_some_and(Widget::interactive)
                }),
            _ => None,
        };
        if self
            .inner
            .tooltips
            .input(event, target, self.inner.event_time)
        {
            self.needs_paint = true;
            return EventResult {
                request_paint: true,
                request_rebuild: previous_tip != self.inner.tooltips.shown_custom(),
                ..EventResult::HANDLED
            };
        }
        let mut result = self.handle_widget_event(event);
        result.request_paint |= pointer_redraw;
        result.request_rebuild |= closed;
        result.request_paint |= self.inner.refresh_tooltips();
        result.request_rebuild |= previous_tip != self.inner.tooltips.shown_custom();
        self.needs_paint |= result.request_paint;
        result
    }

    fn light_dismiss_popups(&mut self, event: &UiEvent) -> bool {
        let UiEvent::Pointer(pointer) = event else {
            return false;
        };
        if self.inner.popup_controls.is_empty()
            || pointer.phase != PointerPhase::Down
            || pointer.button != Some(PointerButton::Primary)
        {
            return false;
        }
        let point = KurboPoint::new(pointer.position.x, pointer.position.y);
        let hit = self.inner.overlays.iter().rev().copied().find(|&pane| {
            if self.inner.is_inert(pane) {
                return false;
            }
            self.inner
                .rect_of(pane)
                .is_some_and(|rect| rect.contains(point))
        });
        let dismiss: Vec<_> = self
            .inner
            .popup_controls
            .iter()
            .filter_map(|(&anchor, &popup)| {
                let inside = hit.is_some_and(|pane| self.inner.contains_node(popup, pane))
                    || (self.inner.context_target(anchor).is_none()
                        && self
                            .inner
                            .rect_of(anchor)
                            .is_some_and(|rect| rect.contains(point)));
                (!inside).then_some(popup)
            })
            .collect();
        let dismissed = !dismiss.is_empty();
        for popup in dismiss {
            if let Some(widget) = self.inner.pod_mut(popup).widget.as_deref_mut() {
                widget.dismiss_overlay();
            }
        }
        self.needs_rebuild |= dismissed;
        dismissed
    }

    fn handle_find_shortcut(&mut self, key: &plico_renderer::KeyEvent) -> Option<EventResult> {
        use crate::widgets::TextInputWidget;
        let modifiers = key.modifiers - plico::Modifiers::SHIFT;
        let matches = if cfg!(target_os = "macos") {
            modifiers == plico::Modifiers::META
                && key.key_without_modifiers.eq_ignore_ascii_case("g")
        } else {
            modifiers.is_empty() && key.key == "F3"
        };
        if !matches || key.phase != KeyPhase::Down || key.repeat {
            return None;
        }
        let text_input = |id| {
            self.inner
                .pod(id)
                .widget
                .as_deref()?
                .as_any()
                .downcast_ref::<TextInputWidget>()
        };
        if self
            .inner
            .focused
            .and_then(text_input)
            .is_some_and(TextInputWidget::is_composing)
        {
            return None;
        }
        let modal = self.inner.overlays.iter().rev().copied().find(|&id| {
            self.inner
                .pod(id)
                .widget
                .as_deref()
                .is_some_and(Widget::is_modal)
        });
        let target = self
            .inner
            .focused
            .into_iter()
            .chain(self.inner.pods.iter().flatten().map(|pod| pod.id))
            .find(|&id| {
                text_input(id).is_some_and(TextInputWidget::handles_find_shortcut)
                    && modal.is_none_or(|modal| self.inner.contains_node(modal, id))
                    && !self.inner.is_inert(id)
            })?;
        self.needs_rebuild = true;
        Some(
            self.inner
                .pod_mut(target)
                .widget
                .as_deref_mut()?
                .as_any_mut()
                .downcast_mut::<TextInputWidget>()?
                .navigate_find(key.modifiers.shift()),
        )
    }

    fn handle_secondary_pointer(
        &mut self,
        event: &UiEvent,
        pointer: &PointerEvent,
        point: KurboPoint,
    ) -> EventResult {
        let id = pointer.properties.id;
        let hit = self.inner.pointer_target(point);
        match pointer.phase {
            PointerPhase::Down => {
                self.inner.secondary_pressed = None;
                let Some(owner) = hit else {
                    return EventResult::IGNORED;
                };
                if self
                    .inner
                    .pod(owner)
                    .widget
                    .as_deref()
                    .is_some_and(Widget::accepts_secondary_click)
                {
                    self.inner.secondary_pressed = Some(SecondaryPress {
                        owner,
                        pointer: id,
                        click: true,
                    });
                    return EventResult::HANDLED;
                }
                let result = self.dispatch_to_widget(owner, event);
                if result.handled {
                    self.inner.secondary_pressed = Some(SecondaryPress {
                        owner,
                        pointer: id,
                        click: false,
                    });
                }
                result
            }
            PointerPhase::Up => match self.inner.secondary_pressed.take() {
                Some(press) if press.click => {
                    if hit == Some(press.owner)
                        && self
                            .apply_widget_action(press.owner, |widget| widget.activate_secondary())
                    {
                        EventResult::REBUILD
                    } else {
                        EventResult::HANDLED
                    }
                }
                Some(press) => self.dispatch_to_widget(press.owner, event),
                None => hit.map_or(EventResult::IGNORED, |owner| {
                    self.dispatch_to_widget(owner, event)
                }),
            },
            _ => hit.map_or(EventResult::IGNORED, |owner| {
                self.dispatch_to_widget(owner, event)
            }),
        }
    }

    fn record_event_requests(&mut self, result: &EventResult) {
        self.needs_rebuild |= result.request_rebuild;
        self.needs_paint |= result.request_paint;
    }

    fn dispatch_to_widget(&mut self, target: NodeId, event: &UiEvent) -> EventResult {
        let result = self.inner.dispatch_to(target, event);
        self.record_event_requests(&result);
        result
    }

    pub(crate) fn blocks_predictive_back(&self) -> bool {
        if self.top_interactive_overlay().is_some() {
            return true;
        }
        let escape = plico::KeyEvent::logical(KeyPhase::Down, "Escape", plico::Modifiers::empty());
        std::iter::successors(self.inner.focused, |&id| self.inner.pod(id).parent).any(|id| {
            self.inner
                .scoped_shortcuts
                .get(&id)
                .is_some_and(|keys| keys.iter().any(|key| key.matches(&escape)))
        })
    }

    fn activate_scoped_shortcut(&mut self, key: &plico::KeyEvent) -> bool {
        if self.inner.scoped_shortcuts.is_empty() || !self.inner.window_focused {
            return false;
        }
        let Some(focused) = self.inner.focused.filter(|&id| !self.inner.is_inert(id)) else {
            return false;
        };
        let modal = self.inner.overlays.iter().rev().copied().find(|&id| {
            self.inner
                .pod(id)
                .widget
                .as_deref()
                .is_some_and(Widget::is_modal)
        });
        if modal.is_some_and(|id| !self.inner.contains_node(id, focused)) {
            return false;
        }
        let scoped = std::iter::successors(Some(focused), |&id| {
            if Some(id) == modal {
                None
            } else {
                self.inner.pod(id).parent
            }
        })
        .find_map(|id| {
            self.inner
                .scoped_shortcuts
                .get(&id)?
                .iter()
                .copied()
                .find(|binding| binding.matches(key))
                .map(|binding| (id, binding))
        });
        if let Some(hit) = scoped {
            self.inner.pending_shortcut = Some(hit);
            self.needs_rebuild = true;
            true
        } else {
            false
        }
    }

    fn handle_widget_event(&mut self, event: &UiEvent) -> EventResult {
        match event {
            UiEvent::Pointer(ev) => {
                let pt = KurboPoint::new(ev.position.x, ev.position.y);
                if ev.button == Some(PointerButton::Secondary) {
                    return self.handle_secondary_pointer(event, ev, pt);
                }
                if ev.properties.pointer_type == plico_renderer::PointerType::Touch
                    && let Some(result) = self.inner.route_contacts(ev)
                {
                    self.record_event_requests(&result);
                    return result;
                }
                if let Some(result) = self.caption_pointer(ev, pt) {
                    return result;
                }
                if let Some(result) = self.inner.select_with_pointer(ev, pt) {
                    self.record_event_requests(&result);
                    if result.handled || self.inner.pointer_target(pt).is_none() {
                        return result;
                    }
                }
                let hit = self.inner.pointer_target(pt);
                let scrollbar_redraw = match ev.phase {
                    PointerPhase::Leave | PointerPhase::Cancel => {
                        self.inner.update_scrollbar_hover(None)
                    }
                    PointerPhase::Down
                        if ev.properties.pointer_type == plico_renderer::PointerType::Touch =>
                    {
                        self.inner.update_scrollbar_hover(None)
                    }
                    PointerPhase::Move | PointerPhase::Enter | PointerPhase::Down
                        if ev.properties.pointer_type != plico_renderer::PointerType::Touch =>
                    {
                        self.inner.update_scrollbar_hover(hit.map(|id| (id, pt)))
                    }
                    _ => false,
                };
                let mut result = match ev.phase {
                    PointerPhase::Move => {
                        let mut result = self.inner.set_hovered(hit);
                        if let Some(target) = self.inner.pressed.or(hit) {
                            let r = self.inner.gesture_move(target, ev);
                            result.merge(r);
                        }
                        result
                    }
                    PointerPhase::Down => {
                        let is_touch =
                            ev.properties.pointer_type == plico_renderer::PointerType::Touch;
                        if ev.button != Some(PointerButton::Primary) && !is_touch {
                            return EventResult::IGNORED;
                        }
                        self.needs_paint |= self.inner.set_focus_visible(false);
                        let hover = self.inner.set_hovered(hit);
                        self.inner.pressed = hit;
                        self.inner.pressed_pointer = ev.properties;
                        self.inner.arm_native_drag(ev);
                        if let Some(id) = hit {
                            self.inner.mark_press_observers(id);
                        }
                        self.inner.set_pointer_focus(hit, pt);
                        let mut result = hover;
                        if let Some(target) = hit {
                            let r = self.inner.dispatch_to(target, event);
                            self.inner.begin_gesture(target, ev);
                            result = EventResult {
                                handled: true,
                                request_paint: true,
                                request_rebuild: r.request_rebuild || result.request_rebuild,
                                ..r
                            };
                        } else {
                            result.request_paint = true;
                        }
                        result
                    }
                    PointerPhase::Up | PointerPhase::Cancel => {
                        self.inner.gestures.clear();
                        let pressed = self.inner.pressed.take();
                        if let Some(id) = pressed {
                            self.inner.mark_press_observers(id);
                        }
                        let target = pressed.or(hit);
                        let mut result =
                            target.map_or(EventResult::IGNORED, |target| EventResult {
                                request_paint: true,
                                ..self.inner.dispatch_to(target, event)
                            });
                        if ev.phase == PointerPhase::Cancel {
                            let hover = self.inner.set_hovered(None);
                            result.request_rebuild |= hover.request_rebuild;
                            result.request_paint |= hover.request_paint;
                        }
                        result
                    }
                    PointerPhase::Leave => {
                        let mut result =
                            self.inner.pressed.map_or(EventResult::IGNORED, |target| {
                                self.inner.dispatch_to(target, event)
                            });
                        let hover = self.inner.set_hovered(None);
                        result.request_paint |= hover.request_paint;
                        result.request_rebuild |= hover.request_rebuild;
                        result
                    }
                    PointerPhase::Enter => EventResult::IGNORED,
                };
                result.request_paint |= scrollbar_redraw;
                self.record_event_requests(&result);
                result
            }
            UiEvent::Key(ev) => {
                if ev.phase == KeyPhase::Down && self.inner.set_focus_visible(true) {
                    self.needs_paint = true;
                }
                if let Some(result) = self.menu_typeahead(ev) {
                    return result;
                }
                if let Some(result) = self.move_submenu_focus(ev) {
                    return result;
                }
                if let Some(result) = self.handle_find_shortcut(ev) {
                    return result;
                }
                if ev.phase == KeyPhase::Down
                    && ev.modifiers.is_empty()
                    && self.move_menu_focus(ev.key.as_str())
                {
                    return EventResult {
                        request_paint: true,
                        ..EventResult::HANDLED
                    };
                }
                if ev.phase == KeyPhase::Down
                    && ev.key == "Escape"
                    && let Some(overlay_id) = self.top_interactive_overlay()
                {
                    let r = self.inner.dispatch_to(overlay_id, event);
                    if r.handled {
                        self.record_event_requests(&r);
                        return r;
                    }
                }
                if ev.phase == KeyPhase::Down && ev.key == "Tab" {
                    if let Some(id) = self.inner.focused
                        && self
                            .inner
                            .focused_widget()
                            .and_then(|pod| pod.widget.as_deref())
                            .is_some_and(Widget::accepts_text_input)
                    {
                        let result = self.inner.dispatch_to(id, event);
                        if result.handled {
                            self.needs_rebuild |= result.request_rebuild;
                            self.needs_paint |= result.request_paint || result.request_layout;
                            return result;
                        }
                    }
                    let popup = self
                        .focused_menu()
                        .map(|mut current| {
                            loop {
                                let (menu, opener) = current;
                                if let Some(widget) = self.inner.pod_mut(menu).widget.as_deref_mut()
                                {
                                    widget.dismiss_overlay();
                                }
                                if let Some(parent) = self.inner.containing_menu(opener) {
                                    current = parent;
                                } else {
                                    let restore = self
                                        .inner
                                        .modal_openers
                                        .get(&menu)
                                        .copied()
                                        .filter(|&id| !self.inner.is_inert(id))
                                        .unwrap_or(opener);
                                    self.inner.set_focus(Some(restore));
                                    self.needs_rebuild = true;
                                    break menu;
                                }
                            }
                        })
                        .or_else(|| self.dismiss_dialog_popover_on_tab());
                    let mut moved = self.move_focus(ev.modifiers.shift(), None, popup);
                    if popup.is_some() {
                        self.needs_rebuild = true;
                        moved.handled = true;
                        moved.request_rebuild = true;
                    }
                    if moved.handled {
                        return moved;
                    }
                }
                if self.move_roving_focus(ev) {
                    return EventResult {
                        request_paint: true,
                        ..EventResult::HANDLED
                    };
                }
                if let Some(result) = self.inner.select_with_key(ev) {
                    self.needs_paint |= result.request_paint;
                    return result;
                }
                let mut result = EventResult::IGNORED;
                if let Some(target) = self.inner.focused {
                    let r = self.dispatch_to_widget(target, event);
                    if r.handled {
                        return r;
                    }
                    result = r;
                }
                if self.activate_scoped_shortcut(ev) {
                    return EventResult {
                        consume_key_text: true,
                        ..EventResult::REBUILD
                    };
                }
                if let Some(r) = self.run_context_shortcut(ev) {
                    return r;
                }
                if self.spatial_focus
                    && ev.phase == KeyPhase::Down
                    && ev.modifiers.is_empty()
                    && let Some(reply) = self.spatial_arrow(ev.key.as_str(), event)
                {
                    return reply;
                }
                if let Some(reply) = self.dispatch_scroll_key(event) {
                    return reply;
                }
                let mut key_targets = Vec::new();
                self.inner
                    .collect_window_key_targets(self.inner.root, &mut key_targets);
                for target in key_targets {
                    if Some(target) == self.inner.focused {
                        continue;
                    }
                    let r = self.dispatch_to_widget(target, event);
                    if r.handled {
                        return r;
                    }
                }
                result
            }
            UiEvent::Wheel(ev) => {
                let pt = KurboPoint::new(ev.position.x, ev.position.y);
                let mut boundary = self.inner.root;
                let mut next = None;
                for &overlay in self.inner.overlays.iter().rev() {
                    if let Some(hit) = self.inner.wheel_target(overlay, pt) {
                        boundary = overlay;
                        next = Some(hit);
                        break;
                    }
                    if self
                        .inner
                        .pod(overlay)
                        .widget
                        .as_deref()
                        .is_some_and(Widget::is_modal)
                    {
                        return EventResult::HANDLED;
                    }
                }
                if next.is_none() {
                    next = self.inner.wheel_target(boundary, pt);
                }
                let mut wheel = *ev;
                let mut route = crate::widget::WheelRoute::default();
                let mut result = EventResult::IGNORED;
                // Follow the retained parent chain only as far as the hit root.
                // An overlay must not leak residual scroll to its logical parent.
                while let Some(target) = next {
                    next = if target == boundary {
                        None
                    } else {
                        self.inner.pod(target).parent
                    };
                    let reply = self.inner.dispatch_with_wheel_route(
                        target,
                        &UiEvent::Wheel(wheel),
                        Some(&mut route),
                    );
                    if !reply.handled {
                        continue;
                    }
                    result.merge(reply);
                    let Some(remaining) = route.remaining.take() else {
                        break;
                    };
                    if remaining == kurbo::Vec2::ZERO {
                        break;
                    }
                    route.axes_resolved = true;
                    wheel.delta_x = remaining.x;
                    wheel.delta_y = remaining.y;
                }
                self.needs_rebuild |= result.request_rebuild;
                self.needs_paint |= result.request_paint || result.request_layout;
                result
            }
            UiEvent::EmbeddedViewTabExit(exit) => {
                self.move_focus(exit.backwards, Some(exit.key), None)
            }
            UiEvent::Focus(focused) if *focused != self.inner.window_focused => {
                self.inner.window_focused = *focused;
                let mut result = EventResult::IGNORED;
                if !focused {
                    self.needs_paint |= self.inner.update_scrollbar_hover(None);
                    if self.inner.gestures.captured {
                        result.merge(self.inner.cancel_contacts());
                    }
                    self.inner.gestures.clear();
                    self.inner.text_selection.cancel_drag();
                    if let Some(pressed) = self.inner.pressed.take() {
                        self.inner.mark_press_observers(pressed);
                        let position = self.inner.pointer_position.unwrap_or_default();
                        result = self.inner.dispatch_to(
                            pressed,
                            &UiEvent::Pointer(PointerEvent {
                                phase: PointerPhase::Cancel,
                                position: plico_renderer::Point {
                                    x: position.x,
                                    y: position.y,
                                },
                                button: None,
                                buttons: 0,
                                modifiers: plico::Modifiers::empty(),
                                properties: self.inner.pressed_pointer,
                            }),
                        );
                        result.request_paint = true;
                    }
                }
                let mut notified = false;
                if let Some(id) = self.inner.focused {
                    self.inner.notify_focus(id, *focused);
                    notified = true;
                }
                let mut key_targets = Vec::new();
                self.inner
                    .collect_window_key_targets(self.inner.root, &mut key_targets);
                for target in key_targets {
                    if Some(target) != self.inner.focused {
                        self.inner.notify_focus(target, *focused);
                        notified = true;
                    }
                }
                result.request_rebuild |= notified;
                result.request_paint |= notified;
                self.needs_rebuild |= result.request_rebuild;
                self.needs_paint |= result.request_paint;
                result
            }
            UiEvent::Gesture(gesture) => {
                use plico_renderer::GestureEvent::{Hold, Pinch};
                let pinch = matches!(gesture, Pinch { .. });
                if pinch && self.inner.gestures.captured {
                    return EventResult::HANDLED;
                }
                let position = gesture
                    .position()
                    .map(|point| KurboPoint::new(point.x, point.y));
                if let Some(position) = position {
                    return self.inner.pointer_target(position).map_or(
                        EventResult::IGNORED,
                        |target| {
                            let target = if matches!(gesture, Hold { .. }) {
                                target
                            } else {
                                self.inner.pair_owner(target, target).unwrap_or(target)
                            };
                            self.dispatch_to_widget(target, event)
                        },
                    );
                }
                if pinch
                    && let Some(target) = self
                        .inner
                        .pointer_position
                        .and_then(|pt| self.inner.pointer_target(pt))
                    && let Some(owner) = self.inner.pair_owner(target, target)
                {
                    return self.dispatch_to_widget(owner, event);
                }
                let target = self.inner.hovered.or(self.inner.pressed).or_else(|| {
                    self.inner.pointer_position.and_then(|pt| {
                        self.inner
                            .hit_at(pt, |id, w, _| w.interactive().then_some(id))
                    })
                });
                if let Some(target) = target {
                    let r = self.inner.dispatch_to(target, event);
                    if r.request_rebuild {
                        self.needs_rebuild = true;
                    }
                    if r.request_paint || r.request_layout {
                        self.needs_paint = true;
                    }
                    return r;
                }
                EventResult::IGNORED
            }
            UiEvent::TextInput(_) | UiEvent::Ime(_) | UiEvent::Paste(_) => {
                if let Some(target) = self.inner.focused {
                    let r = self.dispatch_to_widget(target, event);
                    return r;
                }
                EventResult::IGNORED
            }
            _ => EventResult::IGNORED,
        }
    }

    fn move_focus(
        &mut self,
        backwards: bool,
        from: Option<plico::EmbeddedViewKey>,
        skip: Option<NodeId>,
    ) -> EventResult {
        let focus_root = self.inner.active_modal().unwrap_or(self.inner.root);
        let mut focusables = Vec::new();
        self.inner.collect_focusable(focus_root, &mut focusables);
        if let Some(skip) = skip {
            focusables.retain(|&id| !self.inner.contains_node(skip, id));
        }
        if focusables.is_empty() {
            return EventResult::IGNORED;
        }
        let current = if let Some(from) = from {
            focusables.iter().position(|&id| {
                self.inner
                    .web_view_widget(id)
                    .is_some_and(|view| view.view == from)
            })
        } else {
            self.inner
                .focused
                .and_then(|id| focusables.iter().position(|&entry| entry == id))
        };
        // A programmatically focused page or group is an anchor in the Tab
        // order even when it has intentionally opted out of sequential focus.
        let first_child = current
            .is_none()
            .then(|| {
                let focused = self.inner.focused?;
                focusables
                    .iter()
                    .position(|&id| self.inner.contains_node(focused, id))
            })
            .flatten();
        let count = focusables.len();
        let next = match (current, first_child, backwards) {
            (Some(index), _, true) | (None, Some(index), true) => (index + count - 1) % count,
            (Some(index), _, false) => (index + 1) % count,
            (None, Some(index), false) => index,
            (None, None, true) => count - 1,
            (None, None, false) => 0,
        };
        self.inner.focus_with_reveal(focusables[next]);
        self.needs_paint = true;
        EventResult {
            request_paint: true,
            ..EventResult::HANDLED
        }
    }

    /// Internal mount root used by backends projecting the widget hierarchy.
    pub fn root(&self) -> NodeId {
        self.inner.root
    }

    /// Whether the last declaration requested another pass.
    pub fn declaration_requested(&self) -> bool {
        self.needs_rebuild
    }

    /// Identity scopes do not create a host layout element.
    pub fn is_projection_scope(&self, id: NodeId) -> bool {
        self.inner
            .get_pod(id)
            .is_some_and(|pod| pod.widget_type == TypeId::of::<PassThroughWidget>())
    }

    /// Read a mounted widget for a host-owned native projection.
    pub fn mounted_widget(&self, id: NodeId) -> Option<&dyn Widget> {
        self.inner.get_pod(id)?.widget.as_deref()
    }

    /// Iterate over a mounted node's children in declaration order.
    pub fn mounted_children(&self, id: NodeId) -> impl Iterator<Item = NodeId> + '_ {
        self.inner
            .get_pod(id)
            .into_iter()
            .flat_map(|pod| pod.children.iter().map(|&(_, child)| child))
    }

    /// Queue an invocation from a native backend without synthesizing a
    /// pointer event in coordinates owned by that backend.
    pub fn activate(&mut self, id: NodeId) -> bool {
        self.apply_widget_action(id, |widget| widget.activate())
    }

    /// Deliver a complete field value from a native text control.
    pub fn replace_native_text(&mut self, id: NodeId, text: &str) -> bool {
        self.apply_widget_action(id, |widget| widget.replace_native_text(text))
    }

    /// Submit a field from a native text control.
    pub fn submit_native_text(&mut self, id: NodeId) -> bool {
        self.apply_widget_action(id, |widget| widget.submit_native_text())
    }

    pub(crate) fn apply_widget_action(
        &mut self,
        id: NodeId,
        edit: impl FnOnce(&mut dyn Widget) -> EventResult,
    ) -> bool {
        let Some(widget) = self.inner.get_pod(id).and_then(|pod| pod.widget.as_deref()) else {
            return false;
        };
        if self.inner.is_inert(id) || (!widget.interactive() && !widget.focusable()) {
            return false;
        }
        let result = edit(
            self.inner
                .pod_mut(id)
                .widget
                .as_deref_mut()
                .expect("mounted widget"),
        );
        self.needs_rebuild |= result.request_rebuild;
        let mut dirty = DirtyFlags::empty();
        if result.request_paint {
            dirty.insert(DirtyFlags::PAINT);
        }
        if result.request_layout {
            dirty.insert(DirtyFlags::LAYOUT);
        }
        if !dirty.is_empty() {
            self.needs_paint = true;
            self.inner.mark_dirty(id, dirty);
        }
        result.handled
    }

    /// Look up the first retained widget of type `W` (useful in deterministic tests).
    pub fn find_widget<W: Widget>(&self, pred: impl Fn(&W) -> bool) -> Option<NodeId> {
        for pod in self.inner.pods.iter().flatten() {
            if let Some(w) = pod
                .widget
                .as_deref()
                .and_then(|w| w.as_any().downcast_ref::<W>())
                && pred(w)
            {
                return Some(pod.id);
            }
        }
        None
    }
}
