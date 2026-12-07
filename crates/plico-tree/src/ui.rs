//! Minimal `Ui` declaration cursor.
//!
//! Deliberately does NOT carry widget constructor methods (no `ui.text`, no `ui.button`,
//! no 14 hardcoded widget fields). All built-in and custom widgets are standalone owned
//! builders that submit via `.show(ui)` / `.show(ui, |ui| { ... })`.

use std::any::TypeId;
use std::hash::Hash;
use std::panic::Location;

use crate::{
    key::{Key, NodeId},
    style::{FrameTime, Theme},
    tree::{PassThroughWidget, TreeInner},
    widget::{Widget, WidgetSpec},
};

struct ParentFrame {
    parent: NodeId,
    component: Option<Key>,
    cursor: usize,
    new_children: Vec<(Key, NodeId)>,
    fast_path: bool,
}

/// Minimal immediate tree-building cursor.
pub struct Ui<'t> {
    pub(crate) tree: &'t mut TreeInner,
    theme: &'t Theme,
    time: FrameTime,
    parent: NodeId,
    component: Option<Key>,
    cursor: usize,
    new_children: Vec<(Key, NodeId)>,
    fast_path: bool,
}

impl<'t> Ui<'t> {
    pub(crate) fn new(
        tree: &'t mut TreeInner,
        theme: &'t Theme,
        time: FrameTime,
        parent: NodeId,
        mut scratch: Vec<(Key, NodeId)>,
    ) -> Self {
        scratch.clear();
        tree.visibility.begin(parent);
        tree.scoped_shortcuts.remove(&parent);
        Self {
            tree,
            theme,
            time,
            parent,
            component: None,
            cursor: 0,
            new_children: scratch,
            fast_path: true,
        }
    }

    /// Active theme snapshot.
    #[inline]
    pub fn theme(&self) -> &Theme {
        self.theme
    }

    /// Accessibility settings supplied by the current window or browser.
    pub fn display_preferences(&self) -> plico::DisplayPreferences {
        self.tree.display_preferences
    }

    /// Whether the host has hidden or occluded the current window.
    pub fn window_occluded(&self) -> bool {
        self.tree.window_occluded
    }

    /// Logical insets covered by system bars, cutouts, or the keyboard.
    pub fn safe_area(&self) -> plico::Edges<f32> {
        self.tree.safe_area
    }

    /// Injected deterministic frame clock.
    #[inline]
    pub fn time(&self) -> FrameTime {
        self.time
    }

    /// Current elapsed frame time from the injected clock.
    #[inline]
    pub fn now(&self) -> std::time::Duration {
        self.time.now
    }

    /// Current logical viewport size `[width, height]`.
    #[inline]
    pub fn viewport_size(&self) -> [f32; 2] {
        [self.tree.viewport.width, self.tree.viewport.height]
    }

    /// Current logical viewport width.
    #[inline]
    pub fn viewport_width(&self) -> f32 {
        self.tree.viewport.width
    }

    /// Request the offset of the scroll container whose content is being declared.
    /// The offset is clamped against the layout of the newly declared content.
    pub fn scroll_content_to(&mut self, offset: f32) {
        if offset.is_finite()
            && let Some(scroll) = self.current_widget_mut::<crate::widgets::ScrollWidget>()
        {
            scroll.request_offset(offset);
            self.tree.mark_dirty(
                self.parent,
                crate::DirtyFlags::LAYOUT | crate::DirtyFlags::PAINT,
            );
        }
    }

    /// Drain cross-axis wheel movement as (viewport fraction, logical pixels).
    pub fn take_cross_scroll(&mut self, id: NodeId) -> Vec<(f32, f32)> {
        if self.tree.get_pod(id).is_none() {
            return Vec::new();
        }
        self.tree
            .pod_mut(id)
            .widget
            .as_deref_mut()
            .and_then(|widget| {
                widget
                    .as_any_mut()
                    .downcast_mut::<crate::widgets::ScrollWidget>()
            })
            .map_or_else(Vec::new, crate::widgets::ScrollWidget::take_cross_scroll)
    }

