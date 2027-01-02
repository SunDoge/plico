//! Minimal `Ui` declaration cursor.
//!
//! Deliberately does NOT carry widget constructor methods (no `ui.text`, no `ui.button`,
//! no 14 hardcoded widget fields). All built-in and custom widgets are standalone owned
//! builders that submit via `.show(ui)` / `.show(ui, |ui| { ... })`.

use std::{any::TypeId, hash::Hash};

use crate::{
    key::{ChildIdentity, Key, NodeId},
    style::{FrameTime, Theme},
    tree::{PassThroughWidget, TreeInner},
    widget::{Widget, WidgetSpec},
};

struct ParentFrame {
    parent: NodeId,
    component: Option<Key>,
    implicit_index: usize,
    cursor: usize,
    new_children: Vec<(Key, NodeId)>,
    fast_path: bool,
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) struct LabelStyle {
    pub(crate) font_size: f32,
    pub(crate) color: crate::Color,
}

/// Minimal immediate tree-building cursor.
pub struct Ui<'t> {
    pub(crate) tree: &'t mut TreeInner,
    theme: &'t Theme,
    time: FrameTime,
    pub(crate) parent: NodeId,
    pub(crate) label_style: LabelStyle,
    pub(crate) component: Option<Key>,
    implicit_index: usize,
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
    ) -> Self {
        tree.visibility.begin(parent);
        tree.hover_groups.remove(&parent);
        tree.pointer_groups.remove(&parent);
        tree.scoped_shortcuts.remove(&parent);
        tree.accessibility.remove(parent);
        let fast_path = !std::mem::take(&mut tree.pod_mut(parent).duplicate_children);
        Self {
            tree,
            theme,
            time,
            parent,
            label_style: LabelStyle {
                font_size: f32::from(theme.metrics.font_size),
                color: crate::Color::Foreground,
            },
            component: None,
            implicit_index: 0,
            cursor: 0,
            new_children: Vec::new(),
            fast_path,
        }
    }

    /// Active theme snapshot.
    #[inline]
    pub fn theme(&self) -> &Theme {
        self.theme
    }

    /// Apply label defaults during a container's child declarations.
    pub(crate) fn with_label_style<R>(
        &mut self,
        style: LabelStyle,
        children: impl FnOnce(&mut Ui<'_>) -> R,
    ) -> R {
        let previous = std::mem::replace(&mut self.label_style, style);
        let result = children(self);
        self.label_style = previous;
        result
    }

    plico::field_getters! {
        (&self);
        /// Accessibility settings supplied by the current window or browser.
        display_preferences: plico::DisplayPreferences => self.tree.display_preferences,
        /// Direction in the nearest inherited scope, defaulting to left-to-right.
        direction: plico::Direction => self.env::<plico::Direction>().copied().unwrap_or_default(),
        /// Whether to suppress spatial motion for this frame.
        reduced_motion: bool => self.display_preferences().reduce_motion,
    }

    plico::field_getters! {
        (&self);
        /// Native window state, independent of application zoom.
        window_maximized: bool => self.tree.window_maximized,
        /// True while the native window is in full-screen mode.
        window_fullscreen: bool => self.tree.window_fullscreen,
        /// Whether the host overlays native controls on the custom header.
        titlebar_overlay: bool => self.tree.titlebar_overlay,
        /// Whether the host has hidden or occluded the current window.
        window_occluded: bool => self.tree.window_occluded,
        /// Logical insets covered by system bars, cutouts, or the keyboard.
        safe_area: plico::Edges<f32> => self.tree.safe_area,
        /// Injected deterministic frame clock.
        time: FrameTime,
        /// Current elapsed frame time from the injected clock.
        now: std::time::Duration => self.time.now,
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
            self.tree
                .mark_dirty(self.parent, crate::DirtyFlags::LAYOUT_PAINT);
        }
    }

    /// Drain cross-axis wheel movement as (viewport fraction, logical pixels).
    pub fn take_cross_scroll(&mut self, id: NodeId) -> Vec<(f32, f32)> {
        if self.tree.get_pod(id).is_none() {
            return Vec::new();
        }
        self.tree
            .pod_mut(id)
            .widget_mut::<crate::widgets::ScrollWidget>()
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

    /// Ask the host to open an HTTP, HTTPS, or mailto destination.
    pub fn open_url(&mut self, url: String) -> bool {
        if plico_renderer::platform::allowed_external_url(&url).is_none() {
            return false;
        }
        self.tree.pending_urls.push_back(url);
        true
    }

    /// Queue a polite accessibility announcement for the host.
    pub fn announce(&mut self, text: impl Into<String>) {
        self.tree.announcements.push(text.into());
    }

    /// Observe the window-space bounds of retained nodes after layout.
    /// Return true if the observed geometry changes the declaration.
    pub fn observe_layout(
        &mut self,
        observe: impl Fn(&dyn Fn(NodeId) -> Option<kurbo::Rect>) -> bool + 'static,
    ) {
        self.tree
            .layout_observers
            .push(Box::new(move |tree| observe(&|id| tree.rect_of(id))));
    }

    /// Run another declaration pass after a local state transition.
    pub fn request_rebuild(&mut self) {
        self.tree.declaration_requested = true;
    }

    /// Schedule a declaration only when a component's state changed.
    /// A clean component cannot cancel another component's pending work.
    #[inline]
    pub fn request_rebuild_if(&mut self, changed: bool) {
        if changed {
            self.request_rebuild();
        }
    }

    /// Commit a changed value and request a new declaration. Equal values
    /// retain their allocation and leave any pending rebuild untouched.
    /// Returns whether the new value was applied.
    #[inline]
    pub fn set_if_changed<T: PartialEq>(&mut self, current: &mut T, next: T) -> bool {
        let changed = crate::widget::replace_if_changed(current, next);
        self.request_rebuild_if(changed);
        changed
    }

    /// Keep this component on the animation clock while its motion is active.
    #[inline]
    pub fn request_animation_frame_if(&mut self, active: bool) {
        if active {
            self.request_animation_frame();
        }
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
        self.tree.rebuild_at = Some(self.tree.rebuild_at.map_or(at, |existing| existing.min(at)));
    }

    /// Resolve the inherited catalog, with English as the default.
    pub fn localizer(&self) -> &dyn plico::Localizer {
        self.env::<std::rc::Rc<dyn plico::Localizer>>()
            .map_or(plico::english(), std::rc::Rc::as_ref)
    }

    /// Keep the inherited catalog across child declarations that mutably borrow the UI.
    pub(crate) fn inherited_localizer(&self) -> Option<std::rc::Rc<dyn plico::Localizer>> {
        self.env::<std::rc::Rc<dyn plico::Localizer>>().cloned()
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

    /// Run declarations under a macro-generated identity, without adding a parent node.
    #[doc(hidden)]
    #[inline]
    pub fn __with_component_site<R>(
        &mut self,
        site: u64,
        declare: impl FnOnce(&mut Self) -> R,
    ) -> R {
        let scope = self
            .component
            .map_or_else(|| Key::generated(site), |parent| Key::of((parent, site)));
        self.with_identity_scope(scope, declare)
    }

    #[inline]
    fn with_identity_scope<R>(&mut self, scope: Key, declare: impl FnOnce(&mut Self) -> R) -> R {
        let previous = self.component.replace(scope);
        let previous_index = std::mem::take(&mut self.implicit_index);
        let result = declare(self);
        self.component = previous;
        self.implicit_index = previous_index;
        result
    }

    /// Create an isolated identity scope.
    pub fn scope<R>(&mut self, body: impl FnOnce(&mut Ui<'_>) -> R) -> R {
        let key = self.next_implicit_key();
        let id = self.reconcile_scope(key);
        self.with_parent(id, body)
    }

    /// Create an explicitly keyed identity scope for dynamic lists.
    pub fn keyed<R>(&mut self, key: impl Hash, body: impl FnOnce(&mut Ui<'_>) -> R) -> R {
        let key = Key::of(key);
        let id = self.reconcile_scope(key);
        self.with_parent(id, body)
    }

    /// True O(1) hierarchical memoization: when `dep` equals the previous frame's
    /// dependency and the inherited label style is unchanged, neither `body` nor
    /// any retained descendant is visited.
    pub fn memo<D: PartialEq + 'static>(&mut self, dep: D, body: impl FnOnce(&mut Ui<'_>)) {
        let key = self.next_implicit_key();
        let id = self.reconcile_scope(key);
        let generation = self.tree.memo_generation;
        let hit = self
            .tree
            .pod(id)
            .widget_ref::<PassThroughWidget>()
            .and_then(|scope| scope.dep.as_deref())
            .and_then(|value| value.downcast_ref::<(LabelStyle, u64, D)>())
            .is_some_and(|(style, cached_generation, value)| {
                *cached_generation == generation && *style == self.label_style && *value == dep
            });
        if hit
            && !self
                .tree
                .pending_shortcut
                .is_some_and(|(owner, _)| self.tree.contains_node(id, owner))
            && !self
                .tree
                .pending_inline_event
                .is_some_and(|owner| self.tree.contains_node(id, owner))
            && !self
                .tree
                .tooltips
                .changed_preview_anchors()
                .into_iter()
                .flatten()
                .any(|anchor| {
                    self.tree.get_pod(anchor).is_some() && self.tree.contains_node(id, anchor)
                })
        {
            return;
        }
        if let Some(m) = self.tree.pod_mut(id).widget_mut::<PassThroughWidget>() {
            m.dep = Some(Box::new((self.label_style, generation, dep)));
        }
        self.with_parent(id, body);
    }

    /// Compute a value on first use or when the explicit dependency changes.
    /// A hit only clones the Rc. The site releases its previous result on replacement
    /// or unmount. Include every input in `dep` and key repeated sites in lists.
    ///
    /// ```
    /// use plico_tree::prelude::*;
    /// #[component]
    /// fn names(ui: &mut Ui<'_>, names: &Versioned<Vec<String>>) {
    ///     let order = ui.derived(names.revision(), || {
    ///         let mut order: Vec<_> = (0..names.get().len()).collect();
    ///         order.sort_by_key(|&i| &names.get()[i]);
    ///         order
    ///     });
    ///     each(order.as_slice()).key(|&i| names.get()[i].as_str()).item_height(32.).show(ui, |ui, &i| {
    ///         text(names.get()[i].as_str()).show(ui);
    ///     });
    /// }
    /// ```
    pub fn derived<D: PartialEq + 'static, T: 'static>(
        &mut self,
        dep: D,
        compute: impl FnOnce() -> T,
    ) -> std::rc::Rc<T> {
        use std::rc::Rc;
        self.local(
            || None::<(D, Rc<T>)>,
            |slot, _| {
                if let Some((previous, result)) = slot
                    && *previous == dep
                {
                    return Rc::clone(result);
                }
                let result = Rc::new(compute());
                *slot = Some((dep, Rc::clone(&result)));
                result
            },
        )
    }

    /// State retained at this declaration site and released when it unmounts.
    /// The body declares children directly into the current layout parent.
    pub fn local<L: 'static, R>(
        &mut self,
        init: impl FnOnce() -> L,
        body: impl FnOnce(&mut L, &mut Ui<'_>) -> R,
    ) -> R {
        let parent = self.parent;
        let key = self.next_implicit_key();
        let identity = ChildIdentity::new(key, self.component);
        let (scope, value) = match self.tree.local_states.take(parent, identity) {
            Ok(slot) => slot,
            Err(scope) => {
                self.record_duplicate(identity, "ui.local");
                return self.with_identity_scope(scope, |ui| body(&mut init(), ui));
            }
        };
        let mut value = value
            .and_then(|value| value.downcast::<L>().ok())
            .unwrap_or_else(|| Box::new(init()));
        let result = self.with_identity_scope(scope, |ui| body(&mut value, ui));
        self.tree.local_states.restore(parent, identity, value);
        result
    }

    /// Retain a small value at the current declaration site. The initial value
    /// is used only on mount. Use [`Self::local`] for lazy initialization.
    #[inline]
    pub fn local_value<L: Copy + 'static, R>(
        &mut self,
        initial: L,
        body: impl FnOnce(&mut L, &mut Ui<'_>) -> R,
    ) -> R {
        self.local(|| initial, body)
    }

    /// Mount component-local state with a handle for background notifications.
    /// The handle stops requesting frames when this call site unmounts.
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

    /// Mount or update an open leaf [`WidgetSpec`] using its explicit or implicit key.
    #[inline]
    pub fn widget<S: WidgetSpec>(&mut self, spec: S) -> (NodeId, S::Response) {
        let key = spec
            .explicit_key()
            .unwrap_or_else(|| self.next_implicit_key());
        let mounted = self.reconcile_spec(key, spec);
        if !self.tree.hover_groups.is_empty() {
            self.tree.hover_groups.remove(&mounted.0);
            self.tree.pointer_groups.remove(&mounted.0);
        }
        if !self.tree.preview_anchors.is_empty() {
            self.tree.preview_anchors.remove(&mounted.0);
        }
        mounted
    }

    /// Mount or update an open container [`WidgetSpec`] and declare its children.
    pub fn container<S: WidgetSpec, R>(
        &mut self,
        spec: S,
        children: impl FnOnce(&mut Ui<'_>) -> R,
    ) -> (NodeId, S::Response, R) {
        let (id, response) = self.widget(spec);
        let inner = self.with_parent(id, children);
        (id, response, inner)
    }

    /// Attach a delayed text tooltip and its accessible description to an existing node.
    /// An empty message removes the attachment.
    pub fn tooltip(&mut self, anchor: NodeId, message: &str) {
        if self.tree.get_pod(anchor).is_some() {
            self.tree.tooltips.attach(anchor, message, None);
        }
    }

    /// Attach a tooltip that sizes itself to the supplied content.
    /// The closure runs only while the tooltip is visible.
    #[rustfmt::skip]
    pub fn tooltip_content(
        &mut self,
        anchor: NodeId,
        description: &str,
        content: impl FnOnce(&mut Ui<'_>),
    ) {
        if self.tree.get_pod(anchor).is_none() {
            return;
        }
        self.tree.tooltips.attach(
            anchor,
            description,
            Some(crate::tooltip::TooltipPlacement::AboveOrBelow),
        );
        if self.tooltip_open(anchor) {
            self.tooltip_layer(anchor, |ui| {
                crate::widgets::column()
                    .align(crate::Align::Start)
                    .show(ui, content);
            });
        }
    }

    /// Whether a custom tooltip is open. This changes on hover, keyboard
    /// focus, Escape, or activation, and schedules a declaration.
    pub fn tooltip_open(&self, anchor: NodeId) -> bool {
        self.tree.tooltips.shown_custom() == Some((anchor, None))
    }

    /// Draw the custom tooltip in window coordinates, above scroll clips.
    /// The layer is transparent to input and accessibility. Keep declaring it
    /// while exit artwork is visible, even after [`Self::tooltip_open`] is false.
    pub fn tooltip_layer(&mut self, anchor: NodeId, children: impl FnOnce(&mut Ui<'_>)) {
        if let Some(placement) = self.tree.tooltips.custom_placement(anchor) {
            self.container(crate::tooltip::TooltipLayer { anchor, placement }, children);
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

    /// Window-space rectangles for a UTF-8 byte range in a laid-out text node.
    /// An unlaid node or an invalid range has no rectangles.
    pub fn text_range_rects(&self, id: NodeId, range: std::ops::Range<usize>) -> Vec<kurbo::Rect> {
        let Some(pod) = self.tree.get_pod(id) else {
            return Vec::new();
        };
        let Some(text) = pod.widget_ref::<crate::widgets::TextWidget>() else {
            return Vec::new();
        };
        if self.tree.layout_hidden(id)
            || range.is_empty()
            || text.content.get(range.clone()).is_none()
        {
            return Vec::new();
        }
        let Some(layout) = text.selection_layout() else {
            return Vec::new();
        };
        let transform = kurbo::Affine::translate(pod.world_rect.origin().to_vec2())
            * kurbo::Affine::scale(pod.world_scale);
        layout
            .selection_rects(range)
            .into_iter()
            .map(|[x0, y0, x1, y1]| {
                transform.transform_rect_bbox(kurbo::Rect::new(
                    x0.into(),
                    y0.into(),
                    x1.into(),
                    y1.into(),
                ))
            })
            .collect()
    }

    pub(crate) fn current_widget_mut<W: Widget>(&mut self) -> Option<&mut W> {
        self.tree.pod_mut(self.parent).widget_mut()
    }

    #[inline]
    pub fn current_hovered(&self) -> bool {
        self.is_hovered(self.parent)
    }

    /// Subscribe the enclosing widget to pointer entry and exit, including
    /// hits on its children. Use track_hover to include empty container space.
    pub fn hover_within(&mut self) -> bool {
        self.tree.hover_groups.insert(self.parent);
        self.tree
            .hovered
            .is_some_and(|hit| self.tree.contains_node(self.parent, hit))
    }

    /// Observe pointer movement over this container or a descendant, in window
    /// coordinates. Use hover_within when only enter/leave matters.
    pub fn pointer_within(&mut self) -> Option<kurbo::Point> {
        self.tree.pointer_groups.insert(self.parent);
        if self.hover_within() {
            self.pointer_position()
        } else {
            None
        }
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
        if self.tree.mounted_widget(id).is_some_and(Widget::focusable)
            && !self.tree.is_inert(id)
            && self.tree.in_active_modal(id)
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
    pub fn animate_to(&mut self, target: f32, animation: plico::Animation) -> f32 {
        self.animate_channel(None, target, animation)
    }

    /// Animate an item identified by a business key at this declaration site.
    pub fn animate_to_keyed(
        &mut self,
        key: impl Hash,
        target: f32,
        animation: plico::Animation,
    ) -> f32 {
        self.animate_channel(Some(Key::of(("animation", key))), target, animation)
    }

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
            ui.request_animation_frame_if(active);
            build(ui, extent, state.frames())
        })
    }

    /// Animate changes to the local positions of direct widgets in this closure.
    /// No wrapper is mounted. Use stable keys for reordered items. New children
    /// appear at their destination and removed children unmount immediately.
    /// A child's own animate_layout takes precedence and also animates its size.
    pub fn animate_positions<R>(
        &mut self,
        animation: plico::Animation,
        children: impl FnOnce(&mut Ui<'_>) -> R,
    ) -> R {
        animation.validate();
        let previous = self.tree.position_scope.replace((self.parent, animation));
        let result = children(self);
        self.tree.position_scope = previous;
        result
    }

    /// Run a coordinated multi-track timeline playhead on the injected frame clock.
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
            ui.request_animation_frame_if(pass.needs_animation_frame());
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

    fn reconcile_scope(&mut self, key: Key) -> NodeId {
        let identity = ChildIdentity::new(key, self.component);
        let ty = TypeId::of::<PassThroughWidget>();
        if let Some(id) = self.prepare_slot(identity, ty) {
            id
        } else {
            self.commit_new_slot(identity, ty, Box::<PassThroughWidget>::default())
        }
    }

    #[inline]
    fn reconcile_spec<S: WidgetSpec>(&mut self, key: Key, spec: S) -> (NodeId, S::Response) {
        let identity = ChildIdentity::new(key, self.component);
        let target_type = TypeId::of::<S::Widget>();
        let layout = spec.layout_animation().map(|a| (a, true)).or_else(|| {
            self.tree
                .position_scope
                .as_ref()
                .filter(|(parent, _)| *parent == self.parent)
                .map(|(_, a)| (*a, false))
        });
        if let Some(id) = self.prepare_slot(identity, target_type) {
            if layout.is_some() || self.tree.pod(id).layout_motion.is_some() {
                self.tree.bind_layout_motion(id, layout);
            }
            let animation = spec.style_animation();
            let previous = self.tree.begin_style_update(id, animation.is_some());
            let widget = self
                .tree
                .pod_mut(id)
                .widget_mut::<S::Widget>()
                .expect("widget type matches");
            let (mut dirty, response) = spec.update(widget);
            if let Some((previous, animation)) = previous.zip(animation) {
                dirty |= self.tree.finish_style_update(
                    id,
                    previous,
                    animation,
                    self.time.now,
                    self.theme,
                );
            }
            if !dirty.is_empty() {
                self.tree.mark_dirty(id, dirty);
            }
            return (id, response);
        }
        let (widget, response) = spec.mount();
        let id = self.commit_new_slot(identity, target_type, Box::new(widget));
        if layout.is_some() {
            self.tree.bind_layout_motion(id, layout);
        }
        (id, response)
    }

    #[inline]
    fn next_implicit_key(&mut self) -> Key {
        let key = Key::pos(self.implicit_index);
        self.implicit_index += 1;
        key
    }

    /// Non-generic child slot lookup & slow-path reuse (avoids monomorphizing
    /// reconciliation logic per `WidgetSpec` type).
    fn prepare_slot(&mut self, identity: ChildIdentity, target_type: TypeId) -> Option<NodeId> {
        self.tree.visited += 1;
        let idx = self.cursor;
        self.cursor += 1;

        if self.fast_path {
            let parent = self.tree.pod(self.parent);
            if let Some(&(key, id)) = parent.children.get(idx)
                && key == identity.key
                && let pod = self.tree.pod(id)
                && pod.scope == identity.scope
                && pod.widget_type == target_type
            {
                return Some(id);
            }
        }

        self.prepare_slot_slow(identity, target_type, idx)
    }

    #[cold]
    #[inline(never)]
    fn prepare_slot_slow(
        &mut self,
        identity: ChildIdentity,
        target_type: TypeId,
        idx: usize,
    ) -> Option<NodeId> {
        if self.fast_path {
            self.fast_path = false;
            let parent = self.tree.pod_mut(self.parent);
            parent.hit_axis.set(Default::default());
            self.new_children.extend_from_slice(&parent.children[..idx]);
            parent.children.drain(..idx);
        }

        let matches = |tree: &TreeInner, (key, id): &(Key, NodeId)| {
            *key == identity.key && tree.pod(*id).scope == identity.scope
        };
        if let Some(&(_, prior)) = self
            .new_children
            .iter()
            .find(|entry| matches(self.tree, entry))
        {
            self.tree.pod_mut(self.parent).duplicate_children = true;
            let widget = self.tree.pod(prior).as_widget();
            let kind = widget.map_or("unknown widget", Widget::inspection_type);
            self.record_duplicate(identity, kind);
        }

        let position = self
            .tree
            .pod(self.parent)
            .children
            .iter()
            .position(|entry| matches(self.tree, entry));
        let reused =
            position.map(|index| self.tree.pod_mut(self.parent).children.swap_remove(index).1);

        if let Some(id) = reused {
            if self.tree.pod(id).widget_type == target_type {
                self.new_children.push((identity.key, id));
                return Some(id);
            }
            self.tree.remove_subtree(id);
        }
        None
    }

    #[cold]
    fn record_duplicate(&mut self, identity: ChildIdentity, kind: &'static str) {
        self.tree.duplicate_keys += 1;
        if self.tree.first_duplicate.is_none() {
            self.tree.first_duplicate = Some((self.parent, identity.encoded_key(), kind));
        }
    }

    /// Non-generic allocation & registration for a newly mounted widget.
    fn commit_new_slot(
        &mut self,
        identity: ChildIdentity,
        target_type: TypeId,
        widget: Box<dyn Widget>,
    ) -> NodeId {
        let id = self
            .tree
            .alloc_pod(Some(self.parent), identity, target_type, widget);
        self.new_children.push((identity.key, id));
        self.tree
            .mark_dirty(self.parent, crate::DirtyFlags::LAYOUT_PAINT);
        id
    }

    /// Non-generic parent push (keeps per-closure monomorphization to 3 lines).
    fn enter_parent(&mut self, child_id: NodeId) -> ParentFrame {
        self.tree.visibility.begin(child_id);
        self.tree.scoped_shortcuts.remove(&child_id);
        self.tree.accessibility.remove(child_id);
        let fast_path = !std::mem::take(&mut self.tree.pod_mut(child_id).duplicate_children);
        ParentFrame {
            parent: std::mem::replace(&mut self.parent, child_id),
            component: self.component.take(),
            implicit_index: std::mem::take(&mut self.implicit_index),
            cursor: std::mem::replace(&mut self.cursor, 0),
            new_children: std::mem::take(&mut self.new_children),
            fast_path: std::mem::replace(&mut self.fast_path, fast_path),
        }
    }

    /// Non-generic parent pop & child commit.
    fn leave_parent(&mut self, frame: ParentFrame) {
        self.finish_parent();
        self.parent = frame.parent;
        self.component = frame.component;
        self.implicit_index = frame.implicit_index;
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
        self.tree.local_states.finish_parent(self.parent);
        if self.fast_path {
            let parent = self.tree.pod_mut(self.parent);
            if parent.children.len() > self.cursor {
                let tail: Vec<_> = parent.children.drain(self.cursor..).collect();
                for (_, id) in tail {
                    self.tree.remove_subtree(id);
                }
                self.tree
                    .mark_dirty(self.parent, crate::DirtyFlags::LAYOUT_PAINT);
            }
        } else {
            let old_tail = {
                let parent = self.tree.pod_mut(self.parent);
                std::mem::replace(&mut parent.children, std::mem::take(&mut self.new_children))
            };
            for (_, id) in old_tail {
                self.tree.remove_subtree(id);
            }
            self.tree
                .mark_dirty(self.parent, crate::DirtyFlags::LAYOUT_PAINT);
        }
    }
}

struct AnimateChannelWidget {
    channel: plico::ValueChannel,
}

impl Widget for AnimateChannelWidget {
    fn taffy_style(&self) -> taffy::Style {
        crate::style::hidden()
    }

    fn layout(&mut self, _: &mut crate::LayoutCx<'_>, _: crate::BoxConstraints) -> crate::Size {
        crate::Size::ZERO
    }

    fn paint(&self, _: &mut crate::PaintCx<'_>, _: &mut crate::Scene) {}
}

struct AnimateChannelSpec {
    key: Option<Key>,
    target: f32,
    animation: plico::Animation,
    now: std::time::Duration,
    reduced: bool,
}

impl WidgetSpec for AnimateChannelSpec {
    crate::widget::keyed_spec!(AnimateChannelWidget => (f32, bool));

    fn mount(self) -> (Self::Widget, Self::Response) {
        let mut channel = plico::ValueChannel::new(self.target);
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