    /// Register this container's shortcuts. The nearest matching focus
    /// ancestor receives the activation after the focused widget has handled input.
    /// Call once per container with all bindings.
    pub fn scoped_shortcuts(
        &mut self,
        bindings: &'static [plico::Shortcut],
    ) -> Option<plico::Shortcut> {
        if !bindings.is_empty() {
            self.tree.scoped_shortcuts.insert(self.parent, bindings);
        }
        let (owner, binding) = self.tree.pending_shortcut?;
        if owner != self.parent {
            return None;
        }
        self.tree.pending_shortcut = None;
        bindings.contains(&binding).then_some(binding)
    }

    /// Observe how much of the current container is visible. Zero requires
    /// positive overlap. Margins expand the window and enclosing scrollports.
    /// The first declaration reads false until layout resolves visibility.
    pub fn in_view(&mut self, amount: f32, margin: crate::Edges<f32>) -> bool {
        self.tree.visibility.observe(self.parent, amount, margin)
    }

    /// Queue a polite accessibility announcement for the host.
    pub fn announce(&mut self, text: impl Into<String>) {
        self.tree.announcements.push(text.into());
    }

    /// Run another declaration pass after a local state transition.
    pub fn request_rebuild(&mut self) {
        self.tree.declaration_requested = true;
    }

    /// Request another animation frame from the host.
    #[inline]
    pub fn request_animation_frame(&mut self) {
        self.track_animation();
        self.request_untracked_animation_frame();
    }

    fn track_animation(&mut self) {
        if self.tree.animation_owners.last() != Some(&self.parent) {
            self.tree.animation_owners.push(self.parent);
        }
    }

    pub(crate) fn request_untracked_animation_frame(&mut self) {
        self.tree.animation_requested = true;
    }

    fn request_animation_frame_at(&mut self, at: std::time::Duration) {
        self.track_animation();
        self.request_rebuild_at(at);
    }

    /// Request a rebuild at or after the given monotonic timestamp.
    #[inline]
    pub fn request_rebuild_at(&mut self, at: std::time::Duration) {
        self.tree.rebuild_at = Some(match self.tree.rebuild_at {
            Some(existing) => existing.min(at),
            None => at,
        });
    }

    /// Resolve the inherited catalog, with English as the default.
    pub fn localizer(&self) -> &dyn plico::Localizer {
        if let Some(localizer) = self.env::<std::rc::Rc<dyn plico::Localizer>>() {
            localizer.as_ref()
        } else {
            plico::english()
        }
    }

    /// Resolve an application string in the current locale.
    pub fn tr(&self, id: &str, fallback: &'static str) -> std::borrow::Cow<'_, str> {
        self.localizer().text(id, fallback)
    }

    /// Read a typed environment value provided by an enclosing [`Ui::provide`].
    #[inline]
    pub fn env<T: 'static>(&self) -> Option<&T> {
        self.tree.env.get::<T>()
    }

    /// Provide a typed environment value `T` for the duration of `body`.
    pub fn provide<T: 'static, R>(&mut self, value: T, body: impl FnOnce(&mut Ui<'_>) -> R) -> R {
        self.tree.env.push(value);
        let result = body(self);
        self.tree.env.pop::<T>();
        result
    }

    /// Enter the identity namespace of a component without inserting a layout node.
    #[track_caller]
    #[doc(hidden)]
    pub fn __component<R>(
        &mut self,
        definition: &'static str,
        body: impl FnOnce(&mut Self) -> R,
    ) -> R {
        let call = Key::caller(Location::caller());
        let previous = self.component;
        self.component = Some(Key::of((previous, call, definition)));
        let result = body(self);
        self.component = previous;
        result
    }

    /// Create an isolated identity scope at the caller's source location.
    #[track_caller]
    pub fn scope<R>(&mut self, body: impl FnOnce(&mut Ui<'_>) -> R) -> R {
        let key = Key::caller(Location::caller());
        let id = self.reconcile_passthrough(key, PassThroughWidget::scope);
        self.with_parent(id, body)
    }

    /// Create an explicitly keyed identity scope for dynamic lists.
    pub fn keyed<R>(&mut self, key: impl Hash, body: impl FnOnce(&mut Ui<'_>) -> R) -> R {
        let key = Key::of(key);
        let id = self.reconcile_passthrough(key, PassThroughWidget::scope);
        self.with_parent(id, body)
    }

    /// True O(1) hierarchical memoization: when `dep` equals the previous frame's
    /// dependency, neither `body` nor any retained descendant is visited.
    #[track_caller]
    pub fn memo<D: PartialEq + 'static>(&mut self, dep: D, body: impl FnOnce(&mut Ui<'_>)) {
        let key = Key::caller(Location::caller());
        let id = self.next_child(key, TypeId::of::<PassThroughWidget>(), || {
            Box::new(PassThroughWidget::scope())
        });
        let hit = self
            .tree
            .pod(id)
            .widget
            .as_deref()
            .and_then(|w| w.as_any().downcast_ref::<PassThroughWidget>())
            .is_some_and(|m| {
                m.dep_type == Some(TypeId::of::<D>())
                    && m.dep.as_deref().and_then(|d| d.downcast_ref::<D>()) == Some(&dep)
            });
        if hit
            && !self
                .tree
                .pending_shortcut
                .is_some_and(|(owner, _)| self.tree.contains_node(id, owner))
        {
            return;
        }
        if let Some(w) = self.tree.pod_mut(id).widget.as_deref_mut()
            && let Some(m) = w.as_any_mut().downcast_mut::<PassThroughWidget>()
        {
            m.dep_type = Some(TypeId::of::<D>());
            m.dep = Some(Box::new(dep));
        }
        self.with_parent(id, body);
    }

    /// Component-local state retained on the node and automatically freed on unmount.
    /// Zero `Rc<RefCell>`: borrows `&mut L` directly alongside `&mut Ui`.
    #[track_caller]
    pub fn local<L: 'static, R>(
        &mut self,
        init: impl FnOnce() -> L,
        body: impl FnOnce(&mut L, &mut Ui<'_>) -> R,
    ) -> R {
        let mut init = Some(init);
        let key = Key::caller(Location::caller());
        let id = self.next_child(key, TypeId::of::<PassThroughWidget>(), || {
            Box::new(PassThroughWidget::local((init.take().unwrap())()))
        });
        let mut slot = {
            let w = self
                .tree
                .pod_mut(id)
                .widget
                .as_deref_mut()
                .expect("local slot widget")
                .as_any_mut()
                .downcast_mut::<PassThroughWidget>()
                .expect("PassThroughWidget");
            if w.local_type != Some(TypeId::of::<L>()) {
                w.local_type = Some(TypeId::of::<L>());
                w.local = Some(Box::new((init.take().unwrap())()));
            }
            w.local.take().expect("re-entrant local state access")
        };
        let result = {
            let value = slot.downcast_mut::<L>().expect("local state type matches");
            self.with_parent(id, |ui| body(value, ui))
        };
        if let Some(w) = self.tree.pod_mut(id).widget.as_deref_mut()
            && let Some(m) = w.as_any_mut().downcast_mut::<PassThroughWidget>()
        {
            m.local = Some(slot);
        }
        result
    }

    /// Mount component-local state with a handle for background notifications.
    /// The handle stops requesting frames when this call site unmounts.
    #[track_caller]
    pub fn local_async<L: 'static, R>(
        &mut self,
        init: impl FnOnce(crate::RebuildHandle) -> L,
        body: impl FnOnce(&mut L, &mut Ui<'_>) -> R,
    ) -> R {
        self.local(
            || {
                (
                    std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
                    None,
                )
            },
            |(mount, value), ui| {
                let value = value.get_or_insert_with(|| {
                    init(crate::RebuildHandle::new(&ui.tree.rebuild_inbox, mount))
                });
                body(value, ui)
            },
        )
    }

    pub(crate) fn first_child(&self) -> Option<NodeId> {
        self.tree
            .pod(self.parent)
            .children
            .first()
            .map(|&(_, id)| id)
    }

    pub(crate) fn has_declared_sibling(&self) -> bool {
        self.cursor != 0
    }

    /// Mount or update an open leaf [`WidgetSpec`] at the caller's site (or explicit key).
    #[track_caller]
    pub fn widget<S: WidgetSpec>(&mut self, spec: S) -> (NodeId, S::Response) {
        let caller = Location::caller();
        let key = spec.explicit_key().unwrap_or_else(|| Key::caller(caller));
        self.reconcile_spec(key, spec)
    }

    /// Mount or update an open container [`WidgetSpec`] and declare its children.
    #[track_caller]
    pub fn container<S: WidgetSpec, R>(
        &mut self,
        spec: S,
        children: impl FnOnce(&mut Ui<'_>) -> R,
    ) -> (NodeId, S::Response, R) {
        let (id, response) = self.widget(spec);
        let inner = self.with_parent(id, children);
        (id, response, inner)
    }

    /// Whether a custom tooltip is open. This changes on hover, keyboard
    /// focus, Escape, or activation, and schedules a declaration.
    pub fn tooltip_open(&self, anchor: NodeId) -> bool {
        self.tree.tooltips.shown_custom() == Some(anchor)
    }

    /// Draw the custom tooltip in window coordinates, above scroll clips.
    /// The layer is transparent to input and accessibility. Keep declaring it
    /// while exit artwork is visible, even after [`Self::tooltip_open`] is false.
    #[track_caller]
    pub fn tooltip_layer(&mut self, anchor: NodeId, children: impl FnOnce(&mut Ui<'_>)) {
        if let Some(bounds) = self.tree.tooltips.custom_bounds(anchor) {
            self.container(crate::tooltip::TooltipLayer { anchor, bounds }, children);
        }
    }

    /// Latest pointer position in window coordinates, or `None` after it leaves.
    pub fn pointer_position(&self) -> Option<kurbo::Point> {
        self.tree.pointer_position()
    }

    /// Read another node's last window-space layout. Returns `None` if it has
    /// not been laid out, was removed, or belongs to another tree.
    pub fn rect_of(&self, id: NodeId) -> Option<kurbo::Rect> {
        self.tree.rect_of(id)
    }

    pub(crate) fn current_widget_mut<W: Widget>(&mut self) -> Option<&mut W> {
        self.tree
            .pod_mut(self.parent)
            .widget
            .as_deref_mut()?
            .as_any_mut()
            .downcast_mut()
    }

    #[inline]
    pub fn current_pressed(&self) -> bool {
        self.tree.pressed == Some(self.parent)
    }

    #[inline]
    pub fn is_hovered(&self, id: NodeId) -> bool {
        self.tree.hovered == Some(id)
    }

    #[inline]
    pub fn is_focused(&self, id: NodeId) -> bool {
        self.tree.focused == Some(id)
    }

    /// Ask ancestor scroll containers to reveal a declared node after layout.
    pub fn reveal_in_scroll(&mut self, id: NodeId) {
        self.tree.scroll_reveal = self.tree.get_pod(id).map(|_| (id, None));
    }

    /// Reveal a vertical interval measured from the top of a declared node.
    pub fn reveal_in_scroll_region(&mut self, id: NodeId, vertical: [f32; 2]) {
        if vertical[0].is_finite() && vertical[1].is_finite() && vertical[0] <= vertical[1] {
            self.tree.scroll_reveal = self.tree.get_pod(id).map(|_| (id, Some(vertical)));
        }
    }

    /// Move keyboard focus to a mounted, focusable node and reveal it in its scroll container.
    pub fn request_focus(&mut self, id: NodeId) {
        if self
            .tree
            .get_pod(id)
            .and_then(|pod| pod.widget.as_deref())
            .is_some_and(Widget::focusable)
            && !self.tree.is_inert(id)
        {
            self.tree.focus_with_reveal(id);
        }
    }

    #[inline]
    pub(crate) fn set_focus(&mut self, id: NodeId) {
        self.tree.focus_with_reveal(id);
    }

    /// Sample a call-site scoped sequence on the host frame clock. Changing
    /// `options.run` replays it from the current sample.
    #[track_caller]
    pub fn keyframes(
        &mut self,
        frames: &[plico::Keyframe],
        options: plico::KeyframeOptions,
    ) -> f32 {
        use plico::KeyframePlayback;
        let now = self.now();
        let reduced = self.display_preferences().reduce_motion;
        self.local(
            || KeyframePlayback::begin(now, frames, options),
            |playback, ui| {
                let (value, deadline) = playback.update(now, frames, options, reduced);
                match deadline {
                    Some(at) if at > now => ui.request_animation_frame_at(at),
                    Some(_) => ui.request_animation_frame(),
                    None => {}
                }
                value
            },
        )
    }

    /// Animate a declaration or layout value toward `target` with a curve, spring, or delay.
    #[track_caller]
    pub fn animate_to(&mut self, target: f32, animation: plico::Animation) -> f32 {
        self.animate_channel(None, target, animation)
    }

    /// Animate an item identified by a business key at this declaration site.
    #[track_caller]
    pub fn animate_to_keyed(
        &mut self,
        key: impl Hash,
        target: f32,
        animation: plico::Animation,
    ) -> f32 {
        let site = Key::caller(Location::caller());
        self.animate_channel(Some(Key::of(("animation", site, key))), target, animation)
    }

    #[track_caller]
    fn animate_channel(
        &mut self,
        key: Option<Key>,
        target: f32,
        animation: plico::Animation,
    ) -> f32 {
        assert!(target.is_finite(), "animation target must be finite");
        animation.validate();
        let now = self.now();
        let reduced = self.display_preferences().reduce_motion;
        let (_, (value, active)) = self.widget(AnimateChannelSpec {
            key,
            target,
            animation,
            now,
            reduced,
        });
        if active {
            self.request_animation_frame();
        }
        value
    }

    /// Animate ordered business keys and their extents on one axis, keeping
    /// removed items mounted until their exit animation completes.
    #[track_caller]
    pub fn animated_list<K: Copy + Eq + Hash + 'static, R>(
        &mut self,
        targets: impl IntoIterator<Item = (K, f32)>,
        animation: plico::Animation,
        build: impl FnOnce(&mut Ui<'_>, f32, &[plico::ListItemFrame<K>]) -> R,
    ) -> R {
        animation.validate();
        let now = self.now();
        let reduced = self.display_preferences().reduce_motion;
        self.local(plico::ListState::<K>::default, |state, ui| {
            let (extent, active) = state.sample(targets, now, animation, reduced);
            if active {
                ui.request_animation_frame();
            }
            build(ui, extent, state.frames())
        })
    }

    /// Run a coordinated multi-track timeline playhead on the injected frame clock.
    #[track_caller]
    pub fn timeline<R>(
        &mut self,
        options: plico::TimelineOptions,
        build: impl FnOnce(&mut Ui<'_>, &mut plico::TimelinePass<'_>) -> R,
    ) -> R {
        let now = self.now();
        let reduced = self.display_preferences().reduce_motion;
        self.local(plico::TimelinePlayhead::default, |playhead, ui| {
            let mut pass = playhead.begin(options, now, reduced);
            let result = build(ui, &mut pass);
            if pass.needs_animation_frame() {
                ui.request_animation_frame();
            }
            result
        })
    }

    /// Reusable formatting buffer for zero-allocation `fmt!` text.
    #[inline]
    pub(crate) fn format_into(&mut self, args: std::fmt::Arguments<'_>) -> &str {
        use std::fmt::Write;
        self.tree.format_buf.clear();
        let _ = self.tree.format_buf.write_fmt(args);
        self.tree.format_buf.as_str()
    }

    #[inline]
    fn reconcile_passthrough(
        &mut self,
        key: Key,
        make: impl FnOnce() -> PassThroughWidget,
    ) -> NodeId {
        let key = self.component_key(key);
        let ty = TypeId::of::<PassThroughWidget>();
        if let Some(id) = self.prepare_slot(key, ty) {
            id
        } else {
            self.commit_new_slot(key, ty, Box::new(make()))
        }
    }

    #[inline]
    fn reconcile_spec<S: WidgetSpec>(&mut self, key: Key, spec: S) -> (NodeId, S::Response) {
        let key = self.component_key(key);
        let target_type = TypeId::of::<S::Widget>();
        if let Some(id) = self.prepare_slot(key, target_type) {
            let pod = self.tree.pod_mut(id);
            let widget = pod
                .widget
                .as_deref_mut()
                .expect("valid widget")
                .as_any_mut()
                .downcast_mut::<S::Widget>()
                .expect("widget type matches");
            let (dirty, response) = spec.update(widget);
            if !dirty.is_empty() {
                self.tree.mark_dirty(id, dirty);
            }
            return (id, response);
        }
        let (widget, response) = spec.mount();
        let id = self.commit_new_slot(key, target_type, Box::new(widget));
        (id, response)
    }

    #[inline]
    fn component_key(&self, key: Key) -> Key {
        self.component
            .map_or(key, |component| Key::of((component, key)))
    }

    /// Non-generic child slot lookup & slow-path reuse (avoids monomorphizing
    /// reconciliation logic per `WidgetSpec` type).
    fn prepare_slot(&mut self, key: Key, target_type: TypeId) -> Option<NodeId> {
        self.tree.visited += 1;
        let idx = self.cursor;
        self.cursor += 1;

        if self.fast_path {
            let parent = self.tree.pod(self.parent);
            if let Some(&(existing_key, existing_id)) = parent.children.get(idx)
                && existing_key == key
                && self.tree.pod(existing_id).widget_type == target_type
            {
                return Some(existing_id);
            }
            self.fast_path = false;
            self.new_children.clear();
            let parent = self.tree.pod_mut(self.parent);
            self.new_children.extend_from_slice(&parent.children[..idx]);
            parent.children.drain(..idx);
        }

        if self.new_children.iter().any(|(k, _)| *k == key) {
            self.tree.duplicate_keys += 1;
        }

        let reused = {
            let parent = self.tree.pod_mut(self.parent);
            parent
                .children
                .iter()
                .position(|(k, _)| *k == key)
                .map(|pos| parent.children.swap_remove(pos).1)
        };

        if let Some(id) = reused {
            if self.tree.pod(id).widget_type == target_type {
                self.new_children.push((key, id));
                return Some(id);
            }
            self.tree.remove_subtree(id);
        }
        None
    }

    /// Non-generic allocation & registration for a newly mounted widget.
    fn commit_new_slot(
        &mut self,
        key: Key,
        target_type: TypeId,
        widget: Box<dyn Widget>,
    ) -> NodeId {
        let id = self.tree.alloc_pod(Some(self.parent), target_type, widget);
        self.new_children.push((key, id));
        self.tree.mark_dirty(
            self.parent,
            crate::DirtyFlags::LAYOUT | crate::DirtyFlags::PAINT,
        );
        id
    }

    #[inline]
    fn next_child(
        &mut self,
        key: Key,
        target_type: TypeId,
        make: impl FnOnce() -> Box<dyn Widget>,
    ) -> NodeId {
        let key = self.component_key(key);
        if let Some(id) = self.prepare_slot(key, target_type) {
            id
        } else {
            self.commit_new_slot(key, target_type, make())
        }
    }

    /// Non-generic parent push (keeps per-closure monomorphization to 3 lines).
    fn enter_parent(&mut self, child_id: NodeId) -> ParentFrame {
        self.tree.visibility.begin(child_id);
        self.tree.scoped_shortcuts.remove(&child_id);
        let mut scratch = self.tree.child_scratch.pop().unwrap_or_default();
        scratch.clear();
        ParentFrame {
            parent: std::mem::replace(&mut self.parent, child_id),
            component: self.component.take(),
            cursor: std::mem::replace(&mut self.cursor, 0),
            new_children: std::mem::replace(&mut self.new_children, scratch),
            fast_path: std::mem::replace(&mut self.fast_path, true),
        }
    }

    /// Non-generic parent pop & child commit.
    fn leave_parent(&mut self, frame: ParentFrame) {
        self.finish_parent();
        self.parent = frame.parent;
        self.component = frame.component;
        self.cursor = frame.cursor;
        self.new_children = frame.new_children;
        self.fast_path = frame.fast_path;
    }

    #[inline]
    pub(crate) fn with_parent<R>(
        &mut self,
        child_id: NodeId,
        body: impl FnOnce(&mut Ui<'_>) -> R,
    ) -> R {
        let frame = self.enter_parent(child_id);
        let result = body(self);
        self.leave_parent(frame);
        result
    }

    #[inline]
    pub(crate) fn finish_parent(&mut self) {
        self.tree.visibility.finish(self.parent);
        if self.fast_path {
            let parent = self.tree.pod_mut(self.parent);
            if parent.children.len() > self.cursor {
                let tail: Vec<_> = parent.children.drain(self.cursor..).collect();
                for (_, id) in tail {
                    self.tree.remove_subtree(id);
                }
                self.tree.mark_dirty(
                    self.parent,
                    crate::DirtyFlags::LAYOUT | crate::DirtyFlags::PAINT,
                );
            }
        } else {
            let old_tail = {
                let parent = self.tree.pod_mut(self.parent);
                let tail = std::mem::take(&mut parent.children);
                std::mem::swap(&mut parent.children, &mut self.new_children);
                tail
            };
            for (_, id) in old_tail {
                self.tree.remove_subtree(id);
            }
            self.tree.mark_dirty(
                self.parent,
                crate::DirtyFlags::LAYOUT | crate::DirtyFlags::PAINT,
            );
        }
        let buf = std::mem::take(&mut self.new_children);
        self.tree.child_scratch.push(buf);
    }
}

struct AnimateChannelWidget {
    channel: plico::ValueChannel,
}

impl Widget for AnimateChannelWidget {
    fn taffy_style(&self) -> taffy::Style {
        taffy::Style {
            display: taffy::Display::None,
            ..taffy::Style::DEFAULT
        }
    }

    fn layout(&mut self, _: &mut crate::LayoutCx<'_>, _: crate::BoxConstraints) -> crate::Size {
        crate::Size::ZERO
    }

    fn paint(&self, _: &mut crate::PaintCx<'_>, _: &mut crate::Scene) {}

    crate::impl_widget_any!();
}

struct AnimateChannelSpec {
    key: Option<Key>,
    target: f32,
    animation: plico::Animation,
    now: std::time::Duration,
    reduced: bool,
}

impl WidgetSpec for AnimateChannelSpec {
    type Widget = AnimateChannelWidget;
    type Response = (f32, bool);

    fn explicit_key(&self) -> Option<Key> {
        self.key
    }

    fn mount(self) -> (Self::Widget, Self::Response) {
        let mut channel = plico::ValueChannel::new(self.target, self.now);
        let sample = channel.sample(self.now, self.target, self.animation, self.reduced);
        (AnimateChannelWidget { channel }, sample)
    }

    fn update(self, widget: &mut Self::Widget) -> (crate::DirtyFlags, Self::Response) {
        let sample = widget
            .channel
            .sample(self.now, self.target, self.animation, self.reduced);
        (crate::DirtyFlags::empty(), sample)
    }
}
